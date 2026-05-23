use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AuthorAutocompleteRequest {
    pub search: Option<String>
}

#[derive(Debug, Serialize)]
pub struct AuthorAutocompleteResponse {
    pub id: String,
    pub label: String
}