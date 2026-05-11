use crate::extractors::guards::MemberGuard;
use crate::state::{StatefulRouter, WrappedState};
use axum::extract::State;
use axum::routing::post;
use axum::Router;

async fn books_create(State(_state): WrappedState, MemberGuard(_member): MemberGuard) {

}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/books", post(books_create))
}