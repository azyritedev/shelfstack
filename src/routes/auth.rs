//! Authentication-related routes handling login, logout and user information

use crate::domain::auth::{AuthCookie, LoginRequest};
use crate::extractors::json::Json;
use crate::problem::types::ProblemType;
use crate::problem::Problem;
use crate::state::{AppState, StatefulRouter, WrappedState};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use axum_extra::extract::cookie::{Cookie, SameSite};
use axum_extra::extract::CookieJar;
use crate::extractors::guards::MemberGuard;

/// `/login` endpoint: user exchanges username and password for a cookie
#[axum::debug_handler(state = AppState)]
async fn login(
    State(state): WrappedState,
    cookies: CookieJar,
    Json(payload): Json<LoginRequest>
) -> Response {
    let Ok(member_auth) = sqlx::query!(r#"
        SELECT * FROM member_auth
        WHERE member_id = $1
    "#, payload.id).fetch_one(&state.db).await else {
        return Problem::new(StatusCode::BAD_REQUEST).with_type(&state.config.base_url, ProblemType::AuthLoginIncorrect).into_response();
    };

    // check password hash
    let valid = bcrypt::verify(payload.password, member_auth.password_hash.as_str())
        .unwrap_or_else(|err| {
            error!(%err, "failed to perform hashing on password");
            false // pretend password was just incorrect instead of displaying error message
        });

    if !valid {
        return Problem::new(StatusCode::BAD_REQUEST).with_type(&state.config.base_url, ProblemType::AuthLoginIncorrect).into_response();
    }

    // user is verified, generate cookie

    // isolate scope: rng is !Send so it clashes with axum
    let cookie = AuthCookie::generate();
    if let Err(err) = sqlx::query!(r#"
        INSERT INTO cookies (cookie_hash, member_id, sliding_expires_at, fixed_expires_at)
        VALUES ($1, $2, $3, $4);
    "#, &cookie.hash(), member_auth.member_id, cookie.sliding_expiry, cookie.fixed_expiry)
        .execute(&state.db)
        .await {
        error!(%err, "failed to insert cookie for user {}", member_auth.member_id)
    };

    (StatusCode::NO_CONTENT, cookies.add(
        Cookie::build((state.config.auth_cookie_name.clone(), cookie.value))
            .secure(true)
            .http_only(true)
            .same_site(SameSite::Lax)
            .expires(cookie.fixed_expiry)
            .build()
    )).into_response()
}

async fn logout(State(state): WrappedState, cookies: CookieJar) -> impl IntoResponse {
    let mut modified_cookies = cookies;
    if let Some(cookie) = modified_cookies.get(&state.config.auth_cookie_name) {
        // delete session in database
        if let Err(err) = sqlx::query!("DELETE FROM cookies WHERE cookie_hash = $1", &AuthCookie::hash_function(cookie.value()))
            .execute(&state.db)
            .await {
            error!(%err, "failed to delete cookie in db on logout")
        };
    };
    modified_cookies = modified_cookies.remove(state.config.auth_cookie_name.clone()); // no-op if not exists

    (StatusCode::NO_CONTENT, modified_cookies)
}

async fn whoami(MemberGuard(member): MemberGuard) -> impl IntoResponse {
    Json(member)
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/login", post(login))
        .route("/logout", get(logout))
        .route("/whoami", get(whoami))
}