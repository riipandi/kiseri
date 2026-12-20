//! Kysely's plugin tests, for SQLite and Postgres: `with-schema.test.ts` (`ported 17 / skipped 11
//! of 28`), `deduplicate-joins.test.ts` (4 of 4), and `camel-case.test.ts` (`ported 5 / skipped
//! 4 of 9`), plus tests of our own for the registration order, `without_plugins`, and the options.
//!
//! Skipped from `with-schema.test.ts`: the nested `json_agg` and `to_json` case (the two functions
//! are covered by one test), the eight `of` table cases (the row locks take no `of` list), and
//! `create view` and `drop view` (no view builders). Skipped from
//! `camel-case.test.ts`: the cases that read a live database (the table's creation, the select in
//! a transaction, the two nested-object cases; the executor tests in `execute.rs` cover the
//! result side).
//!
//! `with-schema.test.ts` marks SQLite `NOT_SUPPORTED` because the schema `mammals` does not exist
//! there; the plugin writes the same text on both dialects, so the cases run on both.

#[macro_use]
mod common;

use common::{
    expected, refused, test_sql, test_sql_mysql, test_sql_mysql_error, test_sql_postgres, test_sql_without_mysql,
};
use kiseri::operation_node::{IdentifierNode, OperationNodeTransformer, RootNode};
use kiseri::plugin::{CamelCase, DeduplicateJoins, Plugin};
use kiseri::query_compiler::Clause;
use kiseri::{Kiseri, QueryId, sql};

// WithSchema

#[test]
fn with_schema_adds_the_schema_to_the_table() {
    test_sql(
        |db| db.with_schema("hogwarts").select_from("wizard").select_all().compile(),
        expected(r#"select * from "hogwarts"."wizard""#, params![]),
        expected(r#"select * from "hogwarts"."wizard""#, params![]),
    );
}

#[test]
fn with_schema_adds_the_schema_for_joins() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .select_from("wizard as p")
                .left_join("wizard", "wizard.id", "p.id")
                .select_all()
                .compile()
        },
        expected(
            r#"select * from "hogwarts"."wizard" as "p" left join "hogwarts"."wizard" on "hogwarts"."wizard"."id" = "p"."id""#,
            params![],
        ),
        expected(
            r#"select * from "hogwarts"."wizard" as "p" left join "hogwarts"."wizard" on "hogwarts"."wizard"."id" = "p"."id""#,
            params![],
        ),
    );
}

#[test]
fn with_schema_adds_the_schema_for_aliased_joins() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .select_from("wizard as p1")
                .left_join("wizard as p2", "p1.id", "p2.id")
                .select_all()
                .compile()
        },
        expected(
            r#"select * from "hogwarts"."wizard" as "p1" left join "hogwarts"."wizard" as "p2" on "p1"."id" = "p2"."id""#,
            params![],
        ),
        expected(
            r#"select * from "hogwarts"."wizard" as "p1" left join "hogwarts"."wizard" as "p2" on "p1"."id" = "p2"."id""#,
            params![],
        ),
    );
}

#[test]
fn with_schema_leaves_aliases_alone() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .select_from("wizard as p")
                .select("p.first_name")
                .compile()
        },
        expected(r#"select "p"."first_name" from "hogwarts"."wizard" as "p""#, params![]),
        expected(r#"select "p"."first_name" from "hogwarts"."wizard" as "p""#, params![]),
    );
}

#[test]
fn with_schema_adds_the_schema_for_subqueries() {
    let sql = lines_of(&[
        r#"select "hogwarts"."wizard"."first_name","#,
        r#"(select "first_name" from "hogwarts"."wizard" as "p" where "p"."id" = "hogwarts"."wizard"."id") as "p_name""#,
        r#"from "hogwarts"."wizard""#,
    ]);
    test_sql(
        |db| {
            let db = db.with_schema("hogwarts");
            db.select_from("wizard")
                .select("wizard.first_name")
                .select_expr(|eb| {
                    [eb.select_from("wizard as p")
                        .select("first_name")
                        .and_where_ref("p.id", "=", "wizard.id")
                        .as_("p_name")]
                })
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn with_schema_adds_the_schema_to_insert_update_and_delete() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .insert_into("wizard")
                .values([("first_name", "Harry".into())])
                .compile()
        },
        expected(
            r#"insert into "hogwarts"."wizard" ("first_name") values ($1)"#,
            params!["Harry"],
        ),
        expected(r#"insert into "hogwarts"."wizard" ("first_name") values (?)"#, params!["Harry"]),
    );
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .update_table("wizard")
                .set("first_name", "Harry")
                .and_where("id", "=", 1)
                .compile()
        },
        expected(
            r#"update "hogwarts"."wizard" set "first_name" = $1 where "id" = $2"#,
            params!["Harry", 1],
        ),
        expected(
            r#"update "hogwarts"."wizard" set "first_name" = ? where "id" = ?"#,
            params!["Harry", 1],
        ),
    );
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .delete_from("wizard")
                .and_where("id", "=", 1)
                .compile()
        },
        expected(r#"delete from "hogwarts"."wizard" where "id" = $1"#, params![1]),
        expected(r#"delete from "hogwarts"."wizard" where "id" = ?"#, params![1]),
    );
}

#[test]
fn with_schema_adds_the_schema_to_the_using_clause() {
    // SQLite has no `using` in a delete.
    test_sql_postgres(
        |db| {
            db.with_schema("hogwarts")
                .delete_from("wizard")
                .using("house")
                .and_where_ref("wizard.house_id", "=", "house.id")
                .compile()
        },
        expected(
            r#"delete from "hogwarts"."wizard" using "hogwarts"."house" where "hogwarts"."wizard"."house_id" = "hogwarts"."house"."id""#,
            params![],
        ),
    );
}

#[test]
fn with_schema_leaves_common_table_expression_names_alone() {
    let sql = lines_of(&[
        r#"with "gryffindor" as (select "id" from "hogwarts"."wizard")"#,
        r#"select * from "gryffindor""#,
    ]);
    test_sql(
        |db| {
            let db = db.with_schema("hogwarts");
            db.with("gryffindor", db.select_from("wizard").select("id"))
                .select_from("gryffindor")
                .select_all()
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn with_schema_leaves_cte_names_alone_in_subqueries() {
    let sql = lines_of(&[
        r#"select * from "hogwarts"."wizard" where "id" in"#,
        r#"(with "gryffindor" as (select "id" from "hogwarts"."wizard") select "id" from "gryffindor")"#,
    ]);
    test_sql(
        |db| {
            let db = db.with_schema("hogwarts");
            db.select_from("wizard")
                .select_all()
                .and_where(
                    "id",
                    "in",
                    db.with("gryffindor", db.select_from("wizard").select("id"))
                        .select_from("gryffindor")
                        .select("id"),
                )
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn with_schema_adds_the_schema_for_references() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .schema()
                .create_table("spell")
                .add_column_with("wizard_id", "integer", |column| column.references("wizard.id"))
                .compile()
        },
        expected(
            r#"create table "hogwarts"."spell" ("wizard_id" integer references "hogwarts"."wizard" ("id"))"#,
            params![],
        ),
        expected(
            r#"create table "hogwarts"."spell" ("wizard_id" integer references "hogwarts"."wizard" ("id"))"#,
            params![],
        ),
    );
}

#[test]
fn with_schema_does_not_add_the_schema_for_a_created_index() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .schema()
                .create_index("wizard_name_index")
                .on("wizard")
                .column("first_name")
                .compile()
        },
        expected(
            r#"create index "wizard_name_index" on "hogwarts"."wizard" ("first_name")"#,
            params![],
        ),
        expected(
            r#"create index "wizard_name_index" on "hogwarts"."wizard" ("first_name")"#,
            params![],
        ),
    );
}

#[test]
fn with_schema_adds_the_schema_for_a_dropped_index() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .schema()
                .drop_index("wizard_name_index")
                .compile()
        },
        expected(r#"drop index "hogwarts"."wizard_name_index""#, params![]),
        expected(r#"drop index "hogwarts"."wizard_name_index""#, params![]),
    );
}

#[test]
fn with_schema_does_not_add_the_schema_for_json_agg_and_to_json_arguments() {
    test_sql(
        |db| {
            let db = db.with_schema("hogwarts");
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        eb.fn_().agg("json_agg", [sql::table("wizard")]).as_("one"),
                        eb.fn_()
                            .agg("json_agg", [sql::table("wizard")])
                            .order_by(("wizard.first_name", "desc"))
                            .as_("two"),
                        eb.fn_().call("to_json", [sql::table("wizard")]).as_("three"),
                    ]
                })
                .compile()
        },
        expected(
            r#"select json_agg("wizard") as "one", json_agg("wizard" order by "hogwarts"."wizard"."first_name" desc) as "two", to_json("wizard") as "three" from "hogwarts"."wizard""#,
            params![],
        ),
        expected(
            r#"select json_agg("wizard") as "one", json_agg("wizard" order by "hogwarts"."wizard"."first_name" desc) as "two", to_json("wizard") as "three" from "hogwarts"."wizard""#,
            params![],
        ),
    );
}

#[test]
fn with_schema_keeps_a_schema_the_table_already_has() {
    test_sql(
        |db| {
            db.with_schema("hogwarts")
                .select_from("azkaban.wizard")
                .select_all()
                .compile()
        },
        expected(r#"select * from "azkaban"."wizard""#, params![]),
        expected(r#"select * from "azkaban"."wizard""#, params![]),
    );
}

#[test]
fn with_schema_quotes_the_schema() {
    let build = |db: &kiseri::Kiseri| db.with_schema(r#"a"b"#).select_from("wizard").select_all().compile();
    test_sql_without_mysql(
        build,
        expected(r#"select * from "a""b"."wizard""#, params![]),
        expected(r#"select * from "a""b"."wizard""#, params![]),
    );
    test_sql_mysql(build, expected(r#"select * from `a"b`.`wizard`"#, params![]));
}

#[test]
fn with_schema_adds_the_schema_to_a_merge() {
    test_sql_postgres(
        |db| {
            db.with_schema("hogwarts")
                .merge_into("owl as target")
                .using("owl_staging as source", "source.id", "target.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "hogwarts"."owl" as "target" using "hogwarts"."owl_staging" as "source" on "source"."id" = "target"."id" when matched then delete"#,
            params![],
        ),
    );
}

// DeduplicateJoins

#[test]
fn deduplicate_joins_removes_simple_duplicate_joins() {
    test_sql(
        |db| {
            db.with_plugin(DeduplicateJoins::new())
                .select_from("wizard")
                .inner_join("owl", "owl.wizard_id", "wizard.id")
                .inner_join("owl", "owl.wizard_id", "wizard.id")
                .select_all()
                .compile()
        },
        expected(
            r#"select * from "wizard" inner join "owl" on "owl"."wizard_id" = "wizard"."id""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" inner join "owl" on "owl"."wizard_id" = "wizard"."id""#,
            params![],
        ),
    );
}

#[test]
fn deduplicate_joins_removes_complex_duplicate_joins() {
    test_sql(
        |db| {
            let db = db.with_plugin(DeduplicateJoins::new());
            let join = || {
                db.select_from("owl")
                    .select(["wizard_id", "id as owl_id", "species"])
                    .as_("p")
            };
            db.select_from("wizard")
                .inner_join_on(join(), |join| {
                    join.on_ref("p.wizard_id", "=", "wizard.id")
                        .on("p.species", "in", ["snowy", "barn"])
                })
                .inner_join_on(join(), |join| {
                    join.on_ref("p.wizard_id", "=", "wizard.id")
                        .on("p.species", "in", ["snowy", "barn"])
                })
                .select_all()
                .compile()
        },
        expected(
            r#"select * from "wizard" inner join (select "wizard_id", "id" as "owl_id", "species" from "owl") as "p" on "p"."wizard_id" = "wizard"."id" and "p"."species" in ($1, $2)"#,
            params!["snowy", "barn"],
        ),
        expected(
            r#"select * from "wizard" inner join (select "wizard_id", "id" as "owl_id", "species" from "owl") as "p" on "p"."wizard_id" = "wizard"."id" and "p"."species" in (?, ?)"#,
            params!["snowy", "barn"],
        ),
    );
}

#[test]
fn deduplicate_joins_keeps_joins_that_differ() {
    let sql = r#"select * from "wizard" inner join "owl" on "owl"."wizard_id" = "wizard"."id" inner join "spell" on "spell"."owl_id" = "owl"."id""#;
    test_sql(
        |db| {
            db.with_plugin(DeduplicateJoins::new())
                .select_from("wizard")
                .inner_join("owl", "owl.wizard_id", "wizard.id")
                .inner_join("spell", "spell.owl_id", "owl.id")
                .select_all()
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn deduplicate_joins_preserves_the_order_of_joins() {
    let sql = r#"select * from "wizard" inner join "owl" on "owl"."wizard_id" = "wizard"."id" inner join "spell" on "spell"."owl_id" = "owl"."id""#;
    test_sql(
        |db| {
            db.with_plugin(DeduplicateJoins::new())
                .select_from("wizard")
                .inner_join("owl", "owl.wizard_id", "wizard.id")
                .inner_join("spell", "spell.owl_id", "owl.id")
                .inner_join("owl", "owl.wizard_id", "wizard.id")
                .select_all()
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn deduplicate_joins_reaches_update_delete_and_nested_selects() {
    let build = |db: &Kiseri| {
        db.with_plugin(DeduplicateJoins::new())
            .update_table("wizard")
            .set("first_name", "Harry")
            .from("house")
            .inner_join("owl", "owl.wizard_id", "wizard.id")
            .inner_join("owl", "owl.wizard_id", "wizard.id")
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"update "wizard" set "first_name" = $1 from "house" inner join "owl" on "owl"."wizard_id" = "wizard"."id""#,
            params!["Harry"],
        ),
        expected(
            r#"update "wizard" set "first_name" = ? from "house" inner join "owl" on "owl"."wizard_id" = "wizard"."id""#,
            params!["Harry"],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::UpdateFrom));
    let sql = r#"select * from "wizard" where "id" in (select "id" from "owl" inner join "spell" on "spell"."owl_id" = "owl"."id")"#;
    test_sql(
        |db| {
            let db = db.with_plugin(DeduplicateJoins::new());
            db.select_from("wizard")
                .select_all()
                .and_where(
                    "id",
                    "in",
                    db.select_from("owl")
                        .inner_join("spell", "spell.owl_id", "owl.id")
                        .inner_join("spell", "spell.owl_id", "owl.id")
                        .select("id"),
                )
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

// CamelCase

#[test]
fn camel_case_converts_a_select_query() {
    let sql = lines_of(&[
        r#"select "spell_book"."spell_name" from "spell_book""#,
        r#"inner join "spell_book" as "spell_book2" on "spell_book2"."id" = "spell_book"."id""#,
        r#"order by "spell_book"."spell_name""#,
    ]);
    test_sql(
        |db| {
            db.with_plugin(CamelCase::new())
                .select_from("spellBook")
                .select("spellBook.spellName")
                .inner_join("spellBook as spellBook2", "spellBook2.id", "spellBook.id")
                .order_by("spellBook.spellName")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn camel_case_converts_an_alter_table_query() {
    let sql = r#"alter table "spell_book" add column "spell_name" text references "spell_book" ("spell_name")"#;
    test_sql(
        |db| {
            db.with_plugin(CamelCase::new())
                .schema()
                .alter_table("spellBook")
                .add_column_with("spellName", "text", |column| column.references("spellBook.spellName"))
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn camel_case_converts_a_delete_using_query() {
    // SQLite has no `using` in a delete.
    test_sql_postgres(
        |db| {
            db.with_plugin(CamelCase::new())
                .delete_from("spellBook as c")
                .using("spellBook")
                .and_where("spellBook.spellName", "=", "Lumos")
                .compile()
        },
        expected(
            r#"delete from "spell_book" as "c" using "spell_book" where "spell_book"."spell_name" = $1"#,
            params!["Lumos"],
        ),
    );
}

#[test]
fn camel_case_converts_a_merge_query() {
    test_sql_postgres(
        |db| {
            db.with_plugin(CamelCase::new())
                .merge_into("spellBook")
                .using("spellBook as otherSpellBook", "spellBook.spellName", "otherSpellBook.spellName")
                .when_matched()
                .then_update_set(|set| set.set_expr("spellName", |eb| eb.ref_("otherSpellBook.spellName")))
                .compile()
        },
        expected(
            concat!(
                r#"merge into "spell_book" using "spell_book" as "other_spell_book" "#,
                r#"on "spell_book"."spell_name" = "other_spell_book"."spell_name" "#,
                r#"when matched then update set "spell_name" = "other_spell_book"."spell_name""#,
            ),
            params![],
        ),
    );
}

#[test]
fn camel_case_does_not_add_a_second_underscore_in_a_nested_query() {
    let sql = r#"select * from (select "address_row_1" from "spell_book") as "original_query""#;
    test_sql(
        |db| {
            let db = db.with_plugin(CamelCase::new().underscore_before_digits(true));
            db.select_from(db.select_from("spellBook").select("addressRow1").as_("originalQuery"))
                .select_all()
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn camel_case_leaves_raw_sql_function_names_and_values_alone() {
    test_sql(
        |db| {
            db.with_plugin(CamelCase::new())
                .select_from("spellBook")
                .select_expr(|eb| [eb.fn_().call("myFunction", ["spellName"]).as_("spellCount")])
                .and_where_expr(|eb| eb.cmp("spellName", "=", "fooBar"))
                .compile()
        },
        expected(
            r#"select myFunction("spell_name") as "spell_count" from "spell_book" where "spell_name" = $1"#,
            params!["fooBar"],
        ),
        expected(
            r#"select myFunction("spell_name") as "spell_count" from "spell_book" where "spell_name" = ?"#,
            params!["fooBar"],
        ),
    );
}

#[test]
fn camel_case_options_change_the_name_mapping() {
    let upper = CamelCase::new().upper_case(true);
    let between = CamelCase::new().underscore_between_uppercase_letters(true);
    let plain = CamelCase::new();
    let name = |plugin: &CamelCase, name: &str| {
        let db = Kiseri::new(kiseri_sqlite::SqliteDialect::compile_only()).with_plugin(plugin.clone());
        let query = db.select_from(name).select_all().compile().unwrap();
        query
            .sql
            .trim_start_matches("select * from ")
            .trim_matches('"')
            .to_owned()
    };
    assert_eq!(name(&plain, "userID"), "user_id");
    assert_eq!(name(&between, "userID"), "user_i_d");
    assert_eq!(name(&upper, "spellBook"), "SPELL_BOOK");
    assert_eq!(name(&plain, "spell_book"), "spell_book");
}

// The registration order

/// Appends its tag to every table name, so the order the plugins ran in is in the SQL.
struct Tag(&'static str);

impl Plugin for Tag {
    fn transform_query(&self, _query_id: QueryId, node: RootNode) -> RootNode {
        struct Append<'a>(&'a str);
        impl OperationNodeTransformer for Append<'_> {
            fn transform_identifier(&mut self, node: IdentifierNode) -> IdentifierNode {
                IdentifierNode {
                    name: format!("{}{}", node.name, self.0),
                }
            }
        }
        Append(self.0).transform_root(node)
    }
}

#[test]
fn plugins_run_in_registration_order() {
    test_sql(
        |db| {
            db.with_plugin(Tag("_a"))
                .with_plugin(CamelCase::new())
                .with_plugin(Tag("_b"))
                .select_from("spellBook")
                .select_all()
                .compile()
        },
        expected(r#"select * from "spell_book_a_b""#, params![]),
        expected(r#"select * from "spell_book_a_b""#, params![]),
    );
    // Reversed, the snake-casing sees "spellBook_b_a" and leaves the tags alone.
    test_sql(
        |db| {
            db.with_plugin(Tag("_b"))
                .with_plugin(Tag("_a"))
                .with_plugin(CamelCase::new())
                .select_from("spellBook")
                .select_all()
                .compile()
        },
        expected(r#"select * from "spell_book_b_a""#, params![]),
        expected(r#"select * from "spell_book_b_a""#, params![]),
    );
}

#[test]
fn with_schema_runs_before_the_other_plugins() {
    test_sql(
        |db| {
            db.with_plugin(CamelCase::new())
                .with_schema("hogwartsCastle")
                .select_from("spellBook")
                .select_all()
                .compile()
        },
        expected(r#"select * from "hogwarts_castle"."spell_book""#, params![]),
        expected(r#"select * from "hogwarts_castle"."spell_book""#, params![]),
    );
}

#[test]
fn without_plugins_drops_them_and_leaves_the_original_alone() {
    test_sql(
        |db| {
            let camel = db.with_plugin(CamelCase::new());
            let plain = camel.without_plugins();
            assert!(
                camel
                    .select_from("spellBook")
                    .select_all()
                    .compile()?
                    .sql
                    .contains("spell_book")
            );
            plain.select_from("spellBook").select_all().compile()
        },
        expected(r#"select * from "spellBook""#, params![]),
        expected(r#"select * from "spellBook""#, params![]),
    );
}

#[test]
fn a_nested_builder_is_transformed_once() {
    // The inner builder is made from the plugin-bearing instance, and `Tag` changes a name every
    // time it runs.
    test_sql(
        |db| {
            let db = db.with_plugin(Tag("_x"));
            db.select_from(db.select_from("spell").select("name").as_("inner"))
                .select_all()
                .compile()
        },
        expected(r#"select * from (select "name_x" from "spell_x") as "inner_x""#, params![]),
        expected(r#"select * from (select "name_x" from "spell_x") as "inner_x""#, params![]),
    );
}

fn lines_of(parts: &[&str]) -> String {
    parts.join(" ")
}
