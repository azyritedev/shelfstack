//! Miscellaneous routes

use axum::Router;
use axum::routing::get;
use crate::state::StatefulRouter;

async fn healthcheck() -> &'static str {
    "Ok"
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/healthcheck", get(healthcheck))
}