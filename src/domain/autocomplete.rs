use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AutocompleteRequest {
    pub search: Option<String>
}

#[derive(Debug, Serialize)]
pub struct AutocompleteResponse {
    pub id: String,
    pub label: String
}