//! Kysely's `delete.test.ts`, for SQLite and Postgres: `ported 13 / skipped 26 of 39`.
//!
//! `using(['pet', 'toy'])` is one `using` call per table here. Kysely runs the `using` cases on
//! Postgres only, and SQLite has no `using` in a `delete`, so its compiler fails with
//! `Error::UnsupportedClause`; the tests check both. "should delete from t1 using t2, t3 returning
//! *" appears twice in Kysely with different names, and one test covers both.
//!
//! Skipped, with the feature each waits for:
//!
//! - `order_by` and `limit` on a delete with `returning`, which MySQL refuses and Kysely runs on
//!   MariaDB only: "should order and limit the amount of deleted rows and return"
//! - the conditional `$if` helper: "conditional returning statement should add optional fields"
//! - `returning_all` for one table: "should delete from t1 using t2, t3 returning t2.*" (two
//!   cases), "should delete from t1 using t2, t3 returning t1.*, t2.*", "should delete from t1
//!   returning t1.*"
//! - MySQL's `using` with joins and its multi-table delete: "should delete from t1 using t1 inner
//!   join t2", "should delete from t1 using t1 left join t2", "should delete from t1 using t1
//!   inner join t2 left join t3", "should delete from t1 using t1, t2", "should delete from t1
//!   using t1, t2 inner join t3", "should delete from t1 using t1, t2 left join t3", "should
//!   delete from t1, t2 using t1 inner join t2", "should delete from t1, t2 using t1 left join
//!   t2", "should delete from t1, t2 using t1 inner join t2 inner join t3", "should delete from
//!   t1, t2 using t1 inner join t2 left join t3", "should delete from t1, t2 using t1 left join t2
//!   left join t3", "should delete from t1, t2, t3 using t1 inner join t2 inner join t3", "should
//!   delete from t1, t2, t3 using t1 inner join t2 left join t3", "should delete from t1, t2, t3
//!   using t1 left join t2 left join t3"
//! - `modify_end`: "modifyEnd should add arbitrary SQL to the end of the query"
//! - streaming the deleted rows: "should delete all rows and stream returned results" (the
//!   conformance suite streams writes)
//! - `top`, `output`, which only MSSQL has (no SQLite or Postgres expectation): "should delete
//!   top", "should delete top percent", "should return deleted rows when `output` is used",
//!   "conditional `output` statement should add optional fields"

#[macro_use]
mod common;

use kiseri::{Error, sql};

use common::{
    expected, lines, refused, test_error, test_sql, test_sql_mysql_error, test_sql_mysql_only, test_sql_postgres,
    test_sql_without_mysql,
};
use kiseri::query_compiler::Clause;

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
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("wizard")
            .and_where("house_id", "=", 2)
            .returning(["first_name", "last_name as last"])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"delete from "wizard" where "house_id" = $1 returning "first_name", "last_name" as "last""#,
            params![2],
        ),
        expected(
            r#"delete from "wizard" where "house_id" = ? returning "first_name", "last_name" as "last""#,
            params![2],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::DeleteReturning));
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

/// SQLite has no `using` in a `delete`, so its compiler refuses the query.
fn assert_no_using_on_sqlite(build: impl Fn(&kiseri::Kiseri) -> kiseri::Result<kiseri::CompiledQuery>) {
    let db = kiseri::Kiseri::new(kiseri_sqlite::SqliteDialect::compile_only());
    match build(&db) {
        Err(Error::UnsupportedClause { clause, dialect }) => {
            assert_eq!((clause, dialect), ("`using` in a delete", "SQLite"));
        }
        other => panic!("expected UnsupportedClause, got {other:?}"),
    }
}

#[test]
fn should_delete_from_t1_using_t2() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("wizard")
            .using("spell")
            .and_where_ref("spell.wizard_id", "=", "wizard.id")
            .and_where("spell.name", "=", sql::raw("'Avada Kedavra'"))
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"delete from "wizard" using "spell""#,
                r#"where "spell"."wizard_id" = "wizard"."id" and "spell"."name" = 'Avada Kedavra'"#,
            ]),
            params![],
        ),
    );
    assert_no_using_on_sqlite(build);
}

#[test]
fn should_delete_from_t1_using_t2_t3() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("artifact")
            .using("spell")
            .using("wizard")
            .and_where_ref("artifact.spell_id", "=", "spell.id")
            .and_where_ref("spell.wizard_id", "=", "wizard.id")
            .and_where("artifact.weight", "=", 0)
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"delete from "artifact" using "spell", "wizard""#,
                r#"where "artifact"."spell_id" = "spell"."id" and "spell"."wizard_id" = "wizard"."id""#,
                r#"and "artifact"."weight" = $1"#,
            ]),
            params![0],
        ),
    );
    assert_no_using_on_sqlite(build);
}

#[test]
fn should_delete_from_t1_using_t2_t3_returning_a_column_and_returning_all() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("artifact")
            .using("spell")
            .using("wizard")
            .and_where_ref("artifact.spell_id", "=", "spell.id")
            .and_where_ref("spell.wizard_id", "=", "wizard.id")
            .and_where("wizard.first_name", "=", "Hermione")
            .returning("spell.name")
            .compile()
    };
    let lines_for = |returning: &str| {
        lines(&[
            r#"delete from "artifact" using "spell", "wizard""#,
            r#"where "artifact"."spell_id" = "spell"."id" and "spell"."wizard_id" = "wizard"."id""#,
            r#"and "wizard"."first_name" = $1"#,
            returning,
        ])
    };
    test_sql_postgres(build, expected(lines_for(r#"returning "spell"."name""#), params!["Hermione"]));
    assert_no_using_on_sqlite(build);

    test_sql_postgres(
        |db| {
            db.delete_from("artifact")
                .using("spell")
                .using("wizard")
                .and_where_ref("artifact.spell_id", "=", "spell.id")
                .and_where_ref("spell.wizard_id", "=", "wizard.id")
                .and_where("wizard.first_name", "=", "Hermione")
                .returning_all()
                .compile()
        },
        expected(lines_for("returning *"), params!["Hermione"]),
    );
}

#[test]
fn should_delete_using_a_table_and_join_more_tables() {
    let build = |db: &kiseri::Kiseri| {
        db.delete_from("artifact")
            .using("spell")
            .inner_join("wizard", "wizard.id", "spell.wizard_id")
            .left_join_on("house", |join| {
                join.on_ref("house.id", "=", "wizard.house_id")
                    .on("house.name", "=", "Slytherin")
            })
            .and_where_ref("artifact.spell_id", "=", "spell.id")
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            lines(&[
                r#"delete from "artifact" using "spell""#,
                r#"inner join "wizard" on "wizard"."id" = "spell"."wizard_id""#,
                r#"left join "house" on "house"."id" = "wizard"."house_id" and "house"."name" = $1"#,
                r#"where "artifact"."spell_id" = "spell"."id""#,
            ]),
            params!["Slytherin"],
        ),
    );
    assert_no_using_on_sqlite(build);
}

#[test]
fn should_throw_when_joins_are_used_without_using() {
    test_error(
        |db| {
            db.delete_from("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .and_where("spell.name", "=", "Lumos")
                .compile()
        },
        |error| matches!(error, Error::InvalidJoin { message } if message.contains("`using`")),
    );
}

#[test]
fn should_order_and_limit_the_deleted_rows() {
    test_sql_mysql_only(
        |db| db.delete_from("wizard").order_by("first_name").limit(2).compile(),
        Clause::DeleteOrderByLimit,
        expected("delete from `wizard` order by `first_name` limit ?", params![2]),
    );
}

#[test]
fn a_delete_takes_a_condition_and_orders_in_both_directions() {
    test_sql_mysql_only(
        |db| {
            db.delete_from("wizard")
                .and_where("house_id", "=", 4)
                .order_by("year")
                .order_by(("id", "desc"))
                .limit(5)
                .compile()
        },
        Clause::DeleteOrderByLimit,
        expected(
            "delete from `wizard` where `house_id` = ? order by `year`, `id` desc limit ?",
            params![4, 5],
        ),
    );
}
