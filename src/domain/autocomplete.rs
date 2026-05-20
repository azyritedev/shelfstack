use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct AuthorAutocompleteRequest {
    pub search: Option<String>
}