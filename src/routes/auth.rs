use axum::{Router};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum_extra::extract::cookie::{Cookie, SameSite};
use axum_extra::extract::CookieJar;
use rand::distr::SampleString;
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};
use crate::domain::auth::LoginRequest;
use crate::extractors::json::Json;
use crate::problem::Problem;
use crate::problem::types::ProblemType;
use crate::state::{WrappedState, AppState, StatefulRouter};

// cookie expiry times
const SLIDING_EXPIRY: Duration = Duration::minutes(15);
const FIXED_EXPIRY: Duration = Duration::days(7);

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
    let cookie_text = {
        // SECURITY: ThreadRng uses a cryptographically-secure PRNG in the background
        let mut rng = rand::rng();
        format!("cc_{}", rand::distr::Alphanumeric.sample_string(&mut rng, 64))
    };
    let cookie_hash = Sha256::digest(&cookie_text);
    let now = OffsetDateTime::now_utc();
    let sliding_expiry = now + SLIDING_EXPIRY;
    let fixed_expiry = now + FIXED_EXPIRY;
    if let Err(err) = sqlx::query!(r#"
        INSERT INTO cookies (cookie_hash, member_id, sliding_expires_at, fixed_expires_at)
        VALUES ($1, $2, $3, $4);
    "#, cookie_hash.as_slice(), member_auth.member_id, sliding_expiry, fixed_expiry)
        .execute(&state.db)
        .await {
        error!(%err, "failed to insert cookie for user {}", member_auth.member_id)
    };

    (StatusCode::NO_CONTENT, cookies.add(
        Cookie::build((state.config.auth_cookie_name.clone(), cookie_text))
            .secure(true)
            .http_only(true)
            .same_site(SameSite::Lax)
            .build()
    )).into_response()
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/login", post(login))
}