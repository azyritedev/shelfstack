use axum::{Json, Router};
use axum::extract::State;
use axum::routing::post;
use crate::domain::auth::LoginRequest;
use crate::state::{AppState, StatefulRouter};

/// `/login` endpoint: user exchanges username and password for a cookie
async fn login(State(state): State<AppState>, Json(payload): Json<LoginRequest>) {
    
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/login", post(login))
}