//! Kysely's `where.test.ts`, for SQLite and Postgres: `ported 17 / skipped 10 of 27`.
//!
//! Skipped, with the feature each waits for:
//!
//! - dynamic modules: "a dynamic column name and a primitive value"
//! - a subquery that is the whole condition (a builder is not an `Expression`): "a boolean
//!   subquery"
//! - tuples (`ref_tuple`, `tuple`, `$asTuple`): "a `where in` query with tuples", "a `where in`
//!   query with tuples and a subquery"
//! - `fn.any`, which the function module does not have: "subquery inside `any` operator"
//! - chaining `and` and `or` on an expression, and filter objects: "`and where` using the
//!   expression builder and chaining", "`and where` using the expression builder and a filter
//!   object", "`or where` using the expression builder and chaining"
//! - the `sql` template with bound substitutions: "single raw instance"
//! - a `from` list of tables: "should compare two columns"

#[macro_use]
mod common;

use kiseri::operation_node::Op;
use kiseri::sql;

use common::{expected, test_sql};

#[test]
fn a_column_name_and_a_primitive_value() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("first_name", "=", "Harry")
                .compile()
        },
        expected(r#"select * from "wizard" where "first_name" = $1"#, params!["Harry"]),
        expected(r#"select * from "wizard" where "first_name" = ?"#, params!["Harry"]),
    );
}

#[test]
fn a_column_name_and_a_null_value_with_is_not_operator() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("last_name", "is not", None::<&str>)
                .compile()
        },
        expected(r#"select * from "wizard" where "last_name" is not null"#, params![]),
        expected(r#"select * from "wizard" where "last_name" is not null"#, params![]),
    );
}

#[test]
fn a_column_name_and_a_null_value_with_is_operator() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("last_name", "is", None::<&str>)
                .compile()
        },
        expected(r#"select * from "wizard" where "last_name" is null"#, params![]),
        expected(r#"select * from "wizard" where "last_name" is null"#, params![]),
    );
}

#[test]
fn table_column_and_a_primitive_value() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("wizard.first_name", "=", "Harry")
                .compile()
        },
        expected(r#"select * from "wizard" where "wizard"."first_name" = $1"#, params!["Harry"]),
        expected(r#"select * from "wizard" where "wizard"."first_name" = ?"#, params!["Harry"]),
    );
}

#[test]
fn a_raw_instance_and_a_primitive_value() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where(sql::raw("wizard.first_name"), "=", "Harry")
                .compile()
        },
        expected(r#"select * from "wizard" where wizard.first_name = $1"#, params!["Harry"]),
        expected(r#"select * from "wizard" where wizard.first_name = ?"#, params!["Harry"]),
    );
}

#[test]
fn a_raw_instance_with_bindings_and_a_primitive_value() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where(sql::ref_("wizard.first_name"), "=", "Harry")
                .compile()
        },
        expected(r#"select * from "wizard" where "wizard"."first_name" = $1"#, params!["Harry"]),
        expected(r#"select * from "wizard" where "wizard"."first_name" = ?"#, params!["Harry"]),
    );
}

#[test]
fn a_raw_instance_and_a_boolean_value() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where(sql::raw("(first_name is null)"), "is", false)
                .compile()
        },
        expected(r#"select * from "wizard" where (first_name is null) is false"#, params![]),
        expected(r#"select * from "wizard" where (first_name is null) is false"#, params![]),
    );
}

#[test]
fn a_subquery_and_a_primitive_value() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where(
                    db.select_from("spell")
                        .select("spell.name")
                        .and_where_ref("wizard_id", "=", "wizard.id"),
                    "=",
                    "Lumos",
                )
                .compile()
        },
        expected(
            r#"select * from "wizard" where (select "spell"."name" from "spell" where "wizard_id" = "wizard"."id") = $1"#,
            params!["Lumos"],
        ),
        expected(
            r#"select * from "wizard" where (select "spell"."name" from "spell" where "wizard_id" = "wizard"."id") = ?"#,
            params!["Lumos"],
        ),
    );
}

#[test]
fn a_raw_instance_and_a_subquery() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where(
                    sql::val("Lumos"),
                    "=",
                    db.select_from("spell")
                        .select("spell.name")
                        .and_where_ref("wizard_id", "=", "wizard.id"),
                )
                .compile()
        },
        expected(
            r#"select * from "wizard" where $1 = (select "spell"."name" from "spell" where "wizard_id" = "wizard"."id")"#,
            params!["Lumos"],
        ),
        expected(
            r#"select * from "wizard" where ? = (select "spell"."name" from "spell" where "wizard_id" = "wizard"."id")"#,
            params!["Lumos"],
        ),
    );
}

#[test]
fn a_column_name_and_a_raw_instance_with_a_raw_operator() {
    // The operator is raw SQL in an `Op::Custom`; the value is a bound `sql::val`.
    let equals = || Op::custom("=");
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("first_name", equals(), sql::val("Harry"))
                .compile()
        },
        expected(r#"select * from "wizard" where "first_name" = $1"#, params!["Harry"]),
        expected(r#"select * from "wizard" where "first_name" = ?"#, params!["Harry"]),
    );
}

#[test]
fn a_where_in_query() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("first_name", "in", ["Harry", "Hermione"])
                .order_by(("first_name", "desc"))
                .compile()
        },
        expected(
            r#"select * from "wizard" where "first_name" in ($1, $2) order by "first_name" desc"#,
            params!["Harry", "Hermione"],
        ),
        expected(
            r#"select * from "wizard" where "first_name" in (?, ?) order by "first_name" desc"#,
            params!["Harry", "Hermione"],
        ),
    );
}

#[test]
fn two_where_expressions() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("first_name", "=", "Harry")
                .and_where("wizard.last_name", "=", "Potter")
                .compile()
        },
        expected(
            r#"select * from "wizard" where "first_name" = $1 and "wizard"."last_name" = $2"#,
            params!["Harry", "Potter"],
        ),
        expected(
            r#"select * from "wizard" where "first_name" = ? and "wizard"."last_name" = ?"#,
            params!["Harry", "Potter"],
        ),
    );
}

#[test]
fn subquery_not_exists() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where_expr(|eb| {
                    eb.not(eb.exists(eb.select_from("spell").select("spell.id").and_where_ref(
                        "spell.wizard_id",
                        "=",
                        "wizard.id",
                    )))
                })
                .compile()
        },
        expected(
            concat!(
                r#"select * from "wizard" where not exists "#,
                r#"(select "spell"."id" from "spell" where "spell"."wizard_id" = "wizard"."id")"#,
            ),
            params![],
        ),
        expected(
            concat!(
                r#"select * from "wizard" where not exists "#,
                r#"(select "spell"."id" from "spell" where "spell"."wizard_id" = "wizard"."id")"#,
            ),
            params![],
        ),
    );
}

#[test]
fn subquery_exists() {
    let sql_text = concat!(
        r#"select * from "wizard" where exists "#,
        r#"(select 1 as "exists" from "spell" where "spell"."wizard_id" = "wizard"."id")"#,
    );
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where_expr(|eb| {
                    eb.exists(
                        eb.select_from("spell")
                            .select_expr(|eb| [eb.lit(1).as_("exists")])
                            .and_where_ref("spell.wizard_id", "=", "wizard.id"),
                    )
                })
                .compile()
        },
        expected(sql_text, params![]),
        expected(sql_text, params![]),
    );
}

#[test]
fn and_where_using_the_expression_builder_and_a_function() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where_expr(|eb| {
                    eb.and([
                        eb.cmp("first_name", "=", "Hermione"),
                        eb.cmp(eb.fn_().call("upper", ["last_name"]), "=", "GRANGER"),
                    ])
                })
                .compile()
        },
        expected(
            r#"select * from "wizard" where ("first_name" = $1 and upper("last_name") = $2)"#,
            params!["Hermione", "GRANGER"],
        ),
        expected(
            r#"select * from "wizard" where ("first_name" = ? and upper("last_name") = ?)"#,
            params!["Hermione", "GRANGER"],
        ),
    );
}

#[test]
fn or_where_using_the_expression_builder_and_a_function() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where_expr(|eb| {
                    eb.or([
                        eb.cmp("first_name", "=", "Hermione"),
                        eb.cmp(eb.fn_().call("upper", ["last_name"]), "=", "GRANGER"),
                    ])
                })
                .compile()
        },
        expected(
            r#"select * from "wizard" where ("first_name" = $1 or upper("last_name") = $2)"#,
            params!["Hermione", "GRANGER"],
        ),
        expected(
            r#"select * from "wizard" where ("first_name" = ? or upper("last_name") = ?)"#,
            params!["Hermione", "GRANGER"],
        ),
    );
}

#[test]
fn case_expression() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where_expr(|eb| {
                    eb.case()
                        .when("first_name", "=", "Hermione")
                        .then(true)
                        .else_(false)
                        .end()
                })
                .compile()
        },
        expected(
            r#"select * from "wizard" where case when "first_name" = $1 then true else false end"#,
            params!["Hermione"],
        ),
        expected(
            r#"select * from "wizard" where case when "first_name" = ? then true else false end"#,
            params!["Hermione"],
        ),
    );
}
