//! Kysely's `sanitize-identifiers.test.ts`, for SQLite and Postgres: `ported 2 / skipped 0 of 2`.
//!
//! Kysely sets a column named `last_name"`` ` through `set(object)`; here it is one `set` call.

#[macro_use]
mod common;

use common::{expected, test_sql_mysql, test_sql_without_mysql};

#[test]
fn should_escape_identifier_quotes() {
    let build = |db: &kiseri::Kiseri| {
        db.update_table("wizard")
            .set("first_name", "Harry")
            .set("last_name\"`", "Granger")
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name""`" = $2"#,
            params!["Harry", "Granger"],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name""`" = ?"#,
            params!["Harry", "Granger"],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            r#"update `wizard` set `first_name` = ?, `last_name"``` = ?"#,
            params!["Harry", "Granger"],
        ),
    );
}

#[test]
fn should_escape_multiple_identifier_quotes() {
    let build = |db: &kiseri::Kiseri| {
        db.update_table("wizard")
            .set("first_name", "Harry")
            .set("last_name\"\"``", "Granger")
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"update "wizard" set "first_name" = $1, "last_name""""``" = $2"#,
            params!["Harry", "Granger"],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "last_name""""``" = ?"#,
            params!["Harry", "Granger"],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            r#"update `wizard` set `first_name` = ?, `last_name""````` = ?"#,
            params!["Harry", "Granger"],
        ),
    );
}
