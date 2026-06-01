use crate::domain::auth::MemberRole;
use crate::domain::autocomplete::AutocompleteRequest;
use crate::domain::library::{
    BookAuthorInsertRequest, BookCollectionInsertRequest, BookInsertRequest,
};
use crate::extractors::guards::MemberGuard;
use crate::extractors::json::Json;
use crate::problem::Problem;
use crate::problem::types::ProblemType;
use crate::state::{StatefulRouter, WrappedState};
use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use cuid::cuid2;
use sqlx::{Postgres, QueryBuilder};

#[instrument(skip_all)]
async fn books_create(
    State(state): WrappedState,
    MemberGuard(member): MemberGuard,
    Json(payload): Json<BookInsertRequest>,
) -> Response {
    if member.role < MemberRole::Librarian {
        return Problem::new(StatusCode::FORBIDDEN)
            .with_title("This action is restricted to Librarians or higher")
            .with_detail("Only Librarians or higher can add books to the catalogue")
            .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
            .into_response();
    }

    if payload.collections.is_empty() {
        return Problem::new(StatusCode::BAD_REQUEST)
            .with_title("Empty collections array")
            .with_detail("Books must belong to at least one collection")
            .with_type(&state.config.base_url, ProblemType::InvalidPayload)
            .into_response();
    }

    if payload.authors.is_empty() {
        return Problem::new(StatusCode::BAD_REQUEST)
            .with_title("Empty authors array")
            .with_detail("Books must have at least one author")
            .with_type(&state.config.base_url, ProblemType::InvalidPayload)
            .into_response();
    }

    let Ok(mut tx) = state.db.begin().await else {
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO books (isbn, title)
        VALUES ($1::isbn13, $2)
    "#,
    )
    .bind(payload.isbn.to_string())
    .bind(payload.title)
    .execute(&mut *tx)
    .await
    {
        // error handling (rollback automatic unless commit called)
        return match err {
            sqlx::Error::Database(db_err)
                if db_err.kind() == sqlx::error::ErrorKind::UniqueViolation =>
            {
                Problem::new(StatusCode::CONFLICT)
                    .with_title("Identical ISBN detected")
                    .with_detail(
                        "A book with that ISBN already exists in the database. \
                        To add a new copy of the book to the catalogue, use the Book Copy form.",
                    )
                    .with_type(&state.config.base_url, ProblemType::DuplicateError)
                    .into_response()
            }
            _ => {
                error!(%err, "failed to insert book row, rolling back");
                Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                    .with_type(&state.config.base_url, ProblemType::InternalServerError)
                    .into_response()
            }
        };
    };

    let mut qb_authors: QueryBuilder<Postgres> =
        QueryBuilder::new(r#"INSERT INTO authors (id, first_name, last_name) VALUES"#);
    let mut qb_authors_execute = false; // flag if new authors created

    // nested SELECT is to work around not being able to cast individual values, instead we cast the
    // whole row to the required types once at the end...
    let mut qb_book_authors: QueryBuilder<Postgres> = QueryBuilder::new(
        r#"INSERT INTO book_authors SELECT (data::book_authors).* FROM ( VALUES"#,
    );
    let mut qb_book_authors_execute = false; // always executes but needed for comma placement

    for author in payload.authors {
        use BookAuthorInsertRequest::*;
        match author {
            Create {
                first_name,
                last_name,
            } => {
                let id = cuid2();

                // if not the first tuple, make sure to separate with comma
                if qb_authors_execute {
                    qb_authors.push(", ");
                }
                qb_authors.push("(");
                let mut tuple = qb_authors.separated(", ");
                tuple.push_bind(id.clone());
                tuple.push_bind(first_name);
                tuple.push_bind(last_name);
                tuple.push_unseparated(")");

                qb_authors_execute = true; // set flag last to avoid clobbering previous if statement

                // Run connect
                if qb_book_authors_execute {
                    qb_book_authors.push(", ");
                }
                qb_book_authors.push("(");
                let mut tuple = qb_book_authors.separated(", ");
                tuple.push_bind(payload.isbn.to_string());
                tuple.push_bind(id);
                tuple.push_unseparated(")");

                qb_book_authors_execute = true;
            }
            Connect { id } => {
                if qb_book_authors_execute {
                    qb_book_authors.push(", ");
                }
                qb_book_authors.push("(");
                let mut tuple = qb_book_authors.separated(", ");
                tuple.push_bind(payload.isbn.to_string());
                tuple.push_bind(id);
                tuple.push_unseparated(")");

                qb_book_authors_execute = true;
            }
        }
    }

    if qb_authors_execute {
        if let Err(err) = qb_authors.build().execute(&mut *tx).await {
            error!(%err, "failed to insert some authors, rolling back");
            return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                .with_type(&state.config.base_url, ProblemType::InternalServerError)
                .into_response();
        }
    }
    // ...here
    // see https://stackoverflow.com/a/47536152
    qb_book_authors.push(") AS data");
    if let Err(err) = qb_book_authors.build().execute(&mut *tx).await {
        error!(%err, "failed to insert some book_authors, rolling back");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    }

    let mut qb_collections: QueryBuilder<Postgres> =
        QueryBuilder::new(r#"INSERT INTO collections (id, name) VALUES"#);
    let mut qb_collections_execute = false;
    let mut qb_collection_books: QueryBuilder<Postgres> = QueryBuilder::new(
        r#"INSERT INTO collection_books SELECT (data::collection_books).* FROM ( VALUES"#,
    );
    let mut qb_collections_books_execute = false;

    for coll in payload.collections {
        use BookCollectionInsertRequest::*;
        match coll {
            Create { name } => {
                let id = cuid2();

                if qb_collections_execute {
                    qb_collections.push(", ");
                }
                qb_collections.push("(");
                let mut tuple = qb_collections.separated(", ");
                tuple.push_bind(id.clone());
                tuple.push_bind(name);
                tuple.push_unseparated(")");

                qb_collections_execute = true;

                // Run connect
                if qb_collections_books_execute {
                    qb_collection_books.push(", ");
                }
                qb_collection_books.push("(");
                let mut tuple = qb_collection_books.separated(", ");
                tuple.push_bind(id);
                tuple.push_bind(payload.isbn.to_string());
                tuple.push_unseparated(")");

                qb_collections_books_execute = true;
            }
            Connect { id } => {
                if qb_collections_books_execute {
                    qb_collection_books.push(", ");
                }
                qb_collection_books.push("(");
                let mut tuple = qb_collection_books.separated(", ");
                tuple.push_bind(id);
                tuple.push_bind(payload.isbn.to_string());
                tuple.push_unseparated(")");

                qb_collections_books_execute = true;
            }
        }
    }
    qb_collection_books.push(") AS data");

    if qb_collections_execute {
        if let Err(err) = qb_collections.build().execute(&mut *tx).await {
            error!(%err, "failed to insert some collections, rolling back");
            return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
                .with_type(&state.config.base_url, ProblemType::InternalServerError)
                .into_response();
        }
    }
    if let Err(err) = qb_collection_books.build().execute(&mut *tx).await {
        error!(%err, "failed to insert joining rows on collection_books, rolling back");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    }

    // Now create the first copy of this book
    // note: ID is automatically generated integer
    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO book_copies (isbn)
        VALUES ($1::isbn13)
    "#,
    )
    .bind(payload.isbn.to_string())
    .execute(&mut *tx)
    .await
    {
        error!(%err, "Failed to insert initial book_copies, rolling back");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    tx.commit()
        .await
        .unwrap_or_else(|err| error!(%err, "Failed to commit tx"));

    (StatusCode::NO_CONTENT, ()).into_response()
}

#[instrument(skip_all)]
async fn book_update(State(state): WrappedState) -> Response {
    todo!()
}

async fn books(State(state): WrappedState, Query(query): Query<AutocompleteRequest>) -> Response {
    let search = query.search.unwrap_or_default();

    let Ok(books) = sqlx::query!(
        r#"
        SELECT json_build_object(
            'isbn', b.isbn,
            'title', b.title,
            'collections', jsonb_agg(DISTINCT c),
            'authors', jsonb_agg(DISTINCT a),
            'copies', COUNT(DISTINCT bc.id)
        )
        FROM books AS b
            LEFT JOIN collection_books AS cb ON b.isbn = cb.book_isbn
            LEFT JOIN collections AS c ON cb.collection_id = c.id

            LEFT JOIN book_authors AS ba ON b.isbn = ba.book_isbn
            LEFT JOIN authors AS a ON ba.author_id = a.id

            LEFT JOIN book_copies AS bc ON b.isbn = bc.isbn
        WHERE
            ($1 = '') OR -- needed to return all books if search is empty
            ($1 != '' AND b.title ILIKE '%' || $1 || '%') OR
            ($1 != '' AND a.first_name ILIKE '%' || $1 || '%') OR
            ($1 != '' AND a.last_name ILIKE '%' || $1 || '%')

        GROUP BY b.isbn;
    "#,
        search.trim()
    )
    .fetch_all(&state.db)
    .await
    else {
        error!("failed to fetch books from database using json_build_object");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .with_title("Failed to fetch books from database")
            .into_response();
    };

    Json(
        books
            .into_iter()
            .map(|r| r.json_build_object)
            .collect::<Vec<_>>(),
    )
    .into_response()
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/books", get(books))
        .route("/books", post(books_create))
}
