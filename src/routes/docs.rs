//! Effectively dummy routes for API documentation, primarily for dereferencing [`Problem`] type URIs

use crate::state::StatefulRouter;
use axum::routing::get;
use axum::Router;

async fn auth_required() -> &'static str { "This resource requires authentication, and you are not authenticated" }

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/auth-required", get(auth_required))
}