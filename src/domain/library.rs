#[derive(Debug)]
pub struct Collection {
    pub id: String,
    pub name: String,
}

#[derive(Debug)]
pub struct Author {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
}

#[derive(Debug)]
pub struct BookAuthor {
    pub author: Author,
    pub priority: BookAuthorPriority,
}

#[derive(Debug)]
pub struct Book {
    pub id: i32,
    pub title: String,
    pub authors: Vec<BookAuthor>,
    pub collection: Vec<Collection>,
}

#[derive(Debug)]
pub enum BookAuthorPriority {
    Primary,
    Secondary,
    Editor,
}

#[derive(Debug)]
pub enum LoanStatus {
    Borrowed,
    Returned,
}

#[derive(Debug)]
pub struct Loan {}