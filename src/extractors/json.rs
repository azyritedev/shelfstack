use crate::problem::types::ProblemType;
use crate::problem::Problem;
use crate::state::AppState;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use bytes::{BufMut, BytesMut};
use http_serde::http::header;
use serde::Serialize;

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

impl<T> IntoResponse for Json<T>
where
    T: Serialize,
{
    fn into_response(self) -> Response {
        let mut buf = BytesMut::with_capacity(128).writer();
        let res = serde_json::to_writer(&mut buf, &self.0);

        match res {
            Ok(()) => ([(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("application/json; charset=utf-8"),
            )], buf.into_inner().freeze()).into_response(),
            Err(_err) => Problem::new(StatusCode::INTERNAL_SERVER_ERROR).with_title("Failed to serialize JSON").into_response()
        }
    }
}