//! What the T-SQL hooks of `common::MssqlTestCompiler` write: offset and fetch, `output`, no
//! `recursive`, `delete .. from`, the merge terminator, the column types, and the `alter table`
//! forms, plus the clauses it refuses. Each case compiles on SQL Server's rules and compares the
//! SQL text and the parameters; the other dialects keep their own expectations in the builder
//! files.

#[macro_use]
mod common;

use common::{lines, mssql_db, refused};
use kiseri::dialect::Dialect;
use kiseri::query_compiler::Clause;
use kiseri::{CompiledQuery, Kiseri, Result};

fn check(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, sql: impl AsRef<str>, parameters: Vec<kiseri::Value>) {
    let compiled = build(&mssql_db()).expect("compiles");
    assert_eq!(compiled.sql, sql.as_ref());
    assert_eq!(compiled.parameters, parameters);
}

fn check_error(build: impl Fn(&Kiseri) -> Result<CompiledQuery>, clause: Clause) {
    match build(&mssql_db()) {
        Ok(query) => panic!("expected a refusal of {clause:?}, compiled {:?}", query.sql),
        Err(error) => assert!(refused(clause)(&error), "unexpected error {error:?}"),
    }
}

// pagination

#[test]
fn a_limit_with_an_order_by_writes_offset_zero_and_fetch() {
    check(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .order_by("first_name")
                .limit(2)
                .compile()
        },
        "select [first_name] from [wizard] order by [first_name] offset 0 rows fetch next @P1 rows only",
        params![2],
    );
}

#[test]
fn a_limit_without_an_order_by_gets_order_by_select_null() {
    check(
        |db| db.select_from("wizard").select("first_name").limit(2).compile(),
        "select [first_name] from [wizard] order by (select null) offset 0 rows fetch next @P1 rows only",
        params![2],
    );
}

#[test]
fn a_limit_and_an_offset_write_both() {
    check(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .order_by("id")
                .limit(2)
                .offset(1)
                .compile()
        },
        "select [first_name] from [wizard] order by [id] offset @P1 rows fetch next @P2 rows only",
        params![1, 2],
    );
}

#[test]
fn an_offset_without_a_limit_writes_no_fetch() {
    check(
        |db| db.select_from("wizard").select("first_name").offset(3).compile(),
        "select [first_name] from [wizard] order by (select null) offset @P1 rows",
        params![3],
    );
}

#[test]
fn a_query_without_a_limit_or_an_offset_gets_no_order_by() {
    check(
        |db| db.select_from("wizard").select("first_name").compile(),
        "select [first_name] from [wizard]",
        params![],
    );
}

#[test]
fn a_limit_in_a_subquery_and_after_a_union_pages_the_right_query() {
    check(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .union(db.select_from("witch").select("first_name"))
                .limit(5)
                .compile()
        },
        "select [first_name] from [wizard] union select [first_name] from [witch] order by 1 offset 0 rows fetch next @P1 rows only",
        params![5],
    );
    check(
        |db| {
            db.select_no_from(|eb| [eb.select_from("owl").select("name").limit(1).as_("owl_name")])
                .compile()
        },
        "select (select [name] from [owl] order by (select null) offset 0 rows fetch next @P1 rows only) as [owl_name]",
        params![1],
    );
}

// output

#[test]
fn an_insert_returning_is_an_output_before_the_values() {
    check(
        |db| {
            db.insert_into("wizard")
                .values(vec![("first_name", "Harry".into())])
                .returning(["id", "first_name"])
                .compile()
        },
        "insert into [wizard] ([first_name]) output inserted.[id], inserted.[first_name] values (@P1)",
        params!["Harry"],
    );
    check(
        |db| db.insert_into("wizard").default_values().returning_all().compile(),
        "insert into [wizard] output inserted.* default values",
        params![],
    );
    check(
        |db| {
            db.insert_into("alumnus")
                .columns(["first_name"])
                .expression(db.select_from("wizard").select("first_name"))
                .returning("id")
                .compile()
        },
        "insert into [alumnus] ([first_name]) output inserted.[id] select [first_name] from [wizard]",
        params![],
    );
}

#[test]
fn an_update_returning_is_an_output_before_from_and_where() {
    check(
        |db| {
            db.update_table("wizard")
                .set("last_name", "Potter")
                .and_where("house_id", "=", 1)
                .returning("first_name")
                .compile()
        },
        "update [wizard] set [last_name] = @P1 output inserted.[first_name] where [house_id] = @P2",
        params!["Potter", 1],
    );
    check(
        |db| {
            db.update_table("wizard")
                .set("last_name", "Potter")
                .from("house")
                .and_where_ref("house.id", "=", "wizard.house_id")
                .returning(["wizard.id"])
                .compile()
        },
        "update [wizard] set [last_name] = @P1 output inserted.[id] from [house] where [house].[id] = [wizard].[house_id]",
        params!["Potter"],
    );
}

#[test]
fn a_delete_returning_is_an_output_of_deleted_before_where() {
    check(
        |db| {
            db.delete_from("wizard")
                .and_where("id", "=", 1)
                .returning_all()
                .compile()
        },
        "delete from [wizard] output deleted.* where [id] = @P1",
        params![1],
    );
}

#[test]
fn an_aliased_output_keeps_its_alias() {
    check(
        |db| {
            db.insert_into("wizard")
                .values(vec![("first_name", "Harry".into())])
                .returning_expr(|eb| [eb.ref_("id").as_("wizard_id")])
                .compile()
        },
        "insert into [wizard] ([first_name]) output inserted.[id] as [wizard_id] values (@P1)",
        params!["Harry"],
    );
}

// with, delete, merge

#[test]
fn a_recursive_with_drops_the_keyword() {
    check(
        |db| {
            db.with_recursive(
                "ancestors(name, mentor)",
                db.select_from("mentor").select(["name", "mentor"]).union_all(
                    db.select_from("mentor")
                        .inner_join("ancestors", "mentor.name", "ancestors.mentor")
                        .select(["mentor.name", "mentor.mentor"]),
                ),
            )
            .select_from("ancestors")
            .select("name")
            .compile()
        },
        lines(&[
            "with [ancestors]([name], [mentor]) as (select [name], [mentor] from [mentor]",
            "union all select [mentor].[name], [mentor].[mentor] from [mentor]",
            "inner join [ancestors] on [mentor].[name] = [ancestors].[mentor]) select [name] from [ancestors]",
        ]),
        params![],
    );
}

#[test]
fn a_delete_using_writes_from() {
    check(
        |db| {
            db.delete_from("wizard")
                .using("spell")
                .and_where_ref("spell.wizard_id", "=", "wizard.id")
                .compile()
        },
        "delete from [wizard] from [spell] where [spell].[wizard_id] = [wizard].[id]",
        params![],
    );
    check(
        |db| {
            db.delete_from("wizard")
                .using("spell")
                .and_where_ref("spell.wizard_id", "=", "wizard.id")
                .returning("id")
                .compile()
        },
        "delete from [wizard] output deleted.[id] from [spell] where [spell].[wizard_id] = [wizard].[id]",
        params![],
    );
}

#[test]
fn a_merge_ends_with_a_semicolon_after_its_output() {
    check(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        "merge into [wizard] using [owl] on [owl].[wizard_id] = [wizard].[id] when matched then delete;",
        params![],
    );
    check(
        |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched()
                .then_delete()
                .returning("id")
                .compile()
        },
        "merge into [wizard] using [owl] on [owl].[wizard_id] = [wizard].[id] when matched then delete output inserted.[id];",
        params![],
    );
}

// types and DDL

#[test]
fn portable_column_types_map_to_t_sql_types() {
    check(
        |db| {
            db.schema()
                .create_table("wizard")
                .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
                .add_column("alive", "boolean")
                .add_column("token", "uuid")
                .add_column("bio", "text")
                .add_column("profile", "json")
                .add_column("born", "timestamp")
                .add_column("joined", "timestamptz")
                .add_column("name", "nvarchar(255)")
                .add_column("notes", "nvarchar(max)")
                .add_column("flag", "bit")
                .add_column("owl", "uniqueidentifier")
                .add_column("seen", "datetimeoffset(3)")
                .compile()
        },
        lines(&[
            "create table [wizard] ([id] integer primary key identity, [alive] bit, [token] uniqueidentifier,",
            "[bio] nvarchar(max), [profile] nvarchar(max), [born] datetime2, [joined] datetimeoffset, [name] nvarchar(255),",
            "[notes] nvarchar(max), [flag] bit, [owl] uniqueidentifier, [seen] datetimeoffset(3))",
        ]),
        params![],
    );
}

#[test]
fn a_cast_keeps_its_own_hook() {
    check(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.cast("id", "text").as_("a")])
                .compile()
        },
        "select cast([id] as nvarchar(max)) as [a] from [wizard]",
        params![],
    );
}

#[test]
fn an_alter_table_adds_columns_under_one_add() {
    check(
        |db| {
            db.schema()
                .alter_table("wizard")
                .add_column("patronus", "nvarchar(50)")
                .add_column("wand", "text")
                .compile()
        },
        "alter table [wizard] add [patronus] nvarchar(50), [wand] nvarchar(max)",
        params![],
    );
    check(
        |db| {
            db.schema()
                .alter_table("wizard")
                .add_column("patronus", "text")
                .compile()
        },
        "alter table [wizard] add [patronus] nvarchar(max)",
        params![],
    );
}

#[test]
fn an_alter_column_writes_no_type_keyword() {
    check(
        |db| {
            db.schema()
                .alter_table("wizard")
                .alter_column("wand", |col| col.set_data_type("nvarchar(100)"))
                .compile()
        },
        "alter table [wizard] alter column [wand] nvarchar(100)",
        params![],
    );
}

#[test]
fn a_drop_column_is_unchanged() {
    check(
        |db| db.schema().alter_table("wizard").drop_column("wand").compile(),
        "alter table [wizard] drop column [wand]",
        params![],
    );
}

// refusals

#[test]
fn create_table_if_not_exists_is_refused() {
    check_error(
        |db| {
            db.schema()
                .create_table("wizard")
                .if_not_exists()
                .add_column("id", "integer")
                .compile()
        },
        Clause::CreateTableIfNotExists,
    );
    check(
        |db| db.schema().create_table("wizard").add_column("id", "integer").compile(),
        "create table [wizard] ([id] integer)",
        params![],
    );
}

#[test]
fn the_forms_t_sql_lacks_are_refused() {
    check_error(
        |db| {
            db.insert_into("wizard")
                .values(vec![("id", 1.into())])
                .on_conflict(|oc| oc.column("id").do_nothing())
                .compile()
        },
        Clause::OnConflict,
    );
    check_error(
        |db| {
            db.insert_into("wizard")
                .values(vec![("id", 1.into())])
                .ignore()
                .compile()
        },
        Clause::InsertIgnore,
    );
    check_error(
        |db| db.select_from("wizard").select_all().for_update().compile(),
        Clause::RowLock,
    );
}

// the adapter

#[test]
fn the_adapters_default_savepoint_statements_are_the_standard_ones() {
    use kiseri::dialect::SavepointCommand;
    use kiseri_postgres::PostgresDialect;
    let adapter = PostgresDialect::compile_only().create_adapter();
    assert!(adapter.supports_create_if_not_exists());
    assert_eq!(adapter.savepoint_statements(SavepointCommand::Create), ["savepoint "]);
    assert_eq!(adapter.savepoint_statements(SavepointCommand::RollbackTo), ["rollback to "]);
    assert_eq!(adapter.savepoint_statements(SavepointCommand::Release), ["release "]);
}

#[test]
fn a_limited_set_operation_or_distinct_select_without_an_order_by_orders_by_its_first_column() {
    check(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .intersect(db.select_from("witch").select("first_name"))
                .limit(5)
                .compile()
        },
        "select [first_name] from [wizard] intersect select [first_name] from [witch] order by 1 offset 0 rows fetch next @P1 rows only",
        params![5],
    );
    check(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .except(db.select_from("witch").select("first_name"))
                .offset(2)
                .compile()
        },
        "select [first_name] from [wizard] except select [first_name] from [witch] order by 1 offset @P1 rows",
        params![2],
    );
    check(
        |db| {
            db.select_from("wizard")
                .select("house_id")
                .distinct()
                .limit(3)
                .compile()
        },
        "select distinct [house_id] from [wizard] order by 1 offset 0 rows fetch next @P1 rows only",
        params![3],
    );
    check(
        |db| {
            db.select_from("wizard")
                .select("house_id")
                .distinct()
                .order_by("house_id")
                .limit(3)
                .compile()
        },
        "select distinct [house_id] from [wizard] order by [house_id] offset 0 rows fetch next @P1 rows only",
        params![3],
    );
    check(
        |db| {
            db.select_from("wizard")
                .select("first_name")
                .union(db.select_from("witch").select("first_name"))
                .order_by("first_name")
                .limit(3)
                .compile()
        },
        "select [first_name] from [wizard] union select [first_name] from [witch] order by [first_name] offset 0 rows fetch next @P1 rows only",
        params![3],
    );
}
