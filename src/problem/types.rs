use axum::http::uri::{InvalidUri, PathAndQuery};
use serde::{Deserialize, Serialize};
use strum::{Display, IntoStaticStr};

/// Standardized [`Problem`] types for use with RFC 9457-compliant error responses.
///
/// Note: When displayed or stringified, kebab-case is used.
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq, Hash, IntoStaticStr, Display)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum ProblemType {
    AuthRequired,
    AuthLoginIncorrect,
    AuthNoPermission,
    AuthSuspended,
    NoRenewsLeft,
    LoanNotFound,
    BookNotFound,
    DuplicateError,
    JsonDeserializationError,
    InvalidPayload,
    InvalidParameter,
    InternalServerError
}

impl ProblemType {
    /// Get the slug type identifier (kebab-cased) by converting into a `&'static str`
    ///
    /// Typically attached as a path to a larger problem URI
    pub fn slug(self) -> &'static str {
        self.into()
    }

    /// General human-readable description of the problem type, to be displayed when dereferencing
    /// the problem type URI
    pub const fn description(self) -> &'static str {
        match self {
            Self::AuthRequired => "This resource requires authentication, and you are not authenticated",
            Self::AuthLoginIncorrect => "User ID or password was incorrect",
            Self::AuthNoPermission => "You are not authorized to perform this action",
            Self::AuthSuspended => "You are currently suspended from borrowing",
            Self::NoRenewsLeft => "You can not renew this loan any longer",
            Self::LoanNotFound => "Loan not found",
            Self::BookNotFound => "Book not found",
            Self::DuplicateError => "That record already exists",
            Self::JsonDeserializationError => "JSON deserialization error",
            Self::InvalidPayload => "Payload body invalid",
            Self::InvalidParameter => "Invalid parameter",
            Self::InternalServerError => "Internal server error",
        }
    }
}

// conversion into PathAndQuery to be used to construct a URI
impl TryInto<PathAndQuery> for ProblemType {
    type Error = InvalidUri;

    fn try_into(self) -> Result<PathAndQuery, Self::Error> {
        format!("/api/docs/{}", self.slug()).try_into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_problem_type() {
        assert_eq!(ProblemType::JsonDeserializationError.slug(), "json-deserialization-error");
    }

    #[test]
    fn deserialize_problem_type() {
        let slug = "\"auth-login-incorrect\""; // parsing as JSON
        let problem_type = serde_json::from_str::<ProblemType>(slug).unwrap();
        assert_eq!(ProblemType::AuthLoginIncorrect, problem_type);
    }
}