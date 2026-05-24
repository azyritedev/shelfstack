//! Autocomplete endpoints - search endpoints designed to help data entry

use crate::domain::autocomplete::{AutocompleteRequest, AutocompleteResponse};
use crate::extractors::json::Json;
use crate::problem::types::ProblemType;
use crate::problem::Problem;
use crate::state::{StatefulRouter, WrappedState};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

pub async fn authors(
    State(state): WrappedState,
    Query(query_payload): Query<AutocompleteRequest>,
) -> Response {
    let search = query_payload.search.unwrap_or_default();
    if search.trim().is_empty() {
        return Json::<Vec<()>>(vec![]).into_response(); // skip query if empty
    }

    let Ok(authors) = sqlx::query!(
        r#"
        SELECT * FROM authors
        WHERE
            -- exclude search on column if empty
            ($1 != '' AND first_name ILIKE '%' || $1 || '%') OR
            ($1 != '' AND last_name ILIKE '%' || $1 || '%')
    "#,
        search.trim()
    )
    .fetch_all(&state.db)
    .await
    else {
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_title("Autocomplete failed")
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    let mapped_authors: Vec<_> = authors
        .into_iter()
        .map(|r| AutocompleteResponse {
            id: r.id,
            label: format!("{} {}", r.first_name, r.last_name),
        })
        .collect();

    Json(mapped_authors).into_response()
}

pub async fn collections(
    State(state): WrappedState,
    Query(query_payload): Query<AutocompleteRequest>,
) -> Response {
    let search = query_payload.search.unwrap_or_default();
    if search.trim().is_empty() {
        return Json::<Vec<()>>(vec![]).into_response(); // skip query if empty
    }

    let Ok(collections) = sqlx::query!(
        r#"
        SELECT * FROM collections
            WHERE name ILIKE '%' || $1 || '%'
    "#,
        search.trim()
    )
    .fetch_all(&state.db)
    .await
    else {
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_title("Autocomplete failed")
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    Json(
        collections
            .into_iter()
            .map(|c| AutocompleteResponse {
                id: c.id,
                label: c.name,
            })
            .collect::<Vec<_>>(),
    )
    .into_response()
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/authors", get(authors))
        .route("/collections", get(collections))
}
