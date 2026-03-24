use serde::Deserialize;

#[derive(Deserialize)]
pub struct LoginRequest {
    // Library card number
    pub id: String,
    pub password: String,
}