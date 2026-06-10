use crate::domain::auth::{Member, MemberRole};
use crate::domain::autocomplete::AutocompleteRequest;
use crate::domain::library::{Loan, LoanRequest};
use crate::extractors::guards::MemberGuard;
use crate::extractors::json::Json;
use crate::problem::types::ProblemType;
use crate::problem::Problem;
use crate::state::{StatefulRouter, WrappedState};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::Router;
use cuid::cuid2;
use serde::{Deserialize, Deserializer, Serialize};
use time::{Duration, OffsetDateTime};

/// MemberId is not checked for validity
#[derive(Debug)]
enum MemberIdOrMe {
    Me,
    MemberId(String),
}

impl<'de> Deserialize<'de> for MemberIdOrMe {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;

        if s.eq_ignore_ascii_case("me") {
            Ok(MemberIdOrMe::Me)
        } else {
            Ok(MemberIdOrMe::MemberId(s))
        }
    }
}

#[derive(Debug, Deserialize)]
struct LoanQueryParams {
    returned: Option<bool>,
}

/// Get a member's loans
#[instrument(skip(state))]
async fn loans(
    State(state): WrappedState,
    Query(params): Query<LoanQueryParams>,
    Path(target_id): Path<MemberIdOrMe>,
    MemberGuard(member): MemberGuard,
) -> Result<Response, Response> {
    use MemberIdOrMe::*;

    let show_returned = params.returned.unwrap_or_default();

    match target_id {
        Me => {
            let loans = Loan::by_member_id(&state.db, &member.id, show_returned)
                .await
                .map_err(|err| {
                    error!(%err, "failed to fetch loans");
                    Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                        .with_title("Failed to fetch loans. Try again later.")
                        .with_type(&state.config.base_url, ProblemType::InternalServerError)
                        .into_response()
                })?;

            Ok(Json(loans).into_response())
        }
        MemberId(target_id) => {
            if target_id.is_empty() {
                return Err(Problem::new(StatusCode::BAD_REQUEST)
                    .with_title("Invalid id specified")
                    .with_type(&state.config.base_url, ProblemType::InvalidParameter)
                    .into_response());
            }

            if member.role < MemberRole::Librarian && target_id != member.id {
                return Err(Problem::new(StatusCode::FORBIDDEN)
                    .with_title("This action is restricted to Librarians or higher")
                    .with_detail("Only Librarians or higher can see the loans of other patrons")
                    .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
                    .into_response());
            }

            let loans = Loan::by_member_id(&state.db, &target_id, show_returned)
                .await
                .map_err(|err| {
                    error!(%err, "failed to fetch loans (librarian side)");
                    Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                        .with_title("Failed to fetch loans. Try again later.")
                        .with_type(&state.config.base_url, ProblemType::InternalServerError)
                        .into_response()
                })?;

            Ok(Json(loans).into_response())
        }
    }
}

#[instrument(skip(state, payload))]
async fn borrow(
    State(state): WrappedState,
    Path(target): Path<MemberIdOrMe>,
    MemberGuard(member): MemberGuard,
    Json(payload): Json<LoanRequest>,
) -> Response {
    if member.role < MemberRole::Librarian {
        return Problem::new(StatusCode::FORBIDDEN)
            .with_title("This action is restricted to Librarians or higher")
            .with_detail("Only Librarians or higher can authorise borrowing")
            .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
            .into_response();
    }

    let target_id = {
        use MemberIdOrMe::*;
        match target {
            Me => member.id,
            MemberId(target) => target,
        }
    };

    // required for double-booking prevention
    let Ok(mut tx) = state
        .db
        .begin_with("BEGIN ISOLATION LEVEL SERIALIZABLE")
        .await
    else {
        error!("failed to obtain serializable transaction for borrow");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };
    // Check member for current suspensions
    match sqlx::query!(
        r#"
        SELECT suspension_end FROM member_suspensions
        WHERE
            affected_member = $1
            AND suspension_start < NOW() AND suspension_end > NOW()
        ORDER BY suspension_end DESC
        LIMIT 1; -- only need one current suspension
    "#,
        target_id
    )
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(suspension)) => {
            // suspension
            return Problem::new(StatusCode::FORBIDDEN)
                .with_type(&state.config.base_url, ProblemType::AuthSuspended)
                .with_title(format!(
                    "You are suspended until {}",
                    suspension.suspension_end
                ))
                .into_response();
        }

        Ok(None) => { /* no op */ }

        Err(err) => {
            error!(%err, "failed to fetch suspensions");
            return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                .with_type(&state.config.base_url, ProblemType::InternalServerError)
                .into_response();
        }
    };

    match sqlx::query!(
        r#"
        SELECT l.id AS "loan_id?", bc.id AS "book_copy_id"
        FROM book_copies bc
            -- if the book copy doesn't exist, no loans can be linked to it (no rows will be returned)
            -- otherwise l.id will be <null> if the book is not loaned out but the book copy exists
            LEFT JOIN loans l ON l.book_copy = bc.id AND l.status = 'Borrowed'
        WHERE bc.id = $1
        LIMIT 1;-- should only ever be one current loan but just to make sure
    "#,
        &payload.book_copy_id
    )
        .fetch_optional(&mut *tx)
        .await {
        Ok(None) => {
            return Problem::new(StatusCode::NOT_FOUND)
                .with_type(&state.config.base_url, ProblemType::BookNotFound)
                .with_title("Invalid book copy ID provided")
                .into_response()
        }
        Ok(Some(current_loan)) => {
            if let Some(_) = current_loan.loan_id {
                return Problem::new(StatusCode::CONFLICT)
                    .with_type(&state.config.base_url, ProblemType::DuplicateError)
                    .with_title("This book is already loaned out")
                    .into_response();
            }

            // No current loan but book copy exists: proceed
        }
        Err(err) => {
            error!(%err, "failed to fetch existing loans");
            return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                .with_type(&state.config.base_url, ProblemType::InternalServerError)
                .into_response();
        }
    };

    let loan_id = cuid2();
    let due_at = OffsetDateTime::now_utc() + Duration::days(14);
    if let Err(err) = sqlx::query!(
        r#"
        INSERT INTO loans (id, member_id, book_copy, due_at)
        VALUES ($1, $2, $3, $4)
    "#,
        &loan_id,
        target_id,
        payload.book_copy_id,
        due_at
    )
    .execute(&mut *tx)
    .await
    {
        error!(%err, "failed to insert loan in tx, rolling back");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    // Build JSON
    let Ok(json) = sqlx::query!(
        r#"
            SELECT json_build_object(
               'id', l.id,
               'created_at', l.created_at,
               'due_at', l.due_at,
               'status', l.status,
               'renew_count', l.renew_count,
               'member', to_jsonb(m),
               'book_copy', json_build_object(
                       'isbn', b.isbn,
                       'title', b.title,
                       'collections', jsonb_agg(DISTINCT c),
                       'authors', jsonb_agg(DISTINCT a),
                       'copies', COUNT(DISTINCT abc.id)
                   )
               )
            FROM loans AS l
                JOIN members AS m ON l.member_id = m.id
                JOIN book_copies AS bc ON l.book_copy = bc.id

                -- resolve books
                JOIN books AS b ON bc.isbn = b.isbn
                JOIN collection_books AS cb ON b.isbn = cb.book_isbn
                JOIN collections AS c ON cb.collection_id = c.id
                JOIN book_authors AS ba ON b.isbn = ba.book_isbn
                JOIN authors AS a ON ba.author_id = a.id
                JOIN book_copies AS abc ON b.isbn = bc.isbn
            WHERE l.id = $1
            GROUP BY l.id, b.isbn, m.id
            "#,
        loan_id
    )
    .fetch_one(&mut *tx)
    .await
    .map(|r| Json(r.json_build_object)) else {
        error!("Failed to build JSON representation");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    if let Err(err) = tx.commit().await {
        error!(%err, "failed to commit transaction");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    json.into_response()
}

// "return" is a reserved keyword
async fn unborrow() {}

#[derive(Debug, Serialize)]
#[serde(tag = "status")]
enum MemberDetailsResponse {
    Suspended {
        first_name: String,
        last_name: String,
        #[serde(with = "time::serde::rfc3339")]
        until: OffsetDateTime,
    },
    Ok {
        first_name: String,
        last_name: String,
    },
    NotFound,
}

async fn details(
    State(state): WrappedState,
    MemberGuard(member): MemberGuard,
    Path(member_id): Path<String>,
) -> Response {
    // No "Me" needed, since /whoami already exists. This is purely for admins/librarians to look
    // up member details

    if member.role < MemberRole::Librarian {
        return Problem::new(StatusCode::FORBIDDEN)
            .with_title("This action is restricted to Librarians or higher")
            .with_detail("Only Librarians or higher can look up member details")
            .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
            .into_response();
    }

    let Ok(mut tx) = state.db.begin_with(r#"BEGIN READ ONLY;"#).await else {
        error!("failed to obtain tx for member details");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    let Ok(member) = sqlx::query!(
        r#"
        SELECT first_name, last_name FROM members
        WHERE id = $1
    "#,
        &member_id
    )
    .fetch_optional(&mut *tx)
    .await
    else {
        error!("failed to fetch member details");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    let Ok(suspension) = sqlx::query!(
        r#"
        SELECT suspension_end FROM member_suspensions
        WHERE
            suspension_end > NOW() AND
            affected_member = $1
        ORDER BY suspension_end DESC
        LIMIT 1;
    "#,
        &member_id
    )
    .fetch_optional(&mut *tx)
    .await
    else {
        error!("failed to fetch member suspension details");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    if let Some(member) = member {
        if let Some(current_suspension) = suspension {
            let data = MemberDetailsResponse::Suspended {
                first_name: member.first_name,
                last_name: member.last_name,
                until: current_suspension.suspension_end,
            };

            return Json(data).into_response();
        }

        Json(MemberDetailsResponse::Ok {
            first_name: member.first_name,
            last_name: member.last_name,
        })
        .into_response()
    } else {
        Json(MemberDetailsResponse::NotFound).into_response()
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "status")]
enum MemberStatus {
    Ok {
        member: Member,
    },
    Suspended {
        member: Member,
        #[serde(with = "time::serde::rfc3339")]
        until: OffsetDateTime,
    },
}

/// Fetch a list of all members
async fn members(
    State(state): WrappedState,
    Query(query): Query<AutocompleteRequest>,
    MemberGuard(member): MemberGuard,
) -> Response {
    if member.role < MemberRole::Librarian {
        return Problem::new(StatusCode::FORBIDDEN)
            .with_title("This action is restricted to Librarians or higher")
            .with_detail("Only Librarians or higher can look up the member directory.")
            .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
            .into_response();
    }

    let search = query.search.unwrap_or_default();

    let Ok(members) = sqlx::query!(
        r#"
        SELECT
            -- overrides requires due to flaky sqlx inference
            m.id AS "id!",
            m.first_name AS "first_name!",
            m.last_name AS "last_name!",
            m.role AS "role!: MemberRole",
            m.created_at AS "created_at!",
            mc.suspension_end AS "suspension_end?"
        FROM members m
                    LEFT JOIN member_suspensions mc ON mc.affected_member = m.id AND suspension_end > NOW()
        WHERE
            ($1 = '') OR -- return all if query empty
            ($1 != '' AND m.first_name ILIKE '%' || $1 || '%') OR
            ($1 != '' AND m.last_name ILIKE '%' || $1 || '%') OR
            ($1 != '' AND LOWER(CONCAT(m.first_name, ' ', m.last_name)) = LOWER($1)) -- full name
        "#, search
    ).fetch_all(&state.db).await else {
        error!("failed to fetch member directory");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    let members_status = members
        .into_iter()
        .map(|r| {
            let member = Member {
                id: r.id,
                first_name: r.first_name,
                last_name: r.last_name,
                role: r.role,
                created_at: r.created_at,
            };
            if let Some(until) = r.suspension_end {
                return MemberStatus::Suspended { until, member };
            }
            return MemberStatus::Ok { member };
        })
        .collect::<Vec<_>>();

    Json(members_status).into_response()
}

#[derive(Debug, Deserialize)]
struct MemberPatchRequest {
    role: MemberRole,
}

async fn edit_member(
    State(state): WrappedState,
    MemberGuard(member): MemberGuard,
    Path(member_id): Path<String>,
    Json(payload): Json<MemberPatchRequest>,
) -> Response {
    if member.role < MemberRole::Librarian {
        return Problem::new(StatusCode::FORBIDDEN)
            .with_title("This action is restricted to Librarians or higher")
            .with_detail("Only Librarians or higher can modify member details.")
            .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
            .into_response();
    }

    if member.role < payload.role {
        return Problem::new(StatusCode::FORBIDDEN)
            .with_title("Insufficient permission levels")
            .with_detail("Your own role is not high enough to confer those permissions")
            .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
            .into_response();
    }

    if member_id == member.id {
        return Problem::new(StatusCode::FORBIDDEN)
            .with_title("Invalid change")
            .with_detail("Cannot modify own permissions")
            .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
            .into_response();
    }

    if let Err(err) = sqlx::query(
        r#"
        UPDATE members
        SET role = $2
        WHERE id = $1
    "#,
    )
    .bind(member_id)
    .bind(payload.role)
    .execute(&state.db)
    .await
    {
        error!(%err, "failed to update member role");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    StatusCode::NO_CONTENT.into_response()
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/{id}/loans", get(loans))
        .route("/{id}/loans", post(borrow))
        .route("/{id}", get(details))
        .route("/{id}", patch(edit_member))
        .route("/", get(members))
}
