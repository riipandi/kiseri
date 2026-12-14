//! Kysely's `delete.test.ts`, for SQLite and Postgres: `ported 6 / skipped 31 of 37`.
//!
//! Skipped, with the feature each waits for:
//!
//! - `order_by` and `limit` on a delete: "should order and limit the deleted rows", "should order
//!   and limit the amount of deleted rows and return"
//! - the conditional `$if` helper: "conditional returning statement should add optional fields"
//! - `using` (Postgres and MySQL): "should delete from t1 using t2", "should delete from t1 using
//!   t2, t3", "should delete from t1 using t2, t3 returning t2.column", "should delete from t1
//!   using t2, t3 returning t2.*", "should delete from t1 using t2, t3 returning *" (two cases),
//!   "should delete from t1 using t2, t3 returning t1.*, t2.*", "should delete from t1 using t2,
//!   t3 returning t2.*" (second case), and MySQL's "should delete from t1 using t1 inner join
//!   t2", "should delete from t1 using t1 left join t2", "should delete from t1 using t1 inner
//!   join t2 left join t3", "should delete from t1 using t1, t2", "should delete from t1 using
//!   t1, t2 inner join t3", "should delete from t1 using t1, t2 left join t3", "should delete
//!   from t1, t2 using t1 inner join t2", "should delete from t1, t2 using t1 left join t2",
//!   "should delete from t1, t2 using t1 inner join t2 inner join t3", "should delete from t1, t2
//!   using t1 inner join t2 left join t3", "should delete from t1, t2 using t1 left join t2 left
//!   join t3", "should delete from t1, t2, t3 using t1 inner join t2 inner join t3", "should
//!   delete from t1, t2, t3 using t1 inner join t2 left join t3", "should delete from t1, t2, t3
//!   using t1 left join t2 left join t3"
//! - `returning_all` for one table: "should delete from t1 returning t1.*"
//! - `modify_end`: "modifyEnd should add arbitrary SQL to the end of the query"
//! - `top`, `output`, which only MSSQL has (no SQLite or Postgres expectation): "should delete
//!   top", "should delete top percent", "should return deleted rows when `output` is used",
//!   "conditional `output` statement should add optional fields"

#[macro_use]
mod common;

use common::{expected, lines, test_sql, test_sql_postgres};

#[test]
fn should_delete_one_row() {
    test_sql(
        |db| db.delete_from("wizard").and_where("house_id", "=", 1).compile(),
        expected(r#"delete from "wizard" where "house_id" = $1"#, params![1]),
        expected(r#"delete from "wizard" where "house_id" = ?"#, params![1]),
    );
}

#[test]
fn should_delete_two_rows() {
    test_sql(
        |db| {
            db.delete_from("wizard")
                .and_where_expr(|eb| {
                    eb.or([
                        eb.cmp("first_name", "=", "Hermione"),
                        eb.cmp("first_name", "=", "Harry"),
                    ])
                })
                .compile()
        },
        expected(
            r#"delete from "wizard" where ("first_name" = $1 or "first_name" = $2)"#,
            params!["Hermione", "Harry"],
        ),
        expected(
            r#"delete from "wizard" where ("first_name" = ? or "first_name" = ?)"#,
            params!["Hermione", "Harry"],
        ),
    );
}

#[test]
fn should_delete_zero_rows() {
    test_sql(
        |db| db.delete_from("wizard").and_where("first_name", "=", "Peter").compile(),
        expected(r#"delete from "wizard" where "first_name" = $1"#, params!["Peter"]),
        expected(r#"delete from "wizard" where "first_name" = ?"#, params!["Peter"]),
    );
}

#[test]
fn should_return_deleted_rows_when_returning_is_used() {
    test_sql(
        |db| {
            db.delete_from("wizard")
                .and_where("house_id", "=", 2)
                .returning(["first_name", "last_name as last"])
                .compile()
        },
        expected(
            r#"delete from "wizard" where "house_id" = $1 returning "first_name", "last_name" as "last""#,
            params![2],
        ),
        expected(
            r#"delete from "wizard" where "house_id" = ? returning "first_name", "last_name" as "last""#,
            params![2],
        ),
    );
}

// Kysely runs this on Postgres only.
#[test]
fn should_delete_from_t1_returning_all() {
    test_sql_postgres(
        |db| {
            db.delete_from("spell")
                .and_where("spell.kind", "=", "charm")
                .returning_all()
                .compile()
        },
        expected(
            lines(&[r#"delete from "spell""#, r#"where "spell"."kind" = $1"#, "returning *"]),
            params!["charm"],
        ),
    );
}

// Kysely runs this on Postgres only.
#[test]
fn should_delete_from_t1_returning_all_with_a_condition() {
    test_sql_postgres(
        |db| {
            db.delete_from("wizard")
                .and_where("house_id", "=", 2)
                .returning_all()
                .compile()
        },
        expected(
            lines(&[r#"delete from "wizard""#, r#"where "house_id" = $1"#, "returning *"]),
            params![2],
        ),
    );
}
