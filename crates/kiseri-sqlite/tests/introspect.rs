//! Kysely's `introspect.test.ts` for SQLite, over an in-memory database: the exact type names and
//! what SQLite calls an auto-incrementing key. What every driver shares runs in `conformance.rs`.

#![cfg(feature = "driver")]

mod common;

use kiseri::Kiseri;
use kiseri::introspection::{ColumnMetadata, DatabaseMetadataOptions, TableMetadata};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

use common::{block_on, run};

fn column(
    name: &str,
    data_type: &str,
    is_nullable: bool,
    is_auto_incrementing: bool,
    has_default: bool,
) -> ColumnMetadata {
    ColumnMetadata {
        name: name.to_owned(),
        data_type: data_type.to_owned(),
        data_type_schema: None,
        is_auto_incrementing,
        is_nullable,
        has_default_value: has_default,
        comment: None,
    }
}

fn table(name: &str, is_view: bool, columns: Vec<ColumnMetadata>) -> TableMetadata {
    TableMetadata {
        name: name.to_owned(),
        schema: None,
        is_view,
        is_foreign: false,
        columns,
    }
}

/// Wizards, owls, and brooms, with a view over the brooms.
fn castle() -> (SqliteDriver, Kiseri) {
    let driver = SqliteDriver::in_memory().unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver.clone()));
    block_on(async {
        db.schema()
            .create_table("wizard")
            .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
            .add_column("first_name", "varchar(255)")
            .add_column("middle_name", "varchar(255)")
            .add_column("last_name", "varchar(255)")
            .add_column_with("gender", "varchar(50)", |col| col.not_null())
            .add_column("marital_status", "varchar(50)")
            .add_column_with("children", "integer", |col| col.not_null().default_to(0))
            .execute()
            .await?;
        db.schema()
            .create_table("owl")
            .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
            .add_column_with("name", "varchar(255)", |col| col.not_null().unique())
            .add_column_with("owner_id", "integer", |col| col.not_null().references("wizard.id"))
            .add_column_with("species", "varchar(50)", |col| col.not_null())
            .execute()
            .await?;
        db.schema()
            .create_table("broom")
            .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
            .add_column_with("name", "varchar(255)", |col| col.not_null())
            .add_column_with("owl_id", "integer", |col| col.not_null())
            .add_column_with("price", "double precision", |col| col.not_null())
            .execute()
            .await?;
        run(&driver, &["create view broom_names as select name from broom"]).await
    })
    .unwrap();
    (driver, db)
}

#[test]
fn should_get_schema_names() {
    let (_driver, db) = castle();
    assert_eq!(block_on(db.introspection().get_schemas()).unwrap(), []);
}

#[test]
fn should_get_table_metadata() {
    let (_driver, db) = castle();
    let tables = block_on(db.introspection().get_tables()).unwrap();
    assert_eq!(
        tables,
        [
            table(
                "broom",
                false,
                vec![
                    column("id", "INTEGER", true, true, false),
                    column("name", "varchar(255)", false, false, false),
                    column("owl_id", "INTEGER", false, false, false),
                    column("price", "double precision", false, false, false),
                ]
            ),
            table("broom_names", true, vec![column("name", "varchar(255)", true, false, false)]),
            table(
                "owl",
                false,
                vec![
                    column("id", "INTEGER", true, true, false),
                    column("name", "varchar(255)", false, false, false),
                    column("owner_id", "INTEGER", false, false, false),
                    column("species", "varchar(50)", false, false, false),
                ]
            ),
            table(
                "wizard",
                false,
                vec![
                    column("id", "INTEGER", true, true, false),
                    column("first_name", "varchar(255)", true, false, false),
                    column("middle_name", "varchar(255)", true, false, false),
                    column("last_name", "varchar(255)", true, false, false),
                    column("gender", "varchar(50)", false, false, false),
                    column("marital_status", "varchar(50)", true, false, false),
                    column("children", "INTEGER", false, false, true),
                ]
            ),
        ]
    );
}

#[test]
fn should_detect_autoincrement_on_implicitly_auto_incrementing_columns() {
    let (_driver, db) = castle();
    block_on(
        db.schema()
            .create_table("implicit_increment_test")
            .add_column_with("id", "integer", |col| col.primary_key())
            .execute(),
    )
    .unwrap();
    let tables = block_on(db.introspection().get_tables()).unwrap();
    let test_table = tables
        .iter()
        .find(|table| table.name == "implicit_increment_test")
        .unwrap();
    assert_eq!(
        test_table,
        &table(
            "implicit_increment_test",
            false,
            vec![column("id", "INTEGER", true, true, false)]
        )
    );
}

#[test]
fn a_composite_or_non_integer_key_is_not_auto_incrementing() {
    let (driver, db) = castle();
    block_on(run(
        &driver,
        &[
            "create table house_point (house text, term integer, points integer, primary key (house, term))",
            "create table cup (name text primary key, year integer)",
            r#"create table "quoted cup" ("year" integer primary key autoincrement, name text)"#,
        ],
    ))
    .unwrap();
    let tables = block_on(db.introspection().get_tables()).unwrap();
    let auto = |name: &str| -> Vec<String> {
        tables
            .iter()
            .find(|table| table.name == name)
            .unwrap()
            .columns
            .iter()
            .filter(|column| column.is_auto_incrementing)
            .map(|column| column.name.clone())
            .collect()
    };
    assert!(auto("house_point").is_empty());
    assert!(auto("cup").is_empty());
    assert_eq!(auto("quoted cup"), ["year"]);
}

#[test]
fn sqlite_internal_tables_are_left_out_even_when_internal_tables_are_asked_for() {
    // `castle` has autoincrement keys, so `sqlite_sequence` exists.
    let (driver, db) = castle();
    block_on(run(&driver, &["create table sqliteer (id integer)"])).unwrap();
    let names = |options: DatabaseMetadataOptions| -> Vec<String> {
        block_on(db.introspection().get_tables_with(options))
            .unwrap()
            .into_iter()
            .map(|table| table.name)
            .collect()
    };
    let expected = ["broom", "broom_names", "owl", "sqliteer", "wizard"];
    assert_eq!(names(DatabaseMetadataOptions::default()), expected);
    assert_eq!(
        names(DatabaseMetadataOptions {
            with_internal_tables: true,
            ..Default::default()
        }),
        expected
    );
}

#[test]
fn turso_internal_tables_and_the_lock_table_are_left_out() {
    let (driver, db) = castle();
    block_on(run(
        &driver,
        &[
            "create table __turso_internal_change_log (id integer)",
            "create table my__turso_internal_log (id integer)",
            "create table kiseri_migration_lock (id integer primary key)",
        ],
    ))
    .unwrap();
    let names = |options: DatabaseMetadataOptions| -> Vec<String> {
        block_on(db.introspection().get_tables_with(options))
            .unwrap()
            .into_iter()
            .map(|table| table.name)
            .collect()
    };
    // The prefix is anchored: a table that only contains the words stays visible.
    assert_eq!(
        names(DatabaseMetadataOptions::default()),
        ["broom", "broom_names", "my__turso_internal_log", "owl", "wizard"]
    );
    // `with_internal_tables` lists the lock table; the engine's own `__turso_internal_` tables stay out,
    // as `sqlite_` ones do.
    assert_eq!(
        names(DatabaseMetadataOptions {
            with_internal_tables: true,
            ..Default::default()
        }),
        [
            "broom",
            "broom_names",
            "kiseri_migration_lock",
            "my__turso_internal_log",
            "owl",
            "wizard"
        ]
    );
    // A renamed migration table hides the lock table too.
    assert_eq!(
        names(DatabaseMetadataOptions {
            migration_table: Some("owl".to_owned()),
            ..Default::default()
        }),
        ["broom", "broom_names", "my__turso_internal_log", "wizard"]
    );
}

#[test]
fn a_dialect_without_a_driver_cannot_introspect() {
    let db = Kiseri::new(SqliteDialect::compile_only());
    assert!(matches!(
        block_on(db.introspection().get_tables()).unwrap_err(),
        kiseri::Error::NoDriver
    ));
}
