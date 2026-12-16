//! `kiseri::migrations!` over a folder with one SQL and two Rust migrations, run by the Migrator
//! on an in-memory SQLite database.

#![cfg(feature = "driver")]

mod common;

use kiseri::introspection::DatabaseMetadataOptions;
use kiseri::migration::{MigrationError, Migrator};
use kiseri::{Error, Kiseri};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

use common::block_on;

fn database() -> Kiseri {
    Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory().unwrap()))
}

fn tables(db: &Kiseri) -> Vec<String> {
    let mut names: Vec<_> = block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
        with_internal_tables: true,
        ..Default::default()
    }))
    .unwrap()
    .into_iter()
    .map(|table| table.name)
    .collect();
    names.sort();
    names
}

#[test]
fn the_folder_becomes_migrations_in_version_order() {
    let migrations = kiseri::migrations!("tests/migrations");
    let summary: Vec<_> = migrations
        .iter()
        .map(|migration| (migration.name(), migration.has_down(), migration.uses_transaction()))
        .collect();
    assert_eq!(
        summary,
        [
            ("00000001_create_house_table", true, true),
            ("00000002_create_wizard_table", false, true),
            ("00000003_index_wizard_names", true, false),
        ]
    );
}

#[test]
fn the_checksum_is_the_hash_of_the_file_text() {
    let migrations = kiseri::migrations!("tests/migrations");
    let expected = |text: &str| {
        let migration = kiseri::migration::Migration::sql("00000001_x.sql", text);
        migration.checksum().to_owned()
    };
    // The same text through `Migration::sql` hashes the same as the embedded file does.
    assert_eq!(
        migrations[0].checksum(),
        expected(include_str!("migrations/00000001_create_house_table.sql"))
    );
    // A Rust file is hashed over its source text, which `Migration::rust` takes the same way.
    let rust = include_str!("migrations/00000002_create_wizard_table.rs");
    assert_eq!(migrations[1].checksum(), expected(rust));
    assert_eq!(migrations[1].checksum().len(), 64);
}

#[test]
fn the_embedded_migrations_run_up_and_roll_back() {
    let db = database();
    let migrator = Migrator::new(&db, kiseri::migrations!("tests/migrations"));
    let results = block_on(migrator.migrate_to_latest()).unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(tables(&db), ["house", "kiseri_migration", "wizard"]);

    let houses = block_on(db.select_from("house").select("name").execute()).unwrap();
    assert_eq!(houses.len(), 2);
    let wizard = block_on(db.select_from("wizard").select(["first_name", "house_id"]).execute()).unwrap();
    assert_eq!(wizard[0].get::<String>("first_name").unwrap(), "Luna");

    // The newest migration has a down and runs without a transaction; the one before it has no
    // down, so rolling back two steps fails before anything runs.
    let error = block_on(migrator.migrate_down(2)).unwrap_err();
    assert!(matches!(
        error,
        Error::Migration(ref inner) if matches!(&**inner, MigrationError::Irreversible { migration } if migration == "00000002_create_wizard_table")
    ));
    assert_eq!(block_on(migrator.migrate_down(1)).unwrap().len(), 1);
}

#[test]
fn a_second_run_finds_nothing_to_do() {
    let db = database();
    block_on(Migrator::new(&db, kiseri::migrations!("tests/migrations")).migrate_to_latest()).unwrap();
    let again = block_on(Migrator::new(&db, kiseri::migrations!("tests/migrations")).migrate_to_latest()).unwrap();
    assert!(again.is_empty());
}
