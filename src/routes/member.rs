use axum::extract::Path;
use axum::response::IntoResponse;
use axum::Router;
use axum::routing::get;
use serde::{Deserialize, Deserializer};
use crate::extractors::guards::MemberGuard;
use crate::state::StatefulRouter;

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

async fn loans(Path(member_id): Path<MemberIdOrMe>, MemberGuard(member): MemberGuard) -> impl IntoResponse {
    use MemberIdOrMe::*;

    match member_id {
        Me => {}
        MemberId(member_id) => {}
    }
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/{id}/loans", get(loans))
}