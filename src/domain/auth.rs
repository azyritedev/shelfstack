use rand::distr::SampleString;
use serde::{Serialize, Deserialize};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};

#[derive(Deserialize)]
pub struct LoginRequest {
    // Library card number
    pub id: String,
    pub password: String,
}

/// Represents an authentication cookie sent to a client
pub struct AuthCookie {
    // Cookie value (not the hash)
    pub value: String,
    pub sliding_expiry: OffsetDateTime,
    pub fixed_expiry: OffsetDateTime,
}

impl AuthCookie {
    // cookie expiry times
    pub const SLIDING_EXPIRY: Duration = Duration::minutes(15);
    pub const FIXED_EXPIRY: Duration = Duration::days(7);

    /// Compute the hash of the cookie value
    pub fn hash(&self) -> [u8; 32] {
        Self::hash_function(&self.value)
    }

    /// Compute the hash of a value using the defined hash function.
    ///
    /// The hash function used is SHA256
    pub fn hash_function(data: impl AsRef<[u8]>) -> [u8; 32] {
        // WARNING: Changing the hash algorithm used is a BREAKING change and will invalidate all
        // existing sessions
        Sha256::digest(data).into()
    }

    /// Generate a new [`AuthCookie`]
    pub fn generate() -> Self {
        // SECURITY: ThreadRng uses a cryptographically-secure PRNG (specific CSPRNG may change)
        let mut rng = rand::rng();
        let now = OffsetDateTime::now_utc();
        Self {
            value: format!("cc_{}", rand::distr::Alphanumeric.sample_string(&mut rng, 64)),
            sliding_expiry: now + Self::SLIDING_EXPIRY,
            fixed_expiry: now + Self::FIXED_EXPIRY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, sqlx::Type, Deserialize, Serialize)]
#[sqlx(type_name = "member_role")]
pub enum MemberRole {
    Patron,
    Librarian,
    Administrator // must be in this order for PartialOrd to be effective
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Member {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
    pub role: MemberRole,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[cfg(test)]
mod tests {
    use crate::domain::auth::MemberRole;

    #[test]
    fn member_role_order() {
        assert!(MemberRole::Administrator > MemberRole::Librarian);
        assert!(MemberRole::Librarian > MemberRole::Patron);
    }
}
