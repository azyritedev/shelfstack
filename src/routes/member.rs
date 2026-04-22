use crate::domain::library::LoanStatus;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Router;
use axum::routing::get;
use serde::{Deserialize, Deserializer};
use crate::domain::auth::MemberRole;
use crate::extractors::guards::MemberGuard;
use crate::problem::Problem;
use crate::problem::types::ProblemType;
use crate::state::{StatefulRouter, WrappedState};

/// MemberId is not checked for validity
#[derive(Debug)]
enum MemberIdOrMe {
    Me,
    MemberId(String)
}

impl<'de> Deserialize<'de> for MemberIdOrMe {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;

        if s.eq_ignore_ascii_case("me") {
            Ok(MemberIdOrMe::Me)
        } else {
            Ok(MemberIdOrMe::MemberId(s))
        }
    }
}

/// Get a member's loans
async fn loans(State(state): WrappedState, Path(target_id): Path<MemberIdOrMe>, MemberGuard(member): MemberGuard) -> Response {
    use MemberIdOrMe::*;

    match target_id {
        Me => {
            todo!()
        }
        MemberId(target_id) => {
            if member.role < MemberRole::Librarian {
                return Problem::new(StatusCode::FORBIDDEN)
                    .with_title("This action is restricted to Librarians or higher")
                    .with_type(&state.config.base_url, ProblemType::AuthNoPermission)
                    .into_response()
            }

            todo!()
        }
    }
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/{id}/loans", get(loans))
}