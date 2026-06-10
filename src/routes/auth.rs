//! Authentication-related routes handling login, logout and user information

use crate::domain::auth::{AuthCookie, LoginRequest};
use crate::extractors::guards::MemberGuard;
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
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct SignupRequest {
    pub first_name: String,
    pub last_name: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
struct SignupResponse {
    pub id: String,
}

async fn signup(State(state): WrappedState, Json(payload): Json<SignupRequest>) -> Response {
    let Ok(mut tx) = state.db.begin().await else {
        error!("Failed to acquire tx for new account");
        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };
    let Ok(existing_members) = sqlx::query!(r#"SELECT COUNT(id) AS "count!" FROM members"#)
        .fetch_one(&mut *tx)
        .await
    else {
        error!("failed to lookup existing member count");

        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    let new_id = { format!("WX{:0>8}", existing_members.count + 1) };

    let Ok(password_hash) = bcrypt::hash(payload.password, 12) else {
        error!("Failed to hash new password!");

        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    let Ok(new_member) = sqlx::query!(
        r#"
        INSERT INTO members (id, first_name, last_name)
        VALUES ($1, $2, $3)
        RETURNING id
    "#,
        new_id,
        payload.first_name.trim(),
        payload.last_name.trim()
    )
    .fetch_one(&mut *tx)
    .await
    else {
        error!("Failed to insert new member!");

        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    if let Err(err) = sqlx::query!(
        r#"
        INSERT INTO member_auth (member_id, password_hash)
        VALUES ($1, $2)
    "#,
        &new_member.id,
        password_hash
    )
    .execute(&mut *tx)
    .await
    {
        error!(%err, "Failed to insert new password hash");

        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    if let Err(err) = tx.commit().await {
        error!(%err, "Failed to commit new user");

        return Problem::new(StatusCode::INTERNAL_SERVER_ERROR)
            .with_type(&state.config.base_url, ProblemType::InternalServerError)
            .into_response();
    };

    Json(SignupResponse { id: new_member.id }).into_response()
}

/// `/login` endpoint: user exchanges username and password for a cookie
#[axum::debug_handler(state = AppState)]
async fn login(
    State(state): WrappedState,
    cookies: CookieJar,
    Json(payload): Json<LoginRequest>,
) -> Response {
    let Ok(member_auth) = sqlx::query!(
        r#"
        SELECT * FROM member_auth
        WHERE member_id = $1
    "#,
        payload.id
    )
    .fetch_one(&state.db)
    .await
    else {
        return Problem::new(StatusCode::BAD_REQUEST)
            .with_type(&state.config.base_url, ProblemType::AuthLoginIncorrect)
            .into_response();
    };

    // check password hash
    let valid = bcrypt::verify(payload.password, member_auth.password_hash.as_str())
        .unwrap_or_else(|err| {
            error!(%err, "failed to perform hashing on password");
            false // pretend password was just incorrect instead of displaying error message
        });

    if !valid {
        return Problem::new(StatusCode::BAD_REQUEST)
            .with_type(&state.config.base_url, ProblemType::AuthLoginIncorrect)
            .into_response();
    }

    // user is verified, generate cookie

    // isolate scope: rng is !Send so it clashes with axum
    let cookie = AuthCookie::generate();
    if let Err(err) = sqlx::query!(
        r#"
        INSERT INTO cookies (cookie_hash, member_id, sliding_expires_at, fixed_expires_at)
        VALUES ($1, $2, $3, $4);
    "#,
        &cookie.hash(),
        member_auth.member_id,
        cookie.sliding_expiry,
        cookie.fixed_expiry
    )
    .execute(&state.db)
    .await
    {
        error!(%err, "failed to insert cookie for user {}", member_auth.member_id)
    };

    (
        StatusCode::NO_CONTENT,
        cookies.add(
            Cookie::build((state.config.auth_cookie_name.clone(), cookie.value))
                .secure(true)
                .http_only(true)
                .same_site(SameSite::Lax)
                .expires(cookie.fixed_expiry)
                .path("/api")
                .build(),
        ),
    )
        .into_response()
}

async fn logout(State(state): WrappedState, cookies: CookieJar) -> impl IntoResponse {
    let mut modified_cookies = cookies;
    if let Some(cookie) = modified_cookies.get(&state.config.auth_cookie_name) {
        // delete session in database
        if let Err(err) = sqlx::query!(
            "DELETE FROM cookies WHERE cookie_hash = $1",
            &AuthCookie::hash_function(cookie.value())
        )
        .execute(&state.db)
        .await
        {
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
        .route("/signup", post(signup))
        .route("/login", post(login))
        .route("/logout", get(logout))
        .route("/whoami", get(whoami))
}
