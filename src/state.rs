use std::convert::Infallible;
use crate::config::{Config};
use axum::{Router, extract::State};
use sqlx::PgPool;
use std::ops::Deref;
use std::sync::Arc;
use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;

pub type StatefulRouter = Router<AppState>;

pub type WrappedState = State<AppState>;

/// New-type wrapper for [`InnerState`].
///
/// Required by axum to be [Clone]-able thus an [`Arc`] is used
#[derive(Clone)]
pub struct AppState(Arc<InnerState>);

/// Required to avoid having to write `state.0.prop` every time (removes need to call `.0`)
impl Deref for AppState {
    type Target = InnerState;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<InnerState> for AppState {
    fn from(inner: InnerState) -> Self {
        Self(Arc::new(inner))
    }
}

// Required for guards to function properly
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
    pub config: Config,
    pub db: PgPool,
}
