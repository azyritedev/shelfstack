use crate::domain::auth::Member;
use crate::domain::auth::MemberRole;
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

impl Book {
    // pub async fn insert(self, db: &PgPool) -> Result<(), sqlx::Error> {
    //     // TODO: Insert Vecs
    //     let mut tx = db.begin().await?;
    //     let _result = sqlx::query(
    //         r#"
    //             INSERT INTO books (isbn, title)
    //             VALUES ($1::isbn13, $2)
    //         "#,
    //     )
    //     .bind(self.isbn.to_string())
    //     .bind(&self.title)
    //     .execute(&mut *tx)
    //     .await?;
    //
    //     let mut qb_authors: QueryBuilder<Postgres> =
    //         QueryBuilder::new(r#"INSERT INTO authors (id, first_name, last_name)"#);
    //     qb_authors
    //         .push_values(&self.authors, |mut b, author| {
    //             b.push_bind(&author.author.id)
    //                 .push_bind(&author.author.first_name)
    //                 .push_bind(&author.author.last_name);
    //         })
    //         .push("ON CONFLICT DO NOTHING");
    //
    //     qb_authors.build().execute(&mut *tx).await?;
    //
    //     let mut qb_book_authors: QueryBuilder<Postgres> =
    //         QueryBuilder::new(r#"INSERT INTO book_authors (book_isbn, author_id, priority)"#);
    //     qb_book_authors
    //         .push_values(self.authors, |mut b, author| {
    //             b.push_bind(self.isbn.to_string())
    //                 .push_bind(author.author.id)
    //                 .push_bind(author.priority);
    //         })
    //         .push("ON CONFLICT DO NOTHING");
    //
    //     qb_book_authors.build().execute(&mut *tx).await?;
    //
    //     let mut qb_collections: QueryBuilder<Postgres> =
    //         QueryBuilder::new(r#"INSERT INTO collections (id, name)"#);
    //     qb_collections
    //         .push_values(&self.collections, |mut b, coll| {
    //             b.push_bind(&coll.id).push_bind(&coll.name);
    //         })
    //         .push("ON CONFLICT DO NOTHING");
    //
    //     qb_collections.build().execute(&mut *tx).await?;
    //
    //     let mut qb_collection_books: QueryBuilder<Postgres> =
    //         QueryBuilder::new(r#"INSERT INTO collection_books (collection_id, book_isbn)"#);
    //     qb_collection_books
    //         .push_values(self.collections, |mut b, coll| {
    //             b.push_bind(coll.id).push_bind(self.isbn.to_string());
    //         })
    //         .push("ON CONFLICT DO NOTHING");
    //
    //     tx.commit().await?;
    //
    //     Ok(())
    // }
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, sqlx::Type)]
#[sqlx(type_name = "book_author_priority")]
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
    /// Fetch all loans belonging to a member
    ///
    /// Implementation naively fetches all loans belonging to a member initially then sends more
    /// database requests to fill out the required attached data e.g. Author, whilst holding open a
    /// transaction. May be better for performance to combine this into one database query with
    /// aggregating functions to reduce round-trips and tx open time. However, the current implementation
    /// still beats sending partial data to clients which need to later request more information over
    /// the network, thereby increasing client-server round trips, which are more taxing than server
    /// to database round trips.
    pub async fn by_member_id(db: &PgPool, member_id: &str) -> sqlx::Result<Vec<Self>> {
        let mut tx = db.begin().await?;
        let data = sqlx::query!(
            r#"
                SELECT
                    loans.id AS "loan_id", loans.created_at, loans.due_at, loans.status AS "status: LoanStatus", loans.renew_count,
                    members.id AS "member_id", members.first_name, members.last_name, members.role AS "member_role: MemberRole", members.created_at AS "member_created_at",
                    book_copies.id AS "book_copy_id", book_copies.isbn AS "isbn: Isbn13",
                    books.title
                FROM loans
                    JOIN members ON members.id = loans.member_id
                    JOIN book_copies ON book_copies.id = loans.book_copy
                    JOIN books ON book_copies.isbn = books.isbn
                WHERE loans.member_id = $1
            "#,
            member_id
        ).fetch_all(&mut *tx).await?;

        let mut loans: Vec<Loan> = vec![];
        for d in data {
            let isbn = d.isbn.to_string();
            // note: cannot be try_join!'ed due to mutable borrow of tx
            let authors = sqlx::query!(
                r#"
                    SELECT authors.id, authors.first_name, authors.last_name
                    FROM authors
                    JOIN book_authors ON book_authors.author_id = authors.id
                    WHERE book_authors.book_isbn = $1::isbn13
                "#,
                isbn as _
            )
            .fetch_all(&mut *tx)
            .await?;
            let collections = sqlx::query!(
                r#"
                    SELECT collections.id, collections.name FROM collections
                    JOIN collection_books ON collection_books.collection_id = collections.id
                    WHERE collection_books.book_isbn = $1::isbn13
                "#,
                isbn as _
            )
            .fetch_all(&mut *tx)
            .await?;

            let loan = Loan {
                id: d.loan_id,
                due_at: d.due_at,
                renew_count: d.renew_count,
                status: d.status,
                member: Member {
                    id: d.member_id,
                    role: d.member_role,
                    first_name: d.first_name,
                    last_name: d.last_name,
                    created_at: d.member_created_at,
                },
                book_copy: BookCopy {
                    id: d.book_copy_id,
                    book: Book {
                        isbn: d.isbn,
                        title: d.title,
                        authors: authors
                            .iter()
                            .map(|a| Author {
                                id: a.id.clone(),
                                first_name: a.first_name.clone(),
                                last_name: a.last_name.clone(),
                            })
                            .collect(),
                        collections: collections
                            .iter()
                            .map(|c| Collection {
                                id: c.id.clone(),
                                name: c.name.clone(),
                            })
                            .collect(),
                    },
                },
                created_at: d.created_at,
            };
            loans.push(loan);
        }

        Ok(loans)
    }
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
