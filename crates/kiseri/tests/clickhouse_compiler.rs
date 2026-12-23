//! What the hooks ClickHouse needs write: typed placeholders, `distinct` in set operations, a
//! wrapped set operation, `alter table .. update`, `where true`, and `rename table`, plus the
//! clauses ClickHouse refuses. Each case compiles on a test dialect and compares the SQL text and
//! the parameters; the other dialects keep their own expectations in the builder files.

#[macro_use]
mod common;

use std::sync::Arc;

use common::refused;
use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler, QueryCompiler};
use kiseri::{CompiledQuery, Kiseri, Result, Value, sql};
use kiseri_sqlite::SqliteDialect;

struct ClickhouseTestCompiler;

impl DefaultQueryCompiler for ClickhouseTestCompiler {
    fn get_typed_parameter_placeholder(&self, parameter_number: usize, value: &Value) -> String {
        let data_type = match value {
            Value::Null => "Nullable(String)",
            Value::Bool(_) => "Bool",
            Value::I64(_) => "Int64",
            Value::F64(_) => "Float64",
            _ => "String",
        };
        format!("{{p{parameter_number}:{data_type}}}")
    }

    fn set_operations_write_distinct(&self) -> bool {
        true
    }

    fn wrap_ordered_set_operations(&self) -> bool {
        true
    }

    fn update_as_alter_table(&self) -> bool {
        true
    }

    fn write_where_true(&self) -> bool {
        true
    }

    fn rename_table_statement(&self) -> bool {
        true
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::Unique
            | Clause::ForeignKey
            | Clause::NamedPrimaryKey
            | Clause::TemporaryTable
            | Clause::UpdateReturning
            | Clause::UpdateFrom
            | Clause::MultiTableUpdate => Err(clause.unsupported_by("ClickHouse")),
            _ => Ok(()),
        }
    }
}

struct PlainAdapter;

impl DialectAdapter for PlainAdapter {}

struct ClickhouseTestDialect;

impl Dialect for ClickhouseTestDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(ClickhouseTestCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(PlainAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        SqliteDialect::compile_only().create_introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::new(NoDriver)
    }
}

fn check(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, sql: &str, parameters: Vec<Value>) {
    let compiled = build(&Kiseri::new(ClickhouseTestDialect)).expect("compiles");
    assert_eq!(compiled.sql, sql);
    assert_eq!(compiled.parameters, parameters);
}

fn check_error(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, clause: Clause) {
    match build(&Kiseri::new(ClickhouseTestDialect)) {
        Ok(query) => panic!("expected a refusal of {clause:?}, compiled {:?}", query.sql),
        Err(error) => assert!(refused(clause)(&error), "unexpected error {error:?}"),
    }
}

// placeholders

#[test]
fn a_placeholder_names_the_type_of_its_value() {
    check(
        |db| {
            db.insert_into("wizard")
                .values(vec![
                    ("id", Value::from(1)),
                    ("first_name", "Hermione".into()),
                    ("height", 1.65.into()),
                    ("alive", true.into()),
                    ("house", Value::Null),
                ])
                .compile()
        },
        r#"insert into "wizard" ("id", "first_name", "height", "alive", "house") values ({p1:Int64}, {p2:String}, {p3:Float64}, {p4:Bool}, {p5:Nullable(String)})"#,
        vec![1.into(), "Hermione".into(), 1.65.into(), true.into(), Value::Null],
    );
}

#[test]
fn a_placeholder_never_holds_the_content_of_its_value() {
    check(
        |db| {
            db.select_from("wizard")
                .select("id")
                .and_where("first_name", "=", "} or 1 = 1 --")
                .limit(2)
                .compile()
        },
        r#"select "id" from "wizard" where "first_name" = {p1:String} limit {p2:Int64}"#,
        params!["} or 1 = 1 --", 2],
    );
}

// set operations

#[test]
fn a_set_operation_without_all_writes_distinct() {
    check(
        |db| {
            db.select_from("wizard")
                .select("name")
                .union(db.select_from("spell").select("name"))
                .intersect(db.select_from("artifact").select("name"))
                .except(db.select_from("house").select("name"))
                .union_all(db.select_from("owl").select("name"))
                .compile()
        },
        r#"select "name" from "wizard" union distinct select "name" from "spell" intersect distinct select "name" from "artifact" except distinct select "name" from "house" union all select "name" from "owl""#,
        vec![],
    );
}

#[test]
fn an_ordered_or_limited_set_operation_is_wrapped() {
    check(
        |db| {
            db.select_from("wizard")
                .select("name")
                .and_where("id", ">", 3)
                .union_all(db.select_from("spell").select("name"))
                .order_by("name")
                .limit(2)
                .offset(1)
                .compile()
        },
        r#"select * from (select "name" from "wizard" where "id" > {p1:Int64} union all select "name" from "spell") order by "name" limit {p2:Int64} offset {p3:Int64}"#,
        params![3, 2, 1],
    );
}

#[test]
fn a_wrapped_set_operation_keeps_its_with_in_front() {
    check(
        |db| {
            db.with("w", db.select_from("wizard").select("name"))
                .select_from("w")
                .select("name")
                .union(db.select_from("spell").select("name"))
                .limit(1)
                .compile()
        },
        r#"with "w" as (select "name" from "wizard") select * from (select "name" from "w" union distinct select "name" from "spell") limit {p1:Int64}"#,
        params![1],
    );
}

#[test]
fn a_query_without_a_set_operation_is_not_wrapped() {
    check(
        |db| db.select_from("wizard").select("name").order_by("name").compile(),
        r#"select "name" from "wizard" order by "name""#,
        vec![],
    );
}

// writes

#[test]
fn an_update_is_an_alter_table() {
    check(
        |db| {
            db.update_table("wizard")
                .set("first_name", "Ginny")
                .set("house", "Gryffindor")
                .and_where("id", "=", 7)
                .compile()
        },
        r#"alter table "wizard" update "first_name" = {p1:String}, "house" = {p2:String} where "id" = {p3:Int64}"#,
        params!["Ginny", "Gryffindor", 7],
    );
}

#[test]
fn an_update_and_a_delete_without_a_condition_write_where_true() {
    check(
        |db| db.update_table("wizard").set("house", "none").compile(),
        r#"alter table "wizard" update "house" = {p1:String} where true"#,
        params!["none"],
    );
    check(
        |db| db.delete_from("wizard").compile(),
        r#"delete from "wizard" where true"#,
        vec![],
    );
    check(
        |db| db.delete_from("wizard").and_where("id", "=", 7).compile(),
        r#"delete from "wizard" where "id" = {p1:Int64}"#,
        params![7],
    );
}

#[test]
fn the_update_clauses_are_still_refused() {
    check_error(
        |db| db.update_table("wizard").set("house", "none").returning("id").compile(),
        Clause::UpdateReturning,
    );
}

// schema

#[test]
fn a_rename_is_a_statement_of_its_own() {
    check(
        |db| {
            db.schema()
                .alter_table("hogwarts.wizard")
                .rename_to("hogwarts.witch")
                .compile()
        },
        r#"rename table "hogwarts"."wizard" to "hogwarts"."witch""#,
        vec![],
    );
    check(
        |db| {
            db.schema()
                .alter_table("wizard")
                .rename_column("wand", "broom")
                .compile()
        },
        r#"alter table "wizard" rename column "wand" to "broom""#,
        vec![],
    );
}

#[test]
fn unique_is_refused_on_a_column_a_constraint_and_an_index() {
    check_error(
        |db| {
            db.schema()
                .create_table("wizard")
                .add_column_with("name", "text", |col| col.unique())
                .compile()
        },
        Clause::Unique,
    );
    check_error(
        |db| {
            db.schema()
                .create_table("wizard")
                .add_column("name", "text")
                .add_unique_constraint("wizard_name", ["name"])
                .compile()
        },
        Clause::Unique,
    );
    check_error(
        |db| {
            db.schema()
                .create_index("wizard_name")
                .unique()
                .on("wizard")
                .column("name")
                .compile()
        },
        Clause::Unique,
    );
}

#[test]
fn a_foreign_key_is_refused_on_a_column_and_as_a_constraint() {
    check_error(
        |db| {
            db.schema()
                .create_table("wand")
                .add_column_with("wizard_id", "integer", |col| col.references("wizard.id"))
                .compile()
        },
        Clause::ForeignKey,
    );
    check_error(
        |db| {
            db.schema()
                .create_table("wand")
                .add_column("wizard_id", "integer")
                .add_foreign_key_constraint("wand_wizard", ["wizard_id"], "wizard", ["id"])
                .compile()
        },
        Clause::ForeignKey,
    );
}

#[test]
fn a_named_primary_key_and_a_temporary_table_are_refused() {
    check_error(
        |db| {
            db.schema()
                .create_table("wizard")
                .add_column("id", "integer")
                .add_primary_key_constraint("wizard_pk", ["id"])
                .compile()
        },
        Clause::NamedPrimaryKey,
    );
    check_error(
        |db| {
            db.schema()
                .create_table("wizard")
                .temporary()
                .add_column("id", "integer")
                .compile()
        },
        Clause::TemporaryTable,
    );
    check(
        |db| {
            db.schema()
                .create_table("wizard")
                .add_column_with("id", "integer", |col| col.primary_key())
                .add_column("wand", "text")
                .modify_end(sql::raw("engine = MergeTree"))
                .compile()
        },
        r#"create table "wizard" ("id" integer primary key, "wand" text) engine = MergeTree"#,
        vec![],
    );
}
