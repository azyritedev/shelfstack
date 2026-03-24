use crate::config::ArcConfig;
use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;
use axum::{Router, extract::State};
use sqlx::PgPool;
use std::convert::Infallible;
use std::sync::Arc;

pub type StatefulRouter = Router<AppState>;
pub type ArcState = State<AppState>;

/// New-type wrapper for [`InnerState`].
///
/// Required by axum to be [Clone]-able thus an [`Arc`] is used
#[derive(Clone)]
pub struct AppState(Arc<InnerState>);

impl From<InnerState> for AppState {
    fn from(inner: InnerState) -> Self {
        Self(Arc::new(inner))
    }
}

impl<S> FromRequestParts<S> for AppState
where
    Self: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(_parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self::from_ref(state))
    }
}

pub struct InnerState {
    pub config: ArcConfig,
    pub db: PgPool,
}
