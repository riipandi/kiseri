//! Kysely's `insert.test.ts`, for SQLite, Postgres, and MySQL: `ported 16 / skipped 7 of 23`.
//!
//! A TypeScript `undefined` value has no Rust form: the key is left out of the row, which is the
//! same insert. A row that leaves out a column another row names writes `default` on Postgres
//! and `null` on SQLite, as Kysely does.
//!
//! Skipped, with the feature each waits for:
//!
//! - expressions as values (subqueries, raw SQL): "should insert one row with complex values",
//!   "should insert one row with expressions"
//! - `values` tables: "should insert the result of a values expression"
//! - `undefined` values, which a Rust row cannot hold: "undefined values should be ignored" (the
//!   same call as "should insert one row")
//! - `modify_end`: "modifyEnd should add arbitrary SQL to the end of the query"
//! - `top`, which only MSSQL has (no SQLite or Postgres expectation): "should insert top",
//!   "should insert top percent"

#[macro_use]
mod common;

use common::{
    expected, refused, test_error, test_sql, test_sql_mysql, test_sql_mysql_error, test_sql_mysql_only,
    test_sql_postgres, test_sql_sqlite, test_sql_sqlite_error, test_sql_without_mysql,
};
use kiseri::Error;
use kiseri::query_compiler::Clause;

#[test]
fn should_insert_one_row() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values([
                    ("first_name", "Neville".into()),
                    ("last_name", "Longbottom".into()),
                    ("house_id", 3.into()),
                ])
                .compile()
        },
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values ($1, $2, $3)"#,
            params!["Neville", "Longbottom", 3],
        ),
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values (?, ?, ?)"#,
            params!["Neville", "Longbottom", 3],
        ),
    );
}

#[test]
fn should_insert_one_row_with_default_values() {
    let build = |db: &kiseri::Kiseri| db.insert_into("wizard").default_values().compile();
    test_sql_without_mysql(
        build,
        expected(r#"insert into "wizard" default values"#, params![]),
        expected(r#"insert into "wizard" default values"#, params![]),
    );
    test_sql_mysql(build, expected("insert into `wizard` () values ()", params![]));
}

#[test]
fn should_insert_multiple_rows() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .values([
                    [
                        ("first_name", "Neville".into()),
                        ("last_name", "Longbottom".into()),
                        ("house_id", 3.into()),
                    ],
                    [
                        ("first_name", "Luna".into()),
                        ("last_name", "Lovegood".into()),
                        ("house_id", 3.into()),
                    ],
                ])
                .compile()
        },
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values ($1, $2, $3), ($4, $5, $6)"#,
            params!["Neville", "Longbottom", 3, "Luna", "Lovegood", 3],
        ),
        expected(
            r#"insert into "wizard" ("first_name", "last_name", "house_id") values (?, ?, ?), (?, ?, ?)"#,
            params!["Neville", "Longbottom", 3, "Luna", "Lovegood", 3],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_missing_columns() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("wizard")
            .values(vec![
                vec![("first_name", "Neville".into()), ("house_id", 3.into())],
                vec![
                    ("first_name", "Luna".into()),
                    ("last_name", "Lovegood".into()),
                    ("middle_name", "Pandora".into()),
                    ("house_id", 3.into()),
                ],
            ])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "house_id", "last_name", "middle_name") "#,
                r#"values ($1, $2, default, default), ($3, $4, $5, $6)"#,
            ),
            params!["Neville", 3, "Luna", 3, "Lovegood", "Pandora"],
        ),
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "house_id", "last_name", "middle_name") "#,
                r#"values (?, ?, null, null), (?, ?, ?, ?)"#,
            ),
            params!["Neville", 3, "Luna", 3, "Lovegood", "Pandora"],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            "insert into `wizard` (`first_name`, `house_id`, `last_name`, `middle_name`) values (?, ?, default, default), (?, ?, ?, ?)",
            params!["Neville", 3, "Luna", 3, "Lovegood", "Pandora"],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_undefined_columns() {
    // Kysely's second row sets `last_name` and `middle_name` to `undefined`; here the keys are absent.
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("wizard")
            .values(vec![
                vec![
                    ("first_name", "Luna".into()),
                    ("last_name", "Lovegood".into()),
                    ("middle_name", "Pandora".into()),
                    ("house_id", 3.into()),
                ],
                vec![("first_name", "Neville".into()), ("house_id", 3.into())],
            ])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "last_name", "middle_name", "house_id") "#,
                r#"values ($1, $2, $3, $4), ($5, default, default, $6)"#,
            ),
            params!["Luna", "Lovegood", "Pandora", 3, "Neville", 3],
        ),
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "last_name", "middle_name", "house_id") "#,
                r#"values (?, ?, ?, ?), (?, null, null, ?)"#,
            ),
            params!["Luna", "Lovegood", "Pandora", 3, "Neville", 3],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            "insert into `wizard` (`first_name`, `last_name`, `middle_name`, `house_id`) values (?, ?, ?, ?), (?, default, default, ?)",
            params!["Luna", "Lovegood", "Pandora", 3, "Neville", 3],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_different_shapes_edge_case() {
    // Kysely's rows also carry a `children: undefined` key; here it is absent.
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("wizard")
            .values(vec![
                vec![("house_id", 1.into()), ("patronus", "stag".into())],
                vec![("house_id", 1.into())],
            ])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"insert into "wizard" ("house_id", "patronus") values ($1, $2), ($3, default)"#,
            params![1, "stag", 1],
        ),
        expected(
            r#"insert into "wizard" ("house_id", "patronus") values (?, ?), (?, null)"#,
            params![1, "stag", 1],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            "insert into `wizard` (`house_id`, `patronus`) values (?, ?), (?, default)",
            params![1, "stag", 1],
        ),
    );
}

#[test]
fn should_insert_multiple_rows_while_falling_back_to_default_values_in_partial_rows_undefined_missing_columns() {
    // Kysely's second row sets `middle_name` to `undefined`; here the key is absent.
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("wizard")
            .values(vec![
                vec![
                    ("first_name", "Neville".into()),
                    ("middle_name", "Pandora".into()),
                    ("house_id", 3.into()),
                ],
                vec![
                    ("first_name", "Luna".into()),
                    ("last_name", "Lovegood".into()),
                    ("house_id", 3.into()),
                ],
            ])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "middle_name", "house_id", "last_name") "#,
                r#"values ($1, $2, $3, default), ($4, default, $5, $6)"#,
            ),
            params!["Neville", "Pandora", 3, "Luna", 3, "Lovegood"],
        ),
        expected(
            concat!(
                r#"insert into "wizard" ("first_name", "middle_name", "house_id", "last_name") "#,
                r#"values (?, ?, ?, null), (?, null, ?, ?)"#,
            ),
            params!["Neville", "Pandora", 3, "Luna", 3, "Lovegood"],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            "insert into `wizard` (`first_name`, `middle_name`, `house_id`, `last_name`) values (?, ?, ?, default), (?, default, ?, ?)",
            params!["Neville", "Pandora", 3, "Luna", 3, "Lovegood"],
        ),
    );
}

#[test]
fn should_insert_the_result_of_a_select_query() {
    test_sql(
        |db| {
            db.insert_into("alumnus")
                .columns(["first_name", "status"])
                .expression(
                    db.select_from("wizard")
                        .select("first_name")
                        .select_expr(|eb| [eb.val("graduated").as_("status")]),
                )
                .compile()
        },
        expected(
            r#"insert into "alumnus" ("first_name", "status") select "first_name", $1 as "status" from "wizard""#,
            params!["graduated"],
        ),
        expected(
            r#"insert into "alumnus" ("first_name", "status") select "first_name", ? as "status" from "wizard""#,
            params!["graduated"],
        ),
    );
}

#[test]
fn expression_and_values_replace_each_other() {
    test_sql(
        |db| {
            db.insert_into("alumnus")
                .columns("first_name")
                .values([("first_name", "Cedric".into())])
                .expression(db.select_from("wizard").select("first_name"))
                .compile()
        },
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard""#,
            params![],
        ),
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard""#,
            params![],
        ),
    );
    test_sql(
        |db| {
            db.insert_into("alumnus")
                .expression(db.select_from("wizard").select("first_name"))
                .values([("first_name", "Cedric".into())])
                .compile()
        },
        expected(r#"insert into "alumnus" ("first_name") values ($1)"#, params!["Cedric"]),
        expected(r#"insert into "alumnus" ("first_name") values (?)"#, params!["Cedric"]),
    );
}

#[test]
fn an_insert_from_a_select_returns_rows_and_binds_in_order() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("alumnus")
            .columns("first_name")
            .expression(
                db.select_from("wizard")
                    .select("first_name")
                    .and_where("house_id", "=", 1),
            )
            .returning("id")
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard" where "house_id" = $1 returning "id""#,
            params![1],
        ),
        expected(
            r#"insert into "alumnus" ("first_name") select "first_name" from "wizard" where "house_id" = ? returning "id""#,
            params![1],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::InsertReturning));
}

fn unsupported(dialect: &'static str) -> impl Fn(&Error) -> bool {
    move |error| matches!(error, Error::UnsupportedClause { dialect: d, .. } if *d == dialect)
}

#[test]
fn should_insert_or_an_action() {
    type Action = fn(kiseri::query_builder::InsertQueryBuilder) -> kiseri::query_builder::InsertQueryBuilder;
    let actions: [(&str, Action); 5] = [
        ("abort", |q| q.or_abort()),
        ("fail", |q| q.or_fail()),
        ("ignore", |q| q.or_ignore()),
        ("replace", |q| q.or_replace()),
        ("rollback", |q| q.or_rollback()),
    ];
    for (action, apply) in actions {
        let build = |db: &kiseri::Kiseri| {
            apply(db.insert_into("wizard"))
                .values([("first_name", "Neville".into()), ("house_id", 3.into())])
                .compile()
        };
        test_sql_sqlite(
            build,
            expected(
                format!(r#"insert or {action} into "wizard" ("first_name", "house_id") values (?, ?)"#),
                params!["Neville", 3],
            ),
        );
        common::test_sql_postgres_error(build, unsupported("Postgres"));
    }
}

#[test]
fn replace_into_is_sqlite_only() {
    let build = |db: &kiseri::Kiseri| {
        db.replace_into("house")
            .values([("name", "Ravenclaw".into())])
            .compile()
    };
    test_sql_sqlite(
        build,
        expected(r#"replace into "house" ("name") values (?)"#, params!["Ravenclaw"]),
    );
    common::test_sql_postgres_error(build, unsupported("Postgres"));
}

#[test]
fn should_insert_one_row_and_ignore_conflicts_using_on_conflict_do_nothing() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("house")
            .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
            .on_conflict(|oc| oc.column("name").do_nothing())
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"insert into "house" ("name", "founder") values ($1, $2) on conflict ("name") do nothing"#,
            params!["Gryffindor", "Godric Gryffindor"],
        ),
        expected(
            r#"insert into "house" ("name", "founder") values (?, ?) on conflict ("name") do nothing"#,
            params!["Gryffindor", "Godric Gryffindor"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::OnConflict));
}

#[test]
fn should_insert_one_row_and_ignore_conflicts_using_on_conflict_on_constraint_do_nothing() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .on_conflict(|oc| oc.constraint("house_name_key").do_nothing())
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            r#"insert into "house" ("name") values ($1) on conflict on constraint "house_name_key" do nothing"#,
            params!["Gryffindor"],
        ),
    );
    test_sql_sqlite_error(build, unsupported("SQLite"));
}

#[test]
fn should_update_instead_of_insert_on_conflict_when_using_on_conflict_do_update() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("house")
            .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
            .on_conflict(|oc| oc.columns(["name"]).do_update_set().set("founder", "Godric"))
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"insert into "house" ("name", "founder") values ($1, $2) on conflict ("name") do update set "founder" = $3"#,
            params!["Gryffindor", "Godric Gryffindor", "Godric"],
        ),
        expected(
            r#"insert into "house" ("name", "founder") values (?, ?) on conflict ("name") do update set "founder" = ?"#,
            params!["Gryffindor", "Godric Gryffindor", "Godric"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::OnConflict));
}

#[test]
fn should_update_instead_of_insert_on_conflict_when_using_on_conflict_on_constraint_do_update() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .on_conflict(|oc| oc.constraint("house_name_key").set("founder", "Godric"))
            .returning_all()
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            r#"insert into "house" ("name") values ($1) on conflict on constraint "house_name_key" do update set "founder" = $2 returning *"#,
            params!["Gryffindor", "Godric"],
        ),
    );
    test_sql_sqlite_error(build, unsupported("SQLite"));
}

#[test]
fn should_update_instead_of_insert_on_conflict_when_using_on_conflict_do_update_where() {
    // Kysely runs this on Postgres only; SQLite reads both `where` clauses too.
    let (postgres, sqlite) = common::dialects(&common::lines(&[
        r#"insert into "house" ("name", "founder") values (@1, @2) on conflict ("name") where "name" = @3"#,
        r#"do update set "founder" = @4, "name" = "excluded"."name" where "excluded"."name" != @5 returning *"#,
    ]));
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("house")
            .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
            .on_conflict(|oc| {
                oc.column("name")
                    .and_where("name", "=", "Gryffindor")
                    .do_update_set()
                    .set("founder", "Godric")
                    .set_expr("name", |eb| eb.ref_("excluded.name"))
                    .and_where("excluded.name", "!=", "Slytherin")
            })
            .returning_all()
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            postgres,
            params!["Gryffindor", "Godric Gryffindor", "Gryffindor", "Godric", "Slytherin"],
        ),
        expected(
            sqlite,
            params!["Gryffindor", "Godric Gryffindor", "Gryffindor", "Godric", "Slytherin"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::OnConflict));
}

#[test]
fn an_on_conflict_takes_an_index_expression_and_conditions_in_any_form() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .on_conflict(|oc| {
                oc.expression(kiseri::sql::raw("lower(name)"))
                    .and_where_ref("name", "!=", "founder")
                    .and_where_expr(|eb| eb.cmp("name", "is not", None::<String>))
                    .do_nothing()
            })
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"insert into "house" ("name") values ($1) on conflict (lower(name)) where "name" != "founder" and "name" is not null do nothing"#,
            params!["Gryffindor"],
        ),
        expected(
            r#"insert into "house" ("name") values (?) on conflict (lower(name)) where "name" != "founder" and "name" is not null do nothing"#,
            params!["Gryffindor"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::OnConflict));
}

#[test]
fn an_incomplete_or_ambiguous_on_conflict_fails_compile() {
    let invalid = |error: &Error| matches!(error, Error::InvalidOnConflict { .. });
    test_error(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.column("name"))
                .compile()
        },
        invalid,
    );
    test_error(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.column("name").do_nothing().set("founder", "Godric"))
                .compile()
        },
        invalid,
    );
    test_error(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.column("name").do_update_set())
                .compile()
        },
        invalid,
    );
    test_error(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.column("name").constraint("house_name_key").do_nothing())
                .compile()
        },
        invalid,
    );
    // No target is fine: `on conflict do nothing` takes any conflict. MySQL refuses the clause, and
    // `mysql_compiler.rs` checks the refusal.
    test_sql_without_mysql(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.do_nothing())
                .compile()
        },
        expected(
            r#"insert into "house" ("name") values ($1) on conflict do nothing"#,
            params!["Gryffindor"],
        ),
        expected(
            r#"insert into "house" ("name") values (?) on conflict do nothing"#,
            params!["Gryffindor"],
        ),
    );
}

#[test]
fn an_on_conflict_input_error_is_returned_first() {
    test_error(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.column("name").and_where("a.b.c.d", "=", 1).do_nothing())
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { reference } if reference == "a.b.c.d"),
    );
}

#[test]
fn should_insert_one_row_and_ignore_conflicts_using_insert_ignore() {
    test_sql_mysql_only(
        |db| {
            db.insert_into("wizard")
                .ignore()
                .values([
                    ("first_name", "Neville".into()),
                    ("last_name", "Longbottom".into()),
                    ("house_id", 3.into()),
                ])
                .compile()
        },
        Clause::InsertIgnore,
        expected(
            "insert ignore into `wizard` (`first_name`, `last_name`, `house_id`) values (?, ?, ?)",
            params!["Neville", "Longbottom", 3],
        ),
    );
}

#[test]
fn should_update_instead_of_insert_on_conflict_when_using_on_duplicate_key_update() {
    test_sql_mysql_only(
        |db| {
            db.insert_into("wizard")
                .values([
                    ("first_name", "Neville".into()),
                    ("last_name", "Longbottom".into()),
                    ("house_id", 3.into()),
                ])
                .on_duplicate_key_update("house_id", 4)
                .compile()
        },
        Clause::OnDuplicateKeyUpdate,
        expected(
            concat!(
                "insert into `wizard` (`first_name`, `last_name`, `house_id`) values (?, ?, ?) ",
                "on duplicate key update `house_id` = ?",
            ),
            params!["Neville", "Longbottom", 3, 4],
        ),
    );
}

#[test]
fn on_duplicate_key_update_takes_several_assignments_and_an_expression() {
    test_sql_mysql_only(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
                .on_duplicate_key_update("founder", "Godric")
                .on_duplicate_key_update_expr("name", |eb| eb.ref_("founder"))
                .compile()
        },
        Clause::OnDuplicateKeyUpdate,
        expected(
            concat!(
                "insert into `house` (`name`, `founder`) values (?, ?) ",
                "on duplicate key update `founder` = ?, `name` = `founder`",
            ),
            params!["Gryffindor", "Godric Gryffindor", "Godric"],
        ),
    );
}
