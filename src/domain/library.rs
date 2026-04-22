use crate::domain::auth::MemberRole;
use crate::domain::auth::Member;
use crate::domain::isbn::Isbn13;
use serde::Serialize;
use sqlx::PgPool;
use time::OffsetDateTime;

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
    pub book_copy: BookCopy,
    pub created_at: OffsetDateTime,
    pub due_at: OffsetDateTime,
    pub status: LoanStatus,
    pub renew_count: i32,
}

impl Loan {
    pub async fn by_member_id(db: &PgPool, member_id: String) -> sqlx::Result<Self> {
        let data = sqlx::query!(
            r#"
                SELECT
                    loans.id AS "loan_id", loans.created_at, loans.due_at, loans.status AS "status: LoanStatus", loans.renew_count,
                    members.id, members.first_name, members.last_name, members.role AS "member_role: MemberRole", members.created_at AS "member_created_at",
                    book_copies.id AS "book_copy_id", book_copies.isbn AS "isbn: Isbn13",
                    books.title
                FROM loans
                    JOIN members ON members.id = loans.member_id
                    JOIN book_copies ON book_copies.id = loans.book_copy
                    JOIN books ON book_copies.isbn = books.isbn
                WHERE loans.member_id = $1
            "#,
            member_id
        ).fetch_one(db).await?;

        let isbn = data.isbn.to_string();
        let (authors, collections) = tokio::try_join!(
            sqlx::query!(
            r#"
                SELECT authors.id, authors.first_name, authors.last_name FROM authors
                JOIN book_authors ON book_authors.author_id = authors.id
                WHERE book_authors.book_isbn = $1::isbn13
            "#,
            isbn as _
        ).fetch_all(db),
             sqlx::query!(
            r#"
                SELECT collections.id, collections.name FROM collections
                JOIN collection_books ON collection_books.collection_id = collections.id
                WHERE collection_books.book_isbn = $1::isbn13
            "#,
            isbn as _
         ).fetch_all(db)
        )?;

        todo!()
    }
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