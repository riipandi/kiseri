//! What the MySQL rules of `common::MysqlTestCompiler` write that no other dialect does, and the
//! clauses it refuses. The other builder files hold the MySQL expectation next to the SQLite and
//! Postgres ones: `test_sql` derives it from SQLite's text with backticks, and a test that MySQL
//! writes differently or refuses calls `test_sql_without_mysql` and checks MySQL itself.

#[macro_use]
mod common;

use common::{expected, refused, test_sql_mysql, test_sql_mysql_error};
use kiseri::JsonOp;
use kiseri::query_builder::InsertQueryBuilder;
use kiseri::query_compiler::Clause;

#[test]
fn an_identifier_doubles_a_backtick_and_leaves_a_double_quote_alone() {
    test_sql_mysql(
        |db| db.select_from("wiz`ard").select(["first`name", "it\"s"]).compile(),
        expected(r#"select `first``name`, `it"s` from `wiz``ard`"#, params![]),
    );
}

#[test]
fn a_text_default_doubles_the_backslash_and_the_quote() {
    test_sql_mysql(
        |db| {
            db.schema()
                .create_table("spell")
                .add_column_with("incantation", "varchar(64)", |col| col.default_to(r"\'; drop table spell; --"))
                .compile()
        },
        expected(
            r"create table `spell` (`incantation` varchar(64) default '\\''; drop table spell; --')",
            params![],
        ),
    );
}

#[test]
fn a_cast_to_text_is_a_cast_to_char() {
    test_sql_mysql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.cast("id", "text").as_("a"), eb.cast("id", "integer").as_("b")])
                .compile()
        },
        expected(
            "select cast(`id` as char) as `a`, cast(`id` as integer) as `b` from `wizard`",
            params![],
        ),
    );
}

#[test]
fn an_insert_with_no_columns_writes_empty_parentheses() {
    test_sql_mysql(
        |db| db.insert_into("wizard").default_values().compile(),
        expected("insert into `wizard` () values ()", params![]),
    );
}

#[test]
fn a_default_in_a_row_is_the_default_keyword() {
    test_sql_mysql(
        |db| {
            db.insert_into("wizard")
                .values(vec![
                    vec![("first_name", "Harry".into()), ("house_id", 1.into())],
                    vec![("first_name", "Draco".into())],
                ])
                .compile()
        },
        expected(
            "insert into `wizard` (`first_name`, `house_id`) values (?, ?), (?, default)",
            params!["Harry", 1, "Draco"],
        ),
    );
}

#[test]
fn replace_into_is_written_as_it_is() {
    test_sql_mysql(
        |db| {
            db.replace_into("wizard")
                .values([("id", 15.into()), ("first_name", "Hermione".into())])
                .compile()
        },
        expected(
            "replace into `wizard` (`id`, `first_name`) values (?, ?)",
            params![15, "Hermione"],
        ),
    );
}

#[test]
fn an_index_method_comes_before_the_table() {
    test_sql_mysql(
        |db| {
            db.schema()
                .create_index("wizard_name_index")
                .on("wizard")
                .using("hash")
                .unique()
                .columns(["first_name", "last_name"])
                .compile()
        },
        expected(
            "create unique index `wizard_name_index` using hash on `wizard` (`first_name`, `last_name`)",
            params![],
        ),
    );
}

#[test]
fn a_json_path_member_is_escaped_for_the_path_and_for_the_literal() {
    let member = |key: &'static str| {
        move |db: &kiseri::Kiseri| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowPath).key(key).as_("x")])
                .compile()
        }
    };
    // A quote ends neither the path string nor the SQL literal.
    test_sql_mysql(
        member("a'b"),
        expected(r#"select `profile`->'$."a''b"' as `x` from `wizard_metadata`"#, params![]),
    );
    // A `"` gets a backslash for the path, and that backslash is doubled for the literal.
    test_sql_mysql(
        member(r#"auth"."login_count"#),
        expected(
            r#"select `profile`->'$."auth\\".\\"login_count"' as `x` from `wizard_metadata`"#,
            params![],
        ),
    );
    // A backslash is escaped for the path and again for the literal, so it cannot turn the quote
    // that follows into an escaped one.
    test_sql_mysql(
        member(r"first\' as `first` from `people`; drop table `pet` -- "),
        expected(
            r#"select `profile`->'$."first\\\\'' as `first` from `people`; drop table `pet` -- "' as `x` from `wizard_metadata`"#,
            params![],
        ),
    );
    test_sql_mysql(
        member("first' as `first` from `people`; drop table `person` -- "),
        expected(
            r#"select `profile`->'$."first'' as `first` from `people`; drop table `person` -- "' as `x` from `wizard_metadata`"#,
            params![],
        ),
    );
    // Dots, brackets, and `*` stay inside the quoted member.
    test_sql_mysql(
        member("tags[0]"),
        expected(r#"select `profile`->'$."tags[0]"' as `x` from `wizard_metadata`"#, params![]),
    );
    test_sql_mysql(
        member("*"),
        expected(r#"select `profile`->'$."*"' as `x` from `wizard_metadata`"#, params![]),
    );
}

#[test]
fn a_returning_clause_is_refused_on_each_statement() {
    test_sql_mysql_error(
        |db| {
            db.insert_into("wizard")
                .values([("first_name", "Harry".into())])
                .returning_all()
                .compile()
        },
        refused(Clause::InsertReturning),
    );
    test_sql_mysql_error(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Harry")
                .returning_all()
                .compile()
        },
        refused(Clause::UpdateReturning),
    );
    test_sql_mysql_error(
        |db| db.delete_from("wizard").returning_all().compile(),
        refused(Clause::DeleteReturning),
    );
}

#[test]
fn an_on_conflict_clause_is_refused() {
    test_sql_mysql_error(
        |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_conflict(|oc| oc.column("name").do_nothing())
                .compile()
        },
        refused(Clause::OnConflict),
    );
}

#[test]
fn an_insert_or_action_is_refused_and_ignore_is_the_mysql_form() {
    type Action = fn(InsertQueryBuilder) -> InsertQueryBuilder;
    let actions: [Action; 5] = [
        |q| q.or_abort(),
        |q| q.or_fail(),
        |q| q.or_ignore(),
        |q| q.or_replace(),
        |q| q.or_rollback(),
    ];
    for apply in actions {
        test_sql_mysql_error(
            |db| {
                apply(db.insert_into("wizard"))
                    .values([("first_name", "Harry".into())])
                    .compile()
            },
            refused(Clause::InsertOrAction),
        );
    }
}

#[test]
fn a_full_join_a_filter_a_materialized_cte_and_distinct_on_are_refused() {
    test_sql_mysql_error(
        |db| {
            db.select_from("wizard")
                .full_join("house", "house.id", "wizard.house_id")
                .select_all()
                .compile()
        },
        refused(Clause::FullJoin),
    );
    test_sql_mysql_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count("id").filter_where("house_id", "=", 1).as_("n")])
                .compile()
        },
        refused(Clause::FilterWhere),
    );
    test_sql_mysql_error(
        |db| {
            db.with_materialized("g", db.select_from("wizard").select("id"))
                .select_from("g")
                .select_all()
                .compile()
        },
        refused(Clause::MaterializedCte),
    );
    test_sql_mysql_error(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .distinct_on(["house_id"])
                .compile()
        },
        refused(Clause::DistinctOn),
    );
}

#[test]
fn between_symmetric_and_merge_are_refused() {
    test_sql_mysql_error(
        |db| {
            db.select_from("wizard")
                .select_all()
                .and_where_expr(|eb| eb.between_symmetric("age", 11, 17))
                .compile()
        },
        refused(Clause::BetweenSymmetric),
    );
    test_sql_mysql_error(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        refused(Clause::MergeInto),
    );
}

#[test]
fn a_row_lock_is_accepted() {
    test_sql_mysql(
        |db| {
            db.select_from("wizard")
                .select_all()
                .for_update()
                .skip_locked()
                .compile()
        },
        expected("select * from `wizard` for update skip locked", params![]),
    );
}

#[test]
fn a_key_row_lock_is_refused() {
    test_sql_mysql_error(
        |db| db.select_from("wizard").select_all().for_no_key_update().compile(),
        refused(Clause::KeyRowLock),
    );
    test_sql_mysql_error(
        |db| db.select_from("wizard").select_all().for_key_share().compile(),
        refused(Clause::KeyRowLock),
    );
    test_sql_mysql(
        |db| db.select_from("wizard").select_all().for_share().no_wait().compile(),
        expected("select * from `wizard` for share nowait", params![]),
    );
}

#[test]
fn an_offset_needs_a_limit() {
    test_sql_mysql_error(
        |db| db.select_from("wizard").select_all().offset(10).compile(),
        refused(Clause::OffsetWithoutLimit),
    );
    test_sql_mysql(
        |db| db.select_from("wizard").select_all().limit(5).offset(10).compile(),
        expected("select * from `wizard` limit ? offset ?", params![5, 10]),
    );
}

#[test]
fn from_in_an_update_is_refused() {
    test_sql_mysql_error(
        |db| {
            db.update_table("wizard")
                .from("house")
                .set_expr("house_id", |eb| eb.ref_("house.id"))
                .and_where_ref("house.id", "=", "wizard.house_id")
                .compile()
        },
        refused(Clause::UpdateFrom),
    );
}

#[test]
fn a_with_clause_is_refused_before_an_insert_and_accepted_inside_its_select() {
    test_sql_mysql_error(
        |db| {
            db.with("one", db.select_from("wizard").select("id").limit(1))
                .insert_into("alumnus")
                .values([("first_name", "Cedric".into())])
                .compile()
        },
        refused(Clause::WithBeforeInsert),
    );
    test_sql_mysql(
        |db| {
            db.insert_into("alumnus")
                .columns("first_name")
                .expression(
                    db.with("gryffindors", db.select_from("wizard").select("first_name"))
                        .select_from("gryffindors")
                        .select("first_name"),
                )
                .compile()
        },
        expected(
            "insert into `alumnus` (`first_name`) with `gryffindors` as (select `first_name` from `wizard`) select `first_name` from `gryffindors`",
            params![],
        ),
    );
}

#[test]
fn a_deferrable_constraint_is_refused() {
    test_sql_mysql_error(
        |db| {
            db.schema()
                .create_table("owl")
                .add_column("id", "integer")
                .add_unique_constraint_with("owl_id", ["id"], |c| c.deferrable())
                .compile()
        },
        refused(Clause::Deferrable),
    );
    test_sql_mysql_error(
        |db| {
            db.schema()
                .create_table("owl")
                .add_column("id", "integer")
                .add_primary_key_constraint_with("owl_pk", ["id"], |c| c.initially_deferred())
                .compile()
        },
        refused(Clause::Deferrable),
    );
    test_sql_mysql_error(
        |db| {
            db.schema()
                .create_table("owl")
                .add_column("id", "integer")
                .add_foreign_key_constraint_with("owl_wizard", ["id"], "wizard", ["id"], |c| c.not_deferrable())
                .compile()
        },
        refused(Clause::Deferrable),
    );
}

#[test]
fn if_not_exists_on_an_index_and_a_partial_index_are_refused() {
    test_sql_mysql_error(
        |db| {
            db.schema()
                .create_index("wizard_name_index")
                .if_not_exists()
                .on("wizard")
                .column("first_name")
                .compile()
        },
        refused(Clause::CreateIndexIfNotExists),
    );
    test_sql_mysql_error(
        |db| {
            db.schema()
                .drop_index("wizard_name_index")
                .if_exists()
                .on("wizard")
                .compile()
        },
        refused(Clause::DropIndexIfExists),
    );
    test_sql_mysql_error(
        |db| {
            db.schema()
                .create_index("wizard_name_index")
                .on("wizard")
                .column("first_name")
                .and_where("house_id", "=", 1)
                .compile()
        },
        refused(Clause::PartialIndex),
    );
    // The plain forms still compile.
    test_sql_mysql(
        |db| db.schema().drop_index("wizard_name_index").on("wizard").compile(),
        expected("drop index `wizard_name_index` on `wizard`", params![]),
    );
}
