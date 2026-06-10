use crate::domain::auth::Member;
use crate::domain::isbn::Isbn13;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;

#[derive(Debug, Deserialize, Serialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Author {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Book {
    pub isbn: Isbn13,
    pub title: String,
    pub authors: Vec<Author>,
    pub collections: Vec<Collection>,
    pub copies: u32,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action")]
pub enum BookAuthorInsertRequest {
    Create {
        first_name: String,
        last_name: String,
    },
    Connect {
        id: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action")]
pub enum BookCollectionInsertRequest {
    Create { name: String },
    Connect { id: String },
}

#[derive(Debug, Deserialize)]
pub struct BookInsertRequest {
    pub isbn: Isbn13,
    pub title: String,
    pub authors: Vec<BookAuthorInsertRequest>,
    pub collections: Vec<BookCollectionInsertRequest>,
}

pub struct BookUpdateRequest {
    pub title: Option<String>,
    pub authors: Vec<BookAuthorInsertRequest>,
    pub collections: Vec<BookCollectionInsertRequest>,
}

/// Represents a single copy of a book the library holds
#[derive(Debug, Serialize, Deserialize)]
pub struct BookCopy {
    id: i32,
    book: Book,
}

#[derive(Debug, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "status")]
pub enum LoanStatus {
    Borrowed,
    Returned,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Loan {
    pub id: String,
    pub member: Member,
    pub book_copy: BookCopy,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub due_at: OffsetDateTime,
    pub status: LoanStatus,
    pub renew_count: i32,
}

impl Loan {
    /// Fetch all loans belonging to a member
    ///
    /// Improved implementation now uses database's native JSON aggregation features to increase
    /// efficiency and eliminate excessive round-trips.
    pub async fn by_member_id(
        db: &PgPool,
        member_id: &str,
        show_returned: bool,
    ) -> sqlx::Result<Vec<Self>> {
        let data = sqlx::query!(
            r#"
            SELECT DISTINCT ON (l.id) json_build_object(
               'id', l.id,
               'created_at', l.created_at,
               'due_at', l.due_at,
               'status', l.status,
               'renew_count', l.renew_count,
               'member', to_jsonb(m),
               'book_copy', json_build_object(
                       'id', abc.id,
                       'book', json_build_object(
                            'isbn', b.isbn,
                            'title', b.title,
                            'collections', jsonb_agg(DISTINCT c),
                            'authors', jsonb_agg(DISTINCT a),
                            'copies', COUNT(DISTINCT abc.id)
                       )
                   )
               )
            FROM loans AS l
                JOIN members AS m ON l.member_id = m.id
                JOIN book_copies AS bc ON l.book_copy = bc.id

                -- resolve books
                JOIN books AS b ON bc.isbn = b.isbn
                JOIN collection_books AS cb ON b.isbn = cb.book_isbn
                JOIN collections AS c ON cb.collection_id = c.id
                JOIN book_authors AS ba ON b.isbn = ba.book_isbn
                JOIN authors AS a ON ba.author_id = a.id
                JOIN book_copies AS abc ON b.isbn = bc.isbn
            WHERE l.member_id = $1 AND ($2 OR status = 'Borrowed')
            GROUP BY l.id, b.isbn, m.id, abc.id
            ORDER BY l.id DESC -- to pick DISTINCT survivors
            "#,
            member_id,
            show_returned
        )
        .fetch_all(db)
        .await?;

        let loans = data
            .into_iter()
            .map(|v| {
                serde_json::from_value(v.json_build_object.unwrap_or_default())
                    .expect("database returned invalid json")
            })
            .collect();

        Ok(loans)
    }
}

#[derive(Debug, Deserialize)]
pub struct LoanRequest {
    pub book_copy_id: i32,
}

#[derive(Debug, Serialize, sqlx::Type)]
#[sqlx(type_name = "reservation_status")]
pub enum ReservationStatus {
    Pending,
    Ready, // for pickup
    Cancelled,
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
    pub expires_at: Option<OffsetDateTime>,
}
