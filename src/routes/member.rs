use crate::domain::library::{Loan, LoanStatus};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Router;
use axum::routing::get;
use serde::{Deserialize, Deserializer};
use crate::domain::auth::MemberRole;
use crate::extractors::guards::MemberGuard;
use crate::extractors::json::Json;
use crate::problem::Problem;
use crate::problem::types::ProblemType;
use crate::state::{StatefulRouter, WrappedState};

/// MemberId is not checked for validity
#[derive(Debug)]
enum MemberIdOrMe {
    Me,
    MemberId(String)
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

/// Get a member's loans
#[instrument(skip(state))]
async fn loans(State(state): WrappedState, Path(target_id): Path<MemberIdOrMe>, MemberGuard(member): MemberGuard) -> Result<Response ,Response> {
    use MemberIdOrMe::*;

    match target_id {
        Me => {
            let loans = Loan::by_member_id(&state.db, &member.id).await.map_err(|err| {
                error!(%err, "failed to fetch loans");
                return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                    .with_title("Failed to fetch loans. Try again later.")
                    .with_type(&state.config.base_url, ProblemType::InternalServerError)
                    .into_response()
            })?;

            Ok(Json(loans).into_response())
        }
        MemberId(target_id) => {
            if target_id.len() == 0 {
                return Err(
                    Problem::new(StatusCode::BAD_REQUEST)
                        .with_title("Invalid id specified")
                        .with_type(&state.config.base_url, ProblemType::InvalidParameter)
                        .into_response()
                )
            }

            if member.role < MemberRole::Librarian && target_id != member.id {
                return Err(Problem::new(StatusCode::FORBIDDEN)
                    .with_title("This action is restricted to Librarians or higher")
                    .with_detail("Only Librarians or higher can see the loans of other patrons")
                    .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
                    .into_response())
            }

            let loans = Loan::by_member_id(&state.db, &target_id).await.map_err(|err| {
                error!(%err, "failed to fetch loans (librarian side)");
                return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                    .with_title("Failed to fetch loans. Try again later.")
                    .with_type(&state.config.base_url, ProblemType::InternalServerError)
                    .into_response()
            })?;

            Ok(Json(loans).into_response())

        }
    }
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/{id}/loans", get(loans))
}