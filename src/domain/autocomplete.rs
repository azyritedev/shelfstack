use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct AuthorAutocompleteRequest {
    pub first_name: Option<String>,
    pub last_name: Option<String>
}