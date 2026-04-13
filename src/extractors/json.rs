use axum::extract::{FromRequest, Request};
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use crate::problem::Problem;
use crate::problem::types::ProblemType;
use crate::state::{AppState};

/// Customized JSON extractor with problem-type response
pub struct Json<T>(pub T);

impl <T> FromRequest<AppState> for Json<T>
where
    axum::Json<T>: FromRequest<AppState, Rejection = JsonRejection>,
{
    type Rejection = Problem;

    async fn from_request(req: Request, state: &AppState) -> Result<Self, Self::Rejection> {
        let (parts, body) = req.into_parts();

        let req = Request::from_parts(parts, body);

        // Run original extractor but handle rejections separately
        match axum::Json::<T>::from_request(req, state).await {
            Ok(value ) => Ok(Self(value.0)),
            Err(rejection ) => {
                Err(
                    Problem::new(StatusCode::UNPROCESSABLE_ENTITY)
                        .with_type(&state.config.base_url, ProblemType::JsonDeserializationError)
                        .with_title("Failed to deserialize JSON body")
                        .with_detail(rejection.body_text())
                )
            }
        }

    }
}