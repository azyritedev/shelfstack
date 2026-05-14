//! Data structures for handling ISBN13 identifiers

use sqlx::TypeInfo;
use std::error::Error;
use std::fmt::Display;
use std::sync::LazyLock;
use regex::Regex;
use serde::{Deserialize, Serialize};

/// Representation of a 13-digit International Standard Book Number (ISBN-13)
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String")] // forces validation of ISBNs
pub struct Isbn13(String);

impl Isbn13 {
    /// Create a new [`Isbn13`]. Fails with an [`Isbn13Error`] if the provided value is not a valid
    /// ISBN
    ///
    /// Provided value may be ISBN-13 or ISBN-10, but internally it will always be stored as an ISBN-13.
    pub fn new(value: &str) -> Result<Self, Isbn13Error> {
        // ISBN-10/13 checking regex explained
        //  ^ and $ match whole string
        //  (\d([- ])?){9} match first nine digits (same for ISBN-10 or 13), optionally any hyphens
        //  (x|X|\d|(\d([- ])?){3}\d) for ISBN-10, match last check digit (0-X, with X being 10) and
        //  for ISBN-13, just the last 3 digits (incl. hyphens)
        static RECHECKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d([- ])?){9}(x|X|\d|(\d([- ])?){3}\d)$").unwrap());
        // Match anything that isn't a digit or an X (i.e. match all the hyphens to get the number only)
        static REPLACER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^0-9Xx]").unwrap());

        if !RECHECKER.is_match(value) {
            return Err(Isbn13Error::Format)
        };

        let cleaned_value: String = REPLACER.replace_all(value, "").into();
        // ISBN-13
        if cleaned_value.len() == 13 {
            // Check EAN GS1 country codes, should be "Bookland" digits, 978 for converted ISBN-10s
            // and 979 for fresh ISBN-13s
            // See https://en.wikipedia.org/wiki/List_of_GS1_country_codes
            if &cleaned_value[..3] != "978" && &cleaned_value[..3] != "979" {
                return Err(Isbn13Error::Format)
            }

            if !isbn13_check(&cleaned_value) {
                return Err(Isbn13Error::CheckDigit)
            }

            return Ok(Isbn13(cleaned_value))
        }

        // ISBN-10 (conversion needed)
        if cleaned_value.len() == 10 {
            if !isbn10_check(&cleaned_value) {
                return Err(Isbn13Error::CheckDigit)
            }

            let mut isbn13 = format!("978{}", &cleaned_value[..9]);
            let check_digit = isbn13_calc_check(&isbn13);
            isbn13 = isbn13 + &check_digit.to_string();
            dbg!("ISBN13", &isbn13);

            return Ok(Isbn13(isbn13))
        }

        unreachable!("by regex")
    }
}

impl TryFrom<String> for Isbn13 {
    type Error = Isbn13Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Isbn13::new(&value)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Isbn13Error {
    #[error("invalid format")]
    Format,
    #[error("check digit invalid")]
    CheckDigit,
}

/// Calculate the check digit of an ISBN-13 identifier (can be missing check digit)
///
/// If the 13th check digit does exist, it is ignored and a new one is calculated.
fn isbn13_calc_check(value: &str) -> u64 {
    dbg!("isbn13_calc_check", value, &value[..12]);
    let mut num: u64 = value[..12].parse().unwrap();
    let mut sum: u64 = 0;

    for i in 1..13 {
        let weight = 1 + 2 * (i % 2);
        let digit = num % 10;
        sum += weight * digit;
        num /= 10 // advance to next digit
    }

    // Subtract, from ten, the remainder obtained when the sum is divided by 10
    // Then, if this is 10, (i.e. if sum was perfectly divisible by 10), then set it
    // to zero. (this is what the last % 10 on the right does)
    (10 - sum % 10) % 10
}

/// Verify the check digit on an otherwise well-formatted digit-only ISBN-13
///
/// See https://en.wikipedia.org/wiki/International_Article_Number#Calculation_examples
///
/// # Panics
/// If non-digits are provided such as hyphens
fn isbn13_check(value: &str) -> bool {
    let check: u64 = value[12..13].parse().unwrap();
    let calced_check = isbn13_calc_check(value);

    check == calced_check
}

/// Verify the check digit on an otherwise well-formatted digit-only ISBN-10
///
/// See https://en.wikipedia.org/wiki/ISBN#ISBN-10_check_digits
///
/// # Panics
/// If non-digits are provided such as hyphens
fn isbn10_check(value: &str) -> bool {
    // check digit must be handled separately because X = 10
    // cannot parse right away
    let check: u64 = match &value[9..10] {
        "X" | "x" => 10,
        _ => value[9..10].parse().unwrap() // 0-9 parse or panic otherwise
    };
    let mut num: u64 = value[..9].parse().unwrap();
    let mut sum: u64 = 0;

    for i in (1..10).rev() {
        let digit = num % 10;
        let weight = 11 - i;
        sum += weight * digit;
        num /= 10 // advance to next digit
    }
    sum += check;

    sum.is_multiple_of(11)
}

impl Display for Isbn13 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'a> sqlx::Decode<'a, sqlx::Postgres> for Isbn13 {
    fn decode(
        value: <sqlx::Postgres as sqlx::Database>::ValueRef<'a>
    ) -> Result<Isbn13, Box<dyn Error + 'static + Send + Sync>> {
        let str_val = <&str as sqlx::Decode<sqlx::Postgres>>::decode(value)?;

        Ok(Isbn13::new(str_val)?)
    }
}

impl sqlx::Type<sqlx::Postgres> for Isbn13 {
    fn type_info() -> sqlx::postgres::PgTypeInfo {
        sqlx::postgres::PgTypeInfo::with_name("isbn13")
    }

    fn compatible(ty: &sqlx::postgres::PgTypeInfo) -> bool {
        ty.name() == "isbn13"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use claim::assert_ok;

    const VALID_ISBN13: &[&str] = &[
        "9780140449235",
        "9780099511540",
        "9780140447477",
        "978-0-306-40615-7",
        "978-0-451-52493-5",
        "9781460758366"
    ];

    const VALID_ISBN10: &[&str] = &[
        "0306406152",
        "0-86381-580-4",
        "0-86243-680-X"
    ];

    const INVALID_ISBN: &[&str] = &[
        "random string",
        "101010101010101023"
    ];

    const INVALID_CHECK_ISBN: &[&str] = &[
        "030640615X"
    ];
    
    #[test]
    fn isbn13_creation() {
        for isbn13 in VALID_ISBN13 {
            assert_ok!(Isbn13::new(isbn13));
        }
    }

    #[test]
    fn isbn10_conversion_creation() {
        for isbn10 in VALID_ISBN10 {
            let isbn13 = assert_ok!(Isbn13::new(isbn10));
            assert!(isbn13_check(&isbn13.0));
        }
    }

    #[test]
    fn invalid_isbn() {
        for isbn in INVALID_ISBN {
            assert_eq!(Isbn13::new(isbn), Err(Isbn13Error::Format));
        }
    }

    #[test]
    fn invalid_check_digit() {
        for isbn in INVALID_CHECK_ISBN {
            assert_eq!(Isbn13::new(isbn), Err(Isbn13Error::CheckDigit));
        }
    }
}