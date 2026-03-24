use axum::Router;
use crate::state::StatefulRouter;

async fn login() {}

pub fn router() -> StatefulRouter {
    Router::new()

}