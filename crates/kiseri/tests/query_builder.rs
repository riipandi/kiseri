//! The query builders compiled for both dialects: SQL text and parameters.

use kiseri::{CompiledQuery, Error, Kiseri, Op, OrderByDirection, Result, Value, sql};
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

fn postgres() -> Kiseri {
    Kiseri::new(PostgresDialect::compile_only())
}

fn sqlite() -> Kiseri {
    Kiseri::new(SqliteDialect::compile_only())
}

/// Compiles the builder for both dialects. `template` writes every placeholder as `?`, which
/// SQLite keeps and Postgres numbers from `$1`, and the missing value of an insert row as
/// `@default`, which Postgres writes `default` and SQLite `null`.
fn check(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, template: &str, parameters: Vec<Value>) {
    let mut numbered = String::new();
    let mut count = 0;
    for c in template.chars() {
        if c == '?' {
            count += 1;
            numbered.push_str(&format!("${count}"));
        } else {
            numbered.push(c);
        }
    }
    let pg = build(&postgres()).unwrap_or_else(|e| panic!("postgres: {e}"));
    let lite = build(&sqlite()).unwrap_or_else(|e| panic!("sqlite: {e}"));
    assert_eq!(pg.sql, numbered.replace("@default", "default"));
    assert_eq!(lite.sql, template.replace("@default", "null"));
    assert_eq!(pg.parameters, parameters);
    assert_eq!(lite.parameters, parameters);
}

/// Both dialects return an error that `expected` accepts.
fn check_error(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, expected: impl Fn(&Error) -> bool) {
    for (dialect, db) in [("postgres", postgres()), ("sqlite", sqlite())] {
        let error = build(&db).unwrap_err();
        assert!(expected(&error), "{dialect}: unexpected error {error:?}");
    }
}

fn text(value: &str) -> Value {
    Value::Text(value.into())
}

fn reference_error(bad: &str) -> impl Fn(&Error) -> bool {
    let bad = bad.to_owned();
    move |e| matches!(e, Error::InvalidReference { reference } if *reference == bad)
}

fn operator_error(bad: &str) -> impl Fn(&Error) -> bool {
    let bad = bad.to_owned();
    move |e| matches!(e, Error::InvalidOperator { operator } if *operator == bad)
}

fn table_error(table: &str, build: fn(&Error) -> Option<&str>) -> impl Fn(&Error) -> bool {
    let table = table.to_owned();
    move |e| build(e) == Some(table.as_str())
}

mod select {
    use super::*;

    #[test]
    fn selects_one_name_a_list_or_everything() {
        check(
            |db| db.select_from("wizard").select("first_name").compile(),
            r#"select "first_name" from "wizard""#,
            vec![],
        );
        check(
            |db| db.select_from("wizard").select(["first_name", "last_name"]).compile(),
            r#"select "first_name", "last_name" from "wizard""#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select(vec![String::from("id")])
                    .select("house_id")
                    .compile()
            },
            r#"select "id", "house_id" from "wizard""#,
            vec![],
        );
        check(
            |db| db.select_from("wizard").select_all().compile(),
            r#"select * from "wizard""#,
            vec![],
        );
    }

    #[test]
    fn qualifies_and_aliases() {
        check(
            |db| {
                db.select_from("hogwarts.wizard as w")
                    .select(["w.first_name", "w.last_name as surname"])
                    .compile()
            },
            r#"select "w"."first_name", "w"."last_name" as "surname" from "hogwarts"."wizard" as "w""#,
            vec![],
        );
        check(
            |db| db.select_from("wizard").select_all_from("wizard").compile(),
            r#"select "wizard".* from "wizard""#,
            vec![],
        );
        check(
            |db| db.select_from("wizard").select_all_from("hogwarts.wizard").compile(),
            r#"select "hogwarts"."wizard".* from "wizard""#,
            vec![],
        );
    }

    #[test]
    fn distinct_follows_select() {
        check(
            |db| db.select_from("wizard").distinct().select("house_id").compile(),
            r#"select distinct "house_id" from "wizard""#,
            vec![],
        );
    }

    #[test]
    fn and_where_binds_values_and_chains_with_and() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("first_name", "=", "Hermione")
                    .and_where("house_id", Op::Gt, 1)
                    .and_where("w.deleted", "=", false)
                    .compile()
            },
            r#"select * from "wizard" where "first_name" = ? and "house_id" > ? and "w"."deleted" = ?"#,
            vec![text("Hermione"), Value::I64(1), Value::Bool(false)],
        );
    }

    #[test]
    fn and_where_takes_lists() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("house_id", "in", [1, 2, 3])
                    .compile()
            },
            r#"select * from "wizard" where "house_id" in (?, ?, ?)"#,
            vec![Value::I64(1), Value::I64(2), Value::I64(3)],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("first_name", "not in", vec!["Draco", "Vincent"])
                    .compile()
            },
            r#"select * from "wizard" where "first_name" not in (?, ?)"#,
            vec![text("Draco"), text("Vincent")],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("house_id", "in", &[7_i64][..])
                    .compile()
            },
            r#"select * from "wizard" where "house_id" in (?)"#,
            vec![Value::I64(7)],
        );
    }

    #[test]
    fn an_empty_list_is_always_false_or_true() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("house_id", "in", Vec::<i64>::new())
                    .compile()
            },
            r#"select * from "wizard" where 1 = 0"#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("house_id", "not in", Vec::<i64>::new())
                    .compile()
            },
            r#"select * from "wizard" where 1 = 1"#,
            vec![],
        );
    }

    #[test]
    fn none_compares_with_is_null() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("deleted_at", "=", None::<i64>)
                    .compile()
            },
            r#"select * from "wizard" where "deleted_at" is null"#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("deleted_at", "<>", None::<i64>)
                    .compile()
            },
            r#"select * from "wizard" where "deleted_at" is not null"#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("deleted_at", "is", None::<i64>)
                    .compile()
            },
            r#"select * from "wizard" where "deleted_at" is null"#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("house_id", "=", Some(4))
                    .compile()
            },
            r#"select * from "wizard" where "house_id" = ?"#,
            vec![Value::I64(4)],
        );
    }

    #[test]
    fn and_where_ref_compares_two_columns() {
        check(
            |db| {
                db.select_from("wizard as w")
                    .select_all()
                    .and_where_ref("w.house_id", "=", "w.id")
                    .compile()
            },
            r#"select * from "wizard" as "w" where "w"."house_id" = "w"."id""#,
            vec![],
        );
    }

    #[test]
    fn and_where_expr_nests_conditions() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("house_id", "=", 1)
                    .and_where_expr(|eb| {
                        eb.or([
                            eb.cmp("first_name", "=", "Harry"),
                            eb.and([eb.cmp("last_name", "=", "Granger"), eb.cmp_ref("id", ">", "house_id")]),
                        ])
                    })
                    .compile()
            },
            r#"select * from "wizard" where "house_id" = ? and ("first_name" = ? or ("last_name" = ? and "id" > "house_id"))"#,
            vec![Value::I64(1), text("Harry"), text("Granger")],
        );
    }

    #[test]
    fn a_single_condition_has_no_parentheses_and_an_empty_list_has_a_constant() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.and([eb.cmp("id", "=", 1)]))
                    .compile()
            },
            r#"select * from "wizard" where "id" = ?"#,
            vec![Value::I64(1)],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.and([]))
                    .compile()
            },
            r#"select * from "wizard" where 1 = 1"#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.or([]))
                    .compile()
            },
            r#"select * from "wizard" where 1 = 0"#,
            vec![],
        );
    }

    #[test]
    fn not_exists_and_subqueries() {
        check(
            |db| {
                db.select_from("wizard as w")
                    .select_all()
                    .and_where_expr(|eb| {
                        eb.not(eb.exists(eb.select_from("spell").select("id").and_where_ref(
                            "spell.wizard_id",
                            "=",
                            "w.id",
                        )))
                    })
                    .compile()
            },
            r#"select * from "wizard" as "w" where not exists (select "id" from "spell" where "spell"."wizard_id" = "w"."id")"#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where(
                        "id",
                        "in",
                        db.select_from("spell")
                            .select("wizard_id")
                            .and_where("name", "=", "Lumos"),
                    )
                    .compile()
            },
            r#"select * from "wizard" where "id" in (select "wizard_id" from "spell" where "name" = ?)"#,
            vec![text("Lumos")],
        );
    }

    #[test]
    fn expression_helpers() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.cmp(eb.ref_("house_id"), "=", eb.val(2)))
                    .and_where_expr(|eb| eb.cmp("active", "=", eb.lit(true)))
                    .and_where_expr(|eb| eb.cmp("score", ">", eb.lit(1.5)))
                    .compile()
            },
            r#"select * from "wizard" where "house_id" = ? and "active" = true and "score" > 1.5"#,
            vec![Value::I64(2)],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.cmp("id", "in", vec![eb.val(1), eb.ref_("house_id")]))
                    .compile()
            },
            r#"select * from "wizard" where "id" in (?, "house_id")"#,
            vec![Value::I64(1)],
        );
    }

    #[test]
    fn literals_reject_text_and_bytes() {
        let invalid = |expected: &str| {
            let expected = expected.to_owned();
            move |e: &Error| matches!(e, Error::InvalidImmediateValue { value } if *value == expected)
        };
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.cmp("name", "=", eb.lit("Lumos")))
                    .compile()
            },
            invalid(r#"Text("Lumos")"#),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("name", "=", sql::lit(vec![1_u8]))
                    .compile()
            },
            invalid("Bytes([1])"),
        );
    }

    #[test]
    fn joins() {
        check(
            |db| {
                db.select_from("wizard as w")
                    .inner_join("house as h", "h.id", "w.house_id")
                    .select(["w.first_name", "h.name as house"])
                    .compile()
            },
            r#"select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id""#,
            vec![],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .left_join("house", "house.id", "wizard.house_id")
                    .right_join("spell", "spell.wizard_id", "wizard.id")
                    .full_join("hogwarts.owl as o", "o.wizard_id", "wizard.id")
                    .cross_join("artifact")
                    .compile()
            },
            r#"select * from "wizard" left join "house" on "house"."id" = "wizard"."house_id" right join "spell" on "spell"."wizard_id" = "wizard"."id" full join "hogwarts"."owl" as "o" on "o"."wizard_id" = "wizard"."id" cross join "artifact""#,
            vec![],
        );
    }

    #[test]
    fn group_by_having_order_by_limit_offset() {
        check(
            |db| {
                db.select_from("wizard")
                    .select("house_id")
                    .group_by("house_id")
                    .group_by(["last_name", "w.first_name"])
                    .having("house_id", ">", 1)
                    .having_ref("house_id", "<", "max_house")
                    .having_expr(|eb| eb.cmp("house_id", "<>", 9))
                    .order_by("house_id")
                    .order_by("w.last_name")
                    .limit(10)
                    .offset(20)
                    .compile()
            },
            r#"select "house_id" from "wizard" group by "house_id", "last_name", "w"."first_name" having "house_id" > ? and "house_id" < "max_house" and "house_id" <> ? order by "house_id", "w"."last_name" limit ? offset ?"#,
            vec![Value::I64(1), Value::I64(9), Value::I64(10), Value::I64(20)],
        );
    }

    #[test]
    fn order_by_takes_a_direction() {
        check(
            |db| {
                db.select_from("wizard")
                    .select("id")
                    .order_by(("last_name", "asc"))
                    .order_by(("w.first_name", "desc"))
                    .order_by(("id", OrderByDirection::Desc))
                    .order_by(("house_id", OrderByDirection::Asc))
                    .order_by(sql::raw("lower(nickname)"))
                    .order_by((sql::raw("lower(nickname)"), "desc"))
                    .compile()
            },
            r#"select "id" from "wizard" order by "last_name" asc, "w"."first_name" desc, "id" desc, "house_id" asc, lower(nickname), lower(nickname) desc"#,
            vec![],
        );
        for direction in ["DESC", "descending", ""] {
            check_error(
                |db| {
                    db.select_from("wizard")
                        .select("id")
                        .order_by(("id", direction))
                        .compile()
                },
                |e| matches!(e, Error::InvalidOrderDirection { direction: d } if d == direction),
            );
        }
        check_error(
            |db| {
                db.select_from("wizard")
                    .select("id")
                    .order_by(("a.b.c.d", "asc"))
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select("id")
                    .order_by(("a.b.c.d", "up"))
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
    }

    #[test]
    fn order_by_takes_an_expression() {
        check(
            |db| {
                db.select_from("wizard")
                    .select("id")
                    .order_by(sql::raw("lower(last_name)"))
                    .compile()
            },
            r#"select "id" from "wizard" order by lower(last_name)"#,
            vec![],
        );
    }

    #[test]
    fn postgres_numbers_parameters_in_text_order() {
        let query = postgres()
            .select_from("wizard as w")
            .inner_join("house as h", "h.id", "w.house_id")
            .select(["w.first_name"])
            .and_where("h.name", "=", "Gryffindor")
            .and_where("w.id", "in", [1, 2])
            .group_by("w.first_name")
            .having("w.first_name", "<>", "Peter")
            .limit(5)
            .offset(10)
            .compile()
            .unwrap();
        assert_eq!(
            query.sql,
            r#"select "w"."first_name" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" where "h"."name" = $1 and "w"."id" in ($2, $3) group by "w"."first_name" having "w"."first_name" <> $4 limit $5 offset $6"#
        );
        assert_eq!(
            query.parameters,
            [
                text("Gryffindor"),
                Value::I64(1),
                Value::I64(2),
                text("Peter"),
                Value::I64(5),
                Value::I64(10)
            ]
        );
    }

    #[test]
    fn hostile_names_stay_inside_their_quotes() {
        let column = r#"wizard"; drop table house; --"#;
        check(
            |db| {
                db.select_from(format!("{column} as w"))
                    .select(column)
                    .and_where(column, "=", column)
                    .order_by(column)
                    .compile()
            },
            r#"select "wizard""; drop table house; --" from "wizard""; drop table house; --" as "w" where "wizard""; drop table house; --" = ? order by "wizard""; drop table house; --""#,
            vec![text(column)],
        );
        check(
            |db| db.select_from("wizard").select(r#"a" as "b"#).compile(),
            r#"select "a""" as """b" from "wizard""#,
            vec![],
        );
    }

    #[test]
    fn the_first_input_error_is_returned() {
        check_error(
            |db| {
                db.select_from("wizard")
                    .select("a.b.c.d")
                    .select("x as y as z")
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("id", "lke", 1)
                    .and_where("a.b.c.d", "=", 1)
                    .compile()
            },
            operator_error("lke"),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("a..b", "=", 1)
                    .compile()
            },
            reference_error("a..b"),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .inner_join("a.b.c", "x", "y")
                    .select_all()
                    .compile()
            },
            reference_error("a.b.c"),
        );
        check_error(
            |db| db.select_from("wizard").select_all().group_by("").compile(),
            reference_error(""),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.cmp("a", "~~", 1))
                    .compile()
            },
            operator_error("~~"),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("id", "in", db.select_from("a.b.c").select_all())
                    .compile()
            },
            reference_error("a.b.c"),
        );
    }

    #[test]
    fn a_selection_is_required() {
        check_error(
            |db| db.select_from("wizard").compile(),
            table_error("wizard", |e| match e {
                Error::EmptySelection { table } => Some(table),
                _ => None,
            }),
        );
    }
}

mod aliases_and_expressions {
    use super::*;

    #[test]
    fn an_alias_is_quoted_as_an_identifier() {
        let alias = r#"x"; drop table house; --"#;
        check(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| [eb.val(1).as_(alias), sql::raw("1").as_("select")])
                    .compile()
            },
            r#"select ? as "x""; drop table house; --", 1 as "select" from "wizard""#,
            vec![Value::I64(1)],
        );
        check(
            |db| {
                db.select_from(db.select_from("spell").select("name").as_(alias))
                    .select_all()
                    .compile()
            },
            r#"select * from (select "name" from "spell") as "x""; drop table house; --""#,
            vec![],
        );
    }

    #[test]
    fn an_empty_alias_is_an_error() {
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_expr(|_| [sql::raw("1").as_("")])
                    .compile()
            },
            |e| matches!(e, Error::InvalidAlias { alias } if alias.is_empty()),
        );
    }

    #[test]
    fn the_first_error_of_an_aliased_item_is_returned() {
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| [eb.ref_("a.b.c.d").as_("x"), eb.ref_("e.f.g.h").as_("y")])
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
        check_error(
            |db| {
                db.select_from(db.select_from("a.b.c").select_all().as_("s"))
                    .select_all()
                    .compile()
            },
            reference_error("a.b.c"),
        );
    }

    #[test]
    fn a_subquery_is_a_table_in_select_from_and_every_join() {
        check(
            |db| {
                db.select_from(db.select_from("spell").select(["wizard_id", "name"]).as_("s"))
                    .inner_join(db.select_from("house").select_all().as_("h"), "h.id", "s.wizard_id")
                    .left_join(sql::raw("(select 1 as one)").as_("o"), "o.one", "h.id")
                    .right_join(db.select_from("artifact").select_all().as_("a"), "a.id", "h.id")
                    .full_join(db.select_from("wizard").select_all().as_("w"), "w.id", "h.id")
                    .cross_join(db.select_from("spell").select("id").as_("c"))
                    .select_all()
                    .compile()
            },
            concat!(
                r#"select * from (select "wizard_id", "name" from "spell") as "s" "#,
                r#"inner join (select * from "house") as "h" on "h"."id" = "s"."wizard_id" "#,
                r#"left join (select 1 as one) as "o" on "o"."one" = "h"."id" "#,
                r#"right join (select * from "artifact") as "a" on "a"."id" = "h"."id" "#,
                r#"full join (select * from "wizard") as "w" on "w"."id" = "h"."id" "#,
                r#"cross join (select "id" from "spell") as "c""#,
            ),
            vec![],
        );
    }

    #[test]
    fn a_subquery_keeps_its_parameters_in_order() {
        check(
            |db| {
                db.select_from(
                    db.select_from("spell")
                        .select("name")
                        .and_where("name", "like", "Expe%")
                        .as_("s"),
                )
                .select_expr(|eb| {
                    [eb.select_from("house")
                        .select("name")
                        .and_where("id", "=", 1)
                        .as_("house_name")]
                })
                .and_where("name", "=", "Expelliarmus")
                .compile()
            },
            r#"select (select "name" from "house" where "id" = ?) as "house_name" from (select "name" from "spell" where "name" like ?) as "s" where "name" = ?"#,
            vec![Value::I64(1), text("Expe%"), text("Expelliarmus")],
        );
    }

    #[test]
    fn a_select_with_no_from_and_no_selection_is_an_error() {
        check_error(
            |db| db.select_no_from(|_| Vec::new()).compile(),
            table_error("", |e| match e {
                Error::EmptySelection { table } => Some(table),
                _ => None,
            }),
        );
    }

    #[test]
    fn select_no_from_takes_raw_sql_and_values() {
        check(
            |db| {
                db.select_no_from(|eb| [sql::raw("1").as_("one"), eb.val("Albus").as_("name")])
                    .compile()
            },
            r#"select 1 as "one", ? as "name""#,
            vec![text("Albus")],
        );
    }

    #[test]
    fn parens_wrap_once() {
        check(
            |db| {
                db.select_from("spell")
                    .select("name")
                    .and_where_expr(|eb| {
                        eb.and([
                            eb.parens(eb.or([eb.cmp("id", "=", 1), eb.cmp("id", "=", 2)])),
                            eb.parens(eb.parens(eb.cmp("name", "=", "Lumos"))),
                            eb.cmp(eb.parens(eb.cmp("power", "+", 1)), ">", 10),
                        ])
                    })
                    .compile()
            },
            r#"select "name" from "spell" where (("id" = ? or "id" = ?) and ("name" = ?) and ("power" + ?) > ?)"#,
            vec![
                Value::I64(1),
                Value::I64(2),
                text("Lumos"),
                Value::I64(1),
                Value::I64(10),
            ],
        );
    }

    #[test]
    fn between_binds_both_bounds() {
        check(
            |db| {
                db.select_from("wizard")
                    .select("first_name")
                    .and_where_expr(|eb| {
                        eb.and([
                            eb.between("birth_year", 1970, 1980),
                            eb.between("wizard.last_name", "A", "M"),
                        ])
                    })
                    .compile()
            },
            r#"select "first_name" from "wizard" where ("birth_year" between ? and ? and "wizard"."last_name" between ? and ?)"#,
            vec![Value::I64(1970), Value::I64(1980), text("A"), text("M")],
        );
    }

    #[test]
    fn between_symmetric_runs_on_postgres_and_is_refused_on_sqlite() {
        let build = |db: &Kiseri| {
            db.select_from("wizard")
                .select("first_name")
                .and_where_expr(|eb| eb.between_symmetric("house_id", 4, 2))
                .compile()
        };
        let query = build(&postgres()).unwrap();
        assert_eq!(
            query.sql,
            r#"select "first_name" from "wizard" where "house_id" between symmetric $1 and $2"#
        );
        assert_eq!(query.parameters, vec![Value::I64(4), Value::I64(2)]);
        assert!(matches!(
            build(&sqlite()),
            Err(Error::UnsupportedClause {
                clause: "`between symmetric`",
                dialect: "SQLite"
            })
        ));
    }

    #[test]
    fn between_reports_the_first_error() {
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| eb.between("a.b.c.d", 1, 2))
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
    }

    #[test]
    fn cast_takes_a_listed_type_or_an_expression() {
        check(
            |db| {
                db.select_from("artifact")
                    .select_expr(|eb| {
                        [
                            eb.cast("price", "integer").as_("a"),
                            eb.cast("artifact.price", "varchar(255)").as_("b"),
                            eb.cast(eb.val("2026-12-15"), "date").as_("c"),
                            eb.cast("period", sql::raw("int4range")).as_("d"),
                        ]
                    })
                    .compile()
            },
            concat!(
                r#"select cast("price" as integer) as "a", cast("artifact"."price" as varchar(255)) as "b", "#,
                r#"cast(? as date) as "c", cast("period" as int4range) as "d" from "artifact""#,
            ),
            vec![text("2026-12-15")],
        );
    }

    #[test]
    fn cast_rejects_a_data_type_outside_the_list() {
        check_error(
            |db| {
                db.select_from("artifact")
                    .select_expr(|eb| [eb.cast("price", "integer); drop table house; --").as_("price")])
                    .compile()
            },
            |e| matches!(e, Error::InvalidDataType { data_type } if data_type == "integer); drop table house; --"),
        );
    }
}

mod insert {
    use super::*;

    #[test]
    fn inserts_one_row() {
        check(
            |db| {
                db.insert_into("wizard")
                    .values([("first_name", "Hermione".into()), ("house_id", 1.into())])
                    .compile()
            },
            r#"insert into "wizard" ("first_name", "house_id") values (?, ?)"#,
            vec![text("Hermione"), Value::I64(1)],
        );
        check(
            |db| {
                db.insert_into("hogwarts.wizard")
                    .values(vec![
                        ("first_name", Value::from("Luna")),
                        ("nickname", Value::from(None::<&str>)),
                    ])
                    .compile()
            },
            r#"insert into "hogwarts"."wizard" ("first_name", "nickname") values (?, ?)"#,
            vec![text("Luna"), Value::Null],
        );
    }

    #[test]
    fn inserts_several_rows_and_defaults_missing_columns() {
        check(
            |db| {
                db.insert_into("wizard")
                    .values([
                        [("first_name", Value::from("Harry")), ("house_id", Value::from(1))],
                        [("first_name", Value::from("Ron")), ("house_id", Value::from(1))],
                    ])
                    .compile()
            },
            r#"insert into "wizard" ("first_name", "house_id") values (?, ?), (?, ?)"#,
            vec![text("Harry"), Value::I64(1), text("Ron"), Value::I64(1)],
        );
        check(
            |db| {
                db.insert_into("wizard")
                    .values(vec![
                        vec![("first_name", Value::from("Harry"))],
                        vec![("house_id", Value::from(3)), ("first_name", Value::from("Draco"))],
                    ])
                    .compile()
            },
            r#"insert into "wizard" ("first_name", "house_id") values (?, @default), (?, ?)"#,
            vec![text("Harry"), text("Draco"), Value::I64(3)],
        );
        check(
            |db| {
                db.insert_into("wizard")
                    .values(vec![[("a", Value::from(1))], [("b", Value::from(2))]])
                    .compile()
            },
            r#"insert into "wizard" ("a", "b") values (?, @default), (@default, ?)"#,
            vec![Value::I64(1), Value::I64(2)],
        );
    }

    #[test]
    fn default_values_returning_and_columns() {
        check(
            |db| db.insert_into("wizard").default_values().returning_all().compile(),
            r#"insert into "wizard" default values returning *"#,
            vec![],
        );
        check(
            |db| {
                db.insert_into("wizard")
                    .values([("first_name", "Neville".into())])
                    .returning(["id", "first_name as name"])
                    .returning("w.house_id")
                    .compile()
            },
            r#"insert into "wizard" ("first_name") values (?) returning "id", "first_name" as "name", "w"."house_id""#,
            vec![text("Neville")],
        );
        check(
            |db| {
                db.insert_into("wizard")
                    .columns(["a", "b"])
                    .columns("first_name")
                    .values([("first_name", "Neville".into())])
                    .compile()
            },
            r#"insert into "wizard" ("first_name") values (?)"#,
            vec![text("Neville")],
        );
    }

    #[test]
    fn hostile_column_names_are_quoted() {
        check(
            |db| {
                db.insert_into("wizard")
                    .values([(r#"x"); drop table house; --"#, "Tom".into())])
                    .compile()
            },
            r#"insert into "wizard" ("x""); drop table house; --") values (?)"#,
            vec![text("Tom")],
        );
    }

    #[test]
    fn an_insert_needs_rows_or_default_values() {
        let empty = || {
            table_error("wizard", |e| match e {
                Error::EmptyInsert { table } => Some(table),
                _ => None,
            })
        };
        check_error(|db| db.insert_into("wizard").compile(), empty());
        check_error(|db| db.insert_into("wizard").columns("id").compile(), empty());
        check_error(
            |db| {
                db.insert_into("wizard")
                    .values(Vec::<Vec<(&str, Value)>>::new())
                    .compile()
            },
            empty(),
        );
        check_error(
            |db| db.insert_into("wizard").values(Vec::<(&str, Value)>::new()).compile(),
            empty(),
        );
        check_error(
            |db| {
                db.insert_into("wizard")
                    .values([("a.b", 1.into())])
                    .returning("a.b.c.d")
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
    }
}

mod update {
    use super::*;

    #[test]
    fn sets_columns_and_filters() {
        check(
            |db| {
                db.update_table("wizard")
                    .set("house_id", 3)
                    .set("first_name", "Luna")
                    .and_where("id", "=", 9)
                    .and_where_expr(|eb| eb.cmp("active", "=", true))
                    .returning_all()
                    .compile()
            },
            r#"update "wizard" set "house_id" = ?, "first_name" = ? where "id" = ? and "active" = ? returning *"#,
            vec![Value::I64(3), text("Luna"), Value::I64(9), Value::Bool(true)],
        );
        check(
            |db| {
                db.update_table("wizard as w")
                    .set("nickname", None::<&str>)
                    .set("level", sql::raw("level + 1"))
                    .and_where_ref("w.house_id", "=", "w.id")
                    .returning("w.id")
                    .compile()
            },
            r#"update "wizard" as "w" set "nickname" = ?, "level" = level + 1 where "w"."house_id" = "w"."id" returning "w"."id""#,
            vec![Value::Null],
        );
    }

    #[test]
    fn a_set_value_may_be_a_subquery() {
        check(
            |db| {
                db.update_table("wizard")
                    .set(
                        "house_id",
                        db.select_from("house").select("id").and_where("name", "=", "Ravenclaw"),
                    )
                    .compile()
            },
            r#"update "wizard" set "house_id" = (select "id" from "house" where "name" = ?)"#,
            vec![text("Ravenclaw")],
        );
    }

    #[test]
    fn hostile_names_are_quoted_and_values_bound() {
        check(
            |db| {
                db.update_table("wizard")
                    .set(r#"x" = 1; drop table house; --"#, "y'; drop table house; --")
                    .compile()
            },
            r#"update "wizard" set "x"" = 1; drop table house; --" = ?"#,
            vec![text("y'; drop table house; --")],
        );
    }

    #[test]
    fn an_update_needs_a_set() {
        check_error(
            |db| db.update_table("wizard").and_where("id", "=", 1).compile(),
            table_error("wizard", |e| match e {
                Error::EmptyUpdate { table } => Some(table),
                _ => None,
            }),
        );
        check_error(
            |db| db.update_table("wizard").set("a.b.c.d", 1).compile(),
            reference_error("a.b.c.d"),
        );
    }
}

mod delete {
    use super::*;

    #[test]
    fn deletes_rows() {
        check(|db| db.delete_from("spell").compile(), r#"delete from "spell""#, vec![]);
        check(
            |db| {
                db.delete_from("spell")
                    .and_where("name", "=", "Avada Kedavra")
                    .and_where("wizard_id", "in", Vec::<i64>::new())
                    .returning(["id", "name"])
                    .compile()
            },
            r#"delete from "spell" where "name" = ? and 1 = 0 returning "id", "name""#,
            vec![text("Avada Kedavra")],
        );
        check(
            |db| {
                db.delete_from("spell as s")
                    .and_where_expr(|eb| eb.or([eb.cmp("s.id", "=", 1), eb.cmp("s.id", "=", 2)]))
                    .returning_all()
                    .compile()
            },
            r#"delete from "spell" as "s" where ("s"."id" = ? or "s"."id" = ?) returning *"#,
            vec![Value::I64(1), Value::I64(2)],
        );
    }

    #[test]
    fn a_malformed_condition_is_returned() {
        check_error(
            |db| db.delete_from("spell").and_where("id", "==>", 1).compile(),
            operator_error("==>"),
        );
    }
}

mod raw_sql {
    use super::*;
    use crate::sql::AssertSqlSafe;

    #[test]
    fn raw_text_is_written_as_given() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where(sql::raw("lower(first_name)"), "=", "harry")
                    .compile()
            },
            r#"select * from "wizard" where lower(first_name) = ?"#,
            vec![text("harry")],
        );
        let table = String::from("wizard");
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where_expr(|eb| {
                        eb.cmp("id", "=", sql::raw(AssertSqlSafe(format!("(select max(id) from {table})"))))
                    })
                    .compile()
            },
            r#"select * from "wizard" where "id" = (select max(id) from wizard)"#,
            vec![],
        );
    }

    #[test]
    fn helpers_quote_bind_or_inline() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where(sql::id(["hogwarts", "wizard", "first_name"]), "=", sql::val("Harry"))
                    .and_where(sql::ref_("w.house_id"), "=", sql::lit(2))
                    .and_where(sql::lit(true), "=", sql::table("hogwarts.house"))
                    .and_where(sql::id("a\"b"), "is", sql::lit(None::<i64>))
                    .compile()
            },
            r#"select * from "wizard" where "hogwarts"."wizard"."first_name" = ? and "w"."house_id" = 2 and true = "hogwarts"."house" and "a""b" is null"#,
            vec![text("Harry")],
        );
    }

    #[test]
    fn join_separates_items() {
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("house_id", "in", sql::join([1, 2], sql::raw(" + ")))
                    .compile()
            },
            r#"select * from "wizard" where "house_id" in ? + ?"#,
            vec![Value::I64(1), Value::I64(2)],
        );
        check(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where(sql::raw("coalesce"), "=", sql::join(Vec::<i64>::new(), sql::raw(", ")))
                    .compile()
            },
            r#"select * from "wizard" where coalesce = "#,
            vec![],
        );
    }

    #[test]
    fn a_bad_part_is_returned() {
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where(sql::ref_("a.b.c.d"), "=", 1)
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("a", "=", sql::table("a.b.c"))
                    .compile()
            },
            reference_error("a.b.c"),
        );
        check_error(
            |db| {
                db.select_from("wizard")
                    .select_all()
                    .and_where("a", "=", sql::join([sql::ref_("a.b.c.d")], sql::raw(",")))
                    .compile()
            },
            reference_error("a.b.c.d"),
        );
    }
}
