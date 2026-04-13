//! Implementation of RFC 9457 (Problem Details for HTTP APIs)

pub mod types;

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header, Uri};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use std::collections::BTreeMap;
use crate::problem::types::ProblemType;

pub struct Problem {
    pub status_code: StatusCode,
    pub body: BTreeMap<String, Value>, // prefer ordered
}

impl Problem {
    /// Create new [`Problem`] details
    pub fn new<S>(status_code: S) -> Self
    where
        S: Into<StatusCode>,
    {
        Problem {
            status_code: status_code.into(),
            body: BTreeMap::new(),
        }
    }

    /// Specify the type member to attach to this problem. This field must be a URI if specified in
    /// accordance to RFC 9457
    #[must_use]
    pub fn with_type(self, base_url: &Uri, path: ProblemType) -> Self
    {
        let parts = base_url.clone().into_parts();
        let uri =  Uri::builder()
            .scheme(parts.scheme.unwrap())
            .authority(parts.authority.unwrap())
            .path_and_query(path)
            .build().expect("Failed to build Problem type URI");
        self.with_value("type", format!("{uri}"))
    }

    /// Specify the "title" to use for the problem.
    ///
    /// According to RFC 9457, this value is advisory-only for users
    #[must_use]
    pub fn with_title<S>(self, value: S) -> Self
    where
        S: Into<String>,
    {
        self.with_value("title", value.into())
    }

    /// Specify the "detail" field
    ///
    /// RFC 9457 states that consumers should not parse this field for information and is advisory
    /// only
    #[must_use]
    pub fn with_detail<S>(self, value: S) -> Self
    where
        S: Into<String>,
    {
        self.with_value("detail", value.into())
    }

    /// Specify an arbitrary value to include in the [`Problem`]. These values will be included with
    /// the JSON body
    ///
    /// # Parameters
    /// - `key` - The key for the value.
    /// - `value` - The value itself. Must be a valid JSON [`Value`]
    #[must_use]
    pub fn with_value<K, V>(mut self, key: K, value: V) -> Self
    where
        K: Into<String>,
        V: Into<Value>,
    {
        self.body.insert(key.into(), value.into());

        self
    }
}

impl<S> From<S> for Problem
where
    S: Into<StatusCode>,
{
    fn from(value: S) -> Self {
        Self::new(value)
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        if self.body.is_empty() {
            self.status_code.into_response()
        } else {
            let body = Json(self.body);
            let mut response = (self.status_code, body).into_response();

            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/problem+json"),
            );
            response
        }
    }
}
