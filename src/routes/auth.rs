use axum::{Json, Router};
use crate::domain::auth::LoginRequest;
use crate::state::StatefulRouter;

async fn login(Json(payload): Json<LoginRequest>) {}

pub fn router() -> StatefulRouter {
    Router::new()

}