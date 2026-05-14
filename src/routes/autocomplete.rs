//! Autocomplete endpoints - search endpoints designed to help data entry

use crate::domain::autocomplete::AuthorAutocompleteRequest;
use crate::domain::library::Author;
use crate::extractors::json::Json;
use crate::problem::Problem;
use crate::problem::types::ProblemType;
use crate::state::{StatefulRouter, WrappedState};
use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};

pub async fn authors(
    State(state): WrappedState,
    Query(query_payload): Query<AuthorAutocompleteRequest>,
) -> Response {
    let Ok(authors) = sqlx::query!(
        r#"
        SELECT * FROM authors
        WHERE first_name LIKE '%' || $1 || '%'
        OR last_name LIKE '%' || $2 || '%'
    "#,
        query_payload.first_name.unwrap_or_default(),
        query_payload.last_name.unwrap_or_default()
    )
    .fetch_all(&state.db)
    .await
    else {
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    let mapped_authors: Vec<Author> = authors
        .into_iter()
        .map(|r| Author {
            id: r.id,
            first_name: r.first_name,
            last_name: r.last_name,
        })
        .collect();

    Json(mapped_authors).into_response()
}

pub fn router() -> StatefulRouter {
    Router::new().route("/authors", get(authors))
}
