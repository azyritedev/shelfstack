//! # Guard Extractors
//!
//! Special extractors that "protect" an endpoint by rejecting requests that do not pass certain
//! conditions (e.g. unauthenticated requests)

use crate::domain::auth::{AuthCookie, Member, MemberRole};
use crate::problem::types::ProblemType;
use crate::problem::Problem;
use crate::state::AppState;
use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::RequestPartsExt;
use axum_extra::extract::CookieJar;
use std::ops::Deref;

/// Checks the request contains a valid cookie and extracts the member's details, identifying who is
/// making the request.
///
/// Reads provided auth cookie and looks up details in cookies database table
pub struct MemberGuard(pub Member);

impl Deref for MemberGuard {
    type Target = Member;

    /// Provides access to the [`Member`] contained within
    ///
    /// [`Deref`] is okay to implement here because the newtype is a trivial marker to assert that
    /// [`Member`] has been obtained by verifying a client's cookies, rather than constructed
    /// otherwise.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<S> FromRequestParts<S> for MemberGuard
where
// Not generic over state used; fine because only applicable to this application
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Problem;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let cookies = CookieJar::from_request_parts(parts, state).await.unwrap(); // Infalliable
        let state = parts.extract_with_state::<AppState, _>(state).await.map_err(|_err| {
            Problem::new(StatusCode::INTERNAL_SERVER_ERROR).with_title("Internal server error") // state not available to provide base URI
        })?;

        let Some(cookie) = cookies.get(&state.config.auth_cookie_name) else {
            return Err(Problem::new(StatusCode::UNAUTHORIZED).with_type(&state.config.base_url, ProblemType::AuthRequired).with_title("Auth cookie not found"))
        };

        // Check validity
        // TODO: Refresh validity 
        let Ok(Some(member)) = sqlx::query_as!(Member,
            r#"
                -- must NOT use members.*, otherwise sqlx will complain about the roles columns _______________________________ forced type here
                SELECT members.id, members.first_name, members.last_name, members.created_at, members.role AS "role: MemberRole" FROM members
                JOIN cookies ON members.id = cookies.member_id
                WHERE
                    cookies.cookie_hash = $1 AND
                    cookies.sliding_expires_at > NOW() AND
                    cookies.fixed_expires_at > NOW()
            "#,
            &AuthCookie::hash_function(cookie.value())
        ).fetch_optional(&state.db).await else {
            return Err(Problem::new(StatusCode::UNAUTHORIZED).with_type(&state.config.base_url, ProblemType::AuthRequired).with_title("Auth cookie invalid"))
        };

        Ok(Self(member))
    }
}