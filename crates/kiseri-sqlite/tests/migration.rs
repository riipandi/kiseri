//! What the Migrator's table looks like on SQLite. The rest of the Migrator runs on every driver in
//! `conformance.rs`.

#![cfg(feature = "driver")]

mod common;

use kiseri::Kiseri;
use kiseri::introspection::DatabaseMetadataOptions;
use kiseri::migration::{Migration, Migrator};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

use common::block_on;

#[test]
fn creates_the_migration_table_with_the_recorded_columns() {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory().unwrap()));
    let migration = Migration::sql(
        "00000001_create_house_table.sql",
        "-- +kiseri-up\ncreate table house (id integer primary key, name text not null);\n",
    );
    block_on(Migrator::new(&db, [migration]).migrate_to_latest()).unwrap();
    let columns: Vec<_> = block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
        with_internal_tables: true,
        ..Default::default()
    }))
    .unwrap()
    .into_iter()
    .find(|table| table.name == "kiseri_migration")
    .unwrap()
    .columns
    .into_iter()
    .map(|column| (column.name, column.data_type.to_lowercase(), column.is_nullable))
    .collect();
    let expected = [
        ("name", "varchar(255)", true),
        ("version", "bigint", false),
        ("batch", "integer", false),
        ("checksum", "varchar(64)", false),
        ("executed_at", "timestamp", false),
        ("execution_time_ms", "integer", false),
    ];
    // SQLite reports a primary key column as nullable unless `not null` is written.
    assert_eq!(
        columns,
        expected
            .into_iter()
            .map(|(name, data_type, nullable)| (name.to_owned(), data_type.to_owned(), nullable))
            .collect::<Vec<_>>()
    );
}
