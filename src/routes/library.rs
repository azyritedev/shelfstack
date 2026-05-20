use crate::extractors::guards::MemberGuard;
use crate::state::{StatefulRouter, WrappedState};
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use crate::domain::library::{Book, BookInsertRequest};
use crate::extractors::json::Json;

async fn books_create(State(_state): WrappedState, MemberGuard(_member): MemberGuard, Json(payload): Json<BookInsertRequest>) -> Response {
    ().into_response()
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/books", post(books_create))
}