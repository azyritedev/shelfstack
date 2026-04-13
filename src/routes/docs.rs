//! Effectively dummy routes for API documentation, primarily for dereferencing [`Problem`] type URIs

use axum::extract::Path;
use axum::response::IntoResponse;
use crate::state::StatefulRouter;
use axum::routing::get;
use axum::Router;
use axum_extra::routing::TypedPath;
use serde::Deserialize;
use crate::problem::types::ProblemType;

#[derive(Debug, Deserialize, TypedPath)]
#[typed_path("/api/docs/{problem}")]
struct ProblemPath {
    problem: ProblemType
}

async fn problem_doc(Path(ProblemPath { problem }): Path<ProblemPath>) -> impl IntoResponse {
    problem.description()
}

pub fn router() -> StatefulRouter {
    Router::new()
        .route("/{problem}", get(problem_doc))
}