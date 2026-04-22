use serde::Serialize;
use time::OffsetDateTime;
use crate::domain::auth::Member;
use crate::domain::isbn::Isbn13;

#[derive(Debug, Serialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct Author {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
}

#[derive(Debug, Serialize)]
pub struct BookAuthor {
    pub author: Author,
    pub priority: BookAuthorPriority,
}

#[derive(Debug, Serialize)]
pub struct Book {
    pub isbn: Isbn13,
    pub title: String,
    pub authors: Vec<BookAuthor>,
    pub collection: Vec<Collection>,
}

#[derive(Debug, Serialize)]
pub enum BookAuthorPriority {
    Primary,
    Secondary,
    Editor,
}

/// Represents a single copy of a book the library holds
#[derive(Debug, Serialize)]
pub struct BookCopy {
    id: i32,
    book: Book,
}

#[derive(Debug, Serialize, sqlx::Type)]
#[sqlx(type_name = "status")]
pub enum LoanStatus {
    Borrowed,
    Returned,
}

#[derive(Debug, Serialize)]
pub struct Loan {
    pub id: String,
    pub member: Member,
    pub book: Book,
    pub created_at: OffsetDateTime,
    pub due_at: OffsetDateTime,
    pub status: LoanStatus,
    pub renew_count: i32,
}

#[derive(Debug, Serialize, sqlx::Type)]
#[sqlx(type_name = "reservation_status")]
pub enum ReservationStatus {
    Pending,
    Ready, // for pickup
    Cancelled
}

#[derive(Debug, Serialize)]
pub struct Reservation {
    pub id: String,
    pub status: ReservationStatus,
    pub member: Member,
    pub book: Book,
    pub fulfilled_by_loan: Option<Loan>,
    pub created_at: OffsetDateTime,
    pub ready_at: Option<OffsetDateTime>,
    pub expires_at: Option<OffsetDateTime>
}