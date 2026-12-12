//! Kysely's `sanitize-identifiers.test.ts`, for SQLite and Postgres: `ported 2 / skipped 0 of 2`.
//!
//! Kysely sets a column named `last_name"`` ` through `set(object)`; here it is one `set` call.

#[macro_use]
mod common;

use common::{expected, test_sql};

#[test]
fn should_escape_identifier_quotes() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Harry")
                .set("last_name\"`", "Granger")
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name""`" = $2"#,
            params!["Harry", "Granger"],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name""`" = ?"#,
            params!["Harry", "Granger"],
        ),
    );
}

#[test]
fn should_escape_multiple_identifier_quotes() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Harry")
                .set("last_name\"\"``", "Granger")
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name""""``" = $2"#,
            params!["Harry", "Granger"],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name""""``" = ?"#,
            params!["Harry", "Granger"],
        ),
    );
}
