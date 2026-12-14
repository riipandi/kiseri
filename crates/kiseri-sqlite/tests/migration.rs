//! The Migrator on an in-memory SQLite database: Kysely's `migration.test.ts` cases, and the
//! rules of batches, per-migration transactions, checksums, and order.

#![cfg(feature = "driver")]

mod common;

use std::sync::{Arc, Mutex};

use kiseri::driver::BoxFuture;
use kiseri::introspection::DatabaseMetadataOptions;
use kiseri::migration::{
    Migration, MigrationDirection, MigrationError, MigrationInfo, MigrationResult, MigrationState, Migrator,
    read_sql_dir,
};
use kiseri::{Error, Kiseri, QueryCreator, Result};
use kiseri_sqlite::SqliteDriver;

use common::block_on;

fn database() -> (SqliteDriver, Kiseri) {
    let driver = SqliteDriver::in_memory().unwrap();
    let db = Kiseri::new(kiseri_sqlite::SqliteDialect::new(driver.clone()));
    (driver, db)
}

fn sql_file(file: &str, up: &str, down: &str) -> Migration {
    let down = if down.is_empty() {
        String::new()
    } else {
        format!("-- +kiseri Down\n{down}\n")
    };
    Migration::sql(file, &format!("-- +kiseri Up\n{up}\n{down}"))
}

fn house() -> Migration {
    sql_file(
        "000001_create_house_table.sql",
        "create table house (id integer primary key, name text not null);",
        "drop table house;",
    )
}

fn wizard() -> Migration {
    sql_file(
        "000002_create_wizard_table.sql",
        "create table wizard (id integer primary key, first_name text not null, house_id integer references house (id));",
        "drop table wizard;",
    )
}

fn owl() -> Migration {
    sql_file(
        "000003_create_owl_table.sql",
        "create table owl (id integer primary key, name text not null);",
        "drop table owl;",
    )
}

fn names(results: &[MigrationResult]) -> Vec<&str> {
    results.iter().map(|result| result.name.as_str()).collect()
}

fn tables(db: &Kiseri) -> Vec<String> {
    let tables = block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
        with_internal_tables: true,
    }))
    .unwrap();
    let mut names: Vec<_> = tables.into_iter().map(|table| table.name).collect();
    names.sort();
    names
}

/// The recorded migrations as `(name, batch)`, in the order they ran.
fn recorded(db: &Kiseri) -> Vec<(String, u32)> {
    block_on(
        db.select_from("kiseri_migration")
            .select(["name", "batch"])
            .order_by("version")
            .execute(),
    )
    .unwrap()
    .iter()
    .map(|row| (row.get("name").unwrap(), row.get("batch").unwrap()))
    .collect()
}

fn migration_error(result: Result<Vec<MigrationResult>>) -> MigrationError {
    match result {
        Err(Error::Migration(error)) => (*error).clone(),
        other => panic!("expected a migration error, got {other:?}"),
    }
}

#[test]
fn creates_the_migration_table_with_the_recorded_columns() {
    let (_driver, db) = database();
    block_on(Migrator::new(&db, [house()]).migrate_to_latest()).unwrap();
    let columns: Vec<_> = block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
        with_internal_tables: true,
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

#[test]
fn migrate_to_latest_runs_every_pending_migration_in_one_batch() {
    let (_driver, db) = database();
    let migrator = Migrator::new(&db, [owl(), house(), wizard()]);
    let results = block_on(migrator.migrate_to_latest()).unwrap();
    assert_eq!(
        names(&results),
        [
            "000001_create_house_table",
            "000002_create_wizard_table",
            "000003_create_owl_table"
        ]
    );
    assert!(
        results
            .iter()
            .all(|result| result.batch == 1 && result.direction == MigrationDirection::Up)
    );
    assert_eq!(tables(&db), ["house", "kiseri_migration", "owl", "wizard"]);
    assert_eq!(
        recorded(&db),
        [
            ("000001_create_house_table".to_owned(), 1),
            ("000002_create_wizard_table".to_owned(), 1),
            ("000003_create_owl_table".to_owned(), 1)
        ]
    );
    assert!(block_on(migrator.migrate_to_latest()).unwrap().is_empty());
}

#[test]
fn a_later_run_is_the_next_batch() {
    let (_driver, db) = database();
    block_on(Migrator::new(&db, [house()]).migrate_to_latest()).unwrap();
    let results = block_on(Migrator::new(&db, [house(), wizard(), owl()]).migrate_to_latest()).unwrap();
    assert_eq!(names(&results), ["000002_create_wizard_table", "000003_create_owl_table"]);
    assert!(results.iter().all(|result| result.batch == 2));
}

#[test]
fn migrate_up_applies_the_next_migration_as_its_own_batch() {
    let (_driver, db) = database();
    let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
    assert_eq!(names(&block_on(migrator.migrate_up()).unwrap()), ["000001_create_house_table"]);
    assert_eq!(names(&block_on(migrator.migrate_up()).unwrap()), ["000002_create_wizard_table"]);
    assert_eq!(
        recorded(&db),
        [
            ("000001_create_house_table".to_owned(), 1),
            ("000002_create_wizard_table".to_owned(), 2)
        ]
    );
}

#[test]
fn rollback_batch_undoes_exactly_the_last_batch() {
    let (_driver, db) = database();
    block_on(Migrator::new(&db, [house()]).migrate_to_latest()).unwrap();
    let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
    block_on(migrator.migrate_to_latest()).unwrap();

    let results = block_on(migrator.rollback_batch()).unwrap();
    assert_eq!(names(&results), ["000003_create_owl_table", "000002_create_wizard_table"]);
    assert!(
        results
            .iter()
            .all(|result| result.batch == 2 && result.direction == MigrationDirection::Down)
    );
    assert_eq!(tables(&db), ["house", "kiseri_migration"]);
    assert_eq!(recorded(&db), [("000001_create_house_table".to_owned(), 1)]);

    let results = block_on(migrator.rollback_batch()).unwrap();
    assert_eq!(names(&results), ["000001_create_house_table"]);
    assert!(block_on(migrator.rollback_batch()).unwrap().is_empty());
}

#[test]
fn migrate_down_undoes_the_last_steps_across_batches() {
    let (_driver, db) = database();
    let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
    block_on(migrator.migrate_up()).unwrap();
    block_on(migrator.migrate_to_latest()).unwrap();
    let results = block_on(migrator.migrate_down(2)).unwrap();
    assert_eq!(names(&results), ["000003_create_owl_table", "000002_create_wizard_table"]);
    assert_eq!(recorded(&db), [("000001_create_house_table".to_owned(), 1)]);
    assert!(block_on(migrator.migrate_down(0)).unwrap().is_empty());
    assert_eq!(block_on(migrator.migrate_down(10)).unwrap().len(), 1);
}

#[test]
fn migrate_to_goes_up_and_down_and_keeps_the_target() {
    let (_driver, db) = database();
    let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
    let results = block_on(migrator.migrate_to("000002_create_wizard_table")).unwrap();
    assert_eq!(names(&results), ["000001_create_house_table", "000002_create_wizard_table"]);
    assert_eq!(tables(&db), ["house", "kiseri_migration", "wizard"]);

    block_on(migrator.migrate_to_latest()).unwrap();
    let results = block_on(migrator.migrate_to("000001_create_house_table")).unwrap();
    assert_eq!(names(&results), ["000003_create_owl_table", "000002_create_wizard_table"]);
    assert_eq!(tables(&db), ["house", "kiseri_migration"]);

    let error = migration_error(block_on(migrator.migrate_to("000009_create_broom_table")));
    assert!(matches!(error, MigrationError::NotFound { name } if name == "000009_create_broom_table"));
}

#[test]
fn reset_undoes_every_migration() {
    let (_driver, db) = database();
    let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
    block_on(migrator.migrate_to_latest()).unwrap();
    let results = block_on(migrator.reset()).unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(tables(&db), ["kiseri_migration"]);
    assert!(recorded(&db).is_empty());
}

#[test]
fn a_failing_migration_leaves_no_row_and_no_ddl() {
    let (_driver, db) = database();
    let broken = sql_file(
        "000002_create_wizard_table.sql",
        "create table wizard (id integer primary key);\ninsert into spell (name) values ('Lumos');",
        "",
    );
    let migrator = Migrator::new(&db, [house(), broken, owl()]);
    let error = migration_error(block_on(migrator.migrate_to_latest()));
    let MigrationError::Failed {
        migration,
        direction,
        cause,
        completed,
    } = error
    else {
        panic!("expected Failed");
    };
    assert_eq!(migration, "000002_create_wizard_table");
    assert_eq!(direction, MigrationDirection::Up);
    assert!(matches!(*cause, Error::Database(_)));
    assert_eq!(names(&completed), ["000001_create_house_table"]);
    // The first statement's table was rolled back with the migration; the earlier one stays.
    assert_eq!(tables(&db), ["house", "kiseri_migration"]);
    assert_eq!(recorded(&db), [("000001_create_house_table".to_owned(), 1)]);
}

#[test]
fn no_transaction_keeps_the_statements_that_ran_before_a_failure() {
    let (_driver, db) = database();
    let broken = Migration::sql(
        "000001_create_wizard_table.sql",
        "-- +kiseri NO TRANSACTION\n-- +kiseri Up\ncreate table wizard (id integer primary key);\ninsert into spell (name) values ('Lumos');\n",
    );
    assert!(!broken.uses_transaction());
    migration_error(block_on(Migrator::new(&db, [broken]).migrate_to_latest()));
    assert_eq!(tables(&db), ["kiseri_migration", "wizard"]);
    assert!(recorded(&db).is_empty());
}

#[test]
fn a_down_that_fails_keeps_the_row_and_the_ddl() {
    let (_driver, db) = database();
    let broken = sql_file(
        "000001_create_house_table.sql",
        "create table house (id integer primary key);",
        "drop table house;\ndrop table owl;",
    );
    let migrator = Migrator::new(&db, [broken]);
    block_on(migrator.migrate_to_latest()).unwrap();
    let error = migration_error(block_on(migrator.reset()));
    assert!(matches!(
        error,
        MigrationError::Failed {
            direction: MigrationDirection::Down,
            ..
        }
    ));
    assert_eq!(tables(&db), ["house", "kiseri_migration"]);
    assert_eq!(recorded(&db).len(), 1);
}

#[test]
fn a_rollback_that_reaches_a_migration_without_down_fails_before_anything_runs() {
    let (_driver, db) = database();
    let forward_only = sql_file(
        "000002_create_wizard_table.sql",
        "create table wizard (id integer primary key);",
        "",
    );
    let migrator = Migrator::new(&db, [house(), forward_only, owl()]);
    block_on(migrator.migrate_to_latest()).unwrap();
    let error = migration_error(block_on(migrator.migrate_down(2)));
    assert!(matches!(error, MigrationError::Irreversible { migration } if migration == "000002_create_wizard_table"));
    assert_eq!(tables(&db), ["house", "kiseri_migration", "owl", "wizard"]);
    assert_eq!(recorded(&db).len(), 3);
    // The migration after it can still go.
    assert_eq!(block_on(migrator.migrate_down(1)).unwrap().len(), 1);
}

#[test]
fn a_changed_file_fails_unless_the_checksum_is_ignored() {
    let (_driver, db) = database();
    block_on(Migrator::new(&db, [house(), wizard()]).migrate_to_latest()).unwrap();
    let edited = sql_file(
        "000001_create_house_table.sql",
        "create table house (id integer primary key, name text not null, founder text);",
        "drop table house;",
    );
    let migrator = Migrator::new(&db, [edited, wizard(), owl()]);
    let error = migration_error(block_on(migrator.migrate_to_latest()));
    assert!(
        matches!(&error, MigrationError::ChecksumMismatch { migration, .. } if migration == "000001_create_house_table")
    );
    assert!(!tables(&db).contains(&"owl".to_owned()));

    let results = block_on(migrator.clone().ignore_checksum(true).migrate_to_latest()).unwrap();
    assert_eq!(names(&results), ["000003_create_owl_table"]);
}

#[test]
fn a_migration_below_the_latest_applied_one_fails_unless_unordered_is_allowed() {
    let (_driver, db) = database();
    block_on(Migrator::new(&db, [house(), owl()]).migrate_to_latest()).unwrap();
    let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
    let error = migration_error(block_on(migrator.migrate_to_latest()));
    assert!(matches!(&error, MigrationError::OutOfOrder { migration, latest }
        if migration == "000002_create_wizard_table" && latest == "000003_create_owl_table"));
    assert!(error.to_string().contains("000002_create_wizard_table"));
    assert!(!tables(&db).contains(&"wizard".to_owned()));

    let results = block_on(migrator.clone().allow_unordered(true).migrate_to_latest()).unwrap();
    assert_eq!(names(&results), ["000002_create_wizard_table"]);
    assert_eq!(results[0].batch, 2);
    // It rolls back with its batch, not by version.
    let results = block_on(migrator.clone().allow_unordered(true).rollback_batch()).unwrap();
    assert_eq!(names(&results), ["000002_create_wizard_table"]);
}

#[test]
fn an_applied_migration_without_a_file_fails() {
    let (_driver, db) = database();
    block_on(Migrator::new(&db, [house(), wizard()]).migrate_to_latest()).unwrap();
    let error = migration_error(block_on(Migrator::new(&db, [house(), owl()]).migrate_to_latest()));
    assert!(matches!(error, MigrationError::Missing { migration } if migration == "000002_create_wizard_table"));
    assert!(!tables(&db).contains(&"owl".to_owned()));

    // The last applied one missing counts too.
    let error = migration_error(block_on(Migrator::new(&db, [wizard()]).migrate_to_latest()));
    assert!(matches!(error, MigrationError::Missing { migration } if migration == "000001_create_house_table"));
}

#[test]
fn duplicate_versions_fail_before_the_database_is_touched() {
    let (_driver, db) = database();
    let twin = sql_file("000001_create_broom_table.sql", "create table broom (id integer);", "");
    let error = migration_error(block_on(Migrator::new(&db, [house(), twin]).migrate_to_latest()));
    assert!(matches!(error, MigrationError::DuplicateVersion { version: 1, .. }));
    assert!(tables(&db).is_empty());
}

#[test]
fn a_migration_that_did_not_parse_fails_the_run() {
    let (_driver, db) = database();
    let error = migration_error(block_on(
        Migrator::new(&db, [house(), Migration::sql("000002_broken.sql", "select 1;")]).migrate_to_latest(),
    ));
    assert!(matches!(error, MigrationError::Parse { file, .. } if file == "000002_broken.sql"));
    assert!(tables(&db).is_empty());
}

#[test]
fn status_lists_applied_pending_changed_and_missing() {
    let (_driver, db) = database();
    let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
    let before = block_on(migrator.status()).unwrap();
    assert!(
        before
            .iter()
            .all(|status| status.state == MigrationState::Pending && status.batch.is_none())
    );
    assert!(tables(&db).is_empty());

    block_on(migrator.migrate_up()).unwrap();
    block_on(Migrator::new(&db, [house(), wizard()]).migrate_to_latest()).unwrap();
    let edited = sql_file("000001_create_house_table.sql", "create table house (id integer);", "");
    let broom = sql_file("000004_create_broom_table.sql", "create table broom (id integer);", "");
    let statuses = block_on(Migrator::new(&db, [edited, owl(), broom]).status()).unwrap();
    let summary: Vec<_> = statuses
        .iter()
        .map(|status| (status.name.as_str(), status.state, status.batch))
        .collect();
    assert_eq!(
        summary,
        [
            ("000001_create_house_table", MigrationState::Changed, Some(1)),
            ("000002_create_wizard_table", MigrationState::Missing, Some(2)),
            ("000003_create_owl_table", MigrationState::Pending, None),
            ("000004_create_broom_table", MigrationState::Pending, None),
        ]
    );
    assert!(statuses[0].executed_at.as_deref().is_some_and(|at| at.len() == 19));
}

#[test]
fn hooks_fire_in_order_around_each_migration() {
    let (_driver, db) = database();
    let log = Arc::new(Mutex::new(Vec::new()));
    let (migrating, migrated, failed) = (Arc::clone(&log), Arc::clone(&log), Arc::clone(&log));
    let broken = sql_file(
        "000002_create_wizard_table.sql",
        "insert into spell (name) values ('Lumos');",
        "",
    );
    let migrator = Migrator::new(&db, [house(), broken, owl()])
        .on_migrating(move |info: &MigrationInfo| migrating.lock().unwrap().push(format!("migrating {}", info.name)))
        .on_migrated(move |result: &MigrationResult| migrated.lock().unwrap().push(format!("migrated {}", result.name)))
        .on_failed(move |info: &MigrationInfo, error: &Error| {
            assert!(matches!(error, Error::Database(_)));
            failed.lock().unwrap().push(format!("failed {}", info.name));
        });
    migration_error(block_on(migrator.migrate_to_latest()));
    assert_eq!(
        *log.lock().unwrap(),
        [
            "migrating 000001_create_house_table",
            "migrated 000001_create_house_table",
            "migrating 000002_create_wizard_table",
            "failed 000002_create_wizard_table",
        ]
    );
}

fn create_owl(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("owl")
            .add_column_with("id", "integer", |column| column.primary_key())
            .add_column("name", "text")
            .execute()
            .await?;
        db.insert_into("owl")
            .values([("name", "Hedwig".into())])
            .execute()
            .await?;
        Ok(())
    })
}

fn drop_owl(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move { db.schema().drop_table("owl").execute().await })
}

fn fail_after_create(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("broom")
            .add_column("id", "integer")
            .execute()
            .await?;
        db.insert_into("spell")
            .values([("name", "Lumos".into())])
            .execute()
            .await?;
        Ok(())
    })
}

#[test]
fn rust_migrations_run_up_and_down_on_the_migrators_connection() {
    let (_driver, db) = database();
    let migration = Migration::rust("000001_create_owl_table.rs", "pub async fn up() {}", create_owl).down(drop_owl);
    assert!(migration.has_down() && migration.uses_transaction());
    let migrator = Migrator::new(&db, [migration]);
    block_on(migrator.migrate_to_latest()).unwrap();
    let rows = block_on(db.select_from("owl").select("name").execute()).unwrap();
    assert_eq!(rows[0].get::<String>("name").unwrap(), "Hedwig");
    block_on(migrator.rollback_batch()).unwrap();
    assert_eq!(tables(&db), ["kiseri_migration"]);
}

#[test]
fn a_rust_migration_rolls_back_with_its_transaction_and_runs_outside_one_when_asked() {
    let (_driver, db) = database();
    let transactional = Migration::rust("000001_create_broom_table.rs", "fn up() {}", fail_after_create);
    migration_error(block_on(Migrator::new(&db, [transactional]).migrate_to_latest()));
    assert_eq!(tables(&db), ["kiseri_migration"]);

    let plain = Migration::rust("000001_create_broom_table.rs", "fn up() {}", fail_after_create).transaction(false);
    assert!(!plain.uses_transaction());
    migration_error(block_on(Migrator::new(&db, [plain]).migrate_to_latest()));
    assert_eq!(tables(&db), ["broom", "kiseri_migration"]);
}

#[test]
fn a_rust_migration_without_down_is_irreversible() {
    let (_driver, db) = database();
    let migrator = Migrator::new(&db, [Migration::rust("000001_create_owl_table.rs", "fn up() {}", create_owl)]);
    block_on(migrator.migrate_to_latest()).unwrap();
    let error = migration_error(block_on(migrator.reset()));
    assert!(matches!(error, MigrationError::Irreversible { .. }));
}

#[test]
fn the_migration_table_name_is_configurable() {
    let (_driver, db) = database();
    block_on(
        Migrator::new(&db, [house()])
            .table("hogwarts_migration")
            .migrate_to_latest(),
    )
    .unwrap();
    assert_eq!(tables(&db), ["hogwarts_migration", "house"]);
}

#[test]
fn migrations_read_from_a_folder_run() {
    let dir = std::env::temp_dir().join(format!("kiseri-sqlite-migration-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("000001_create_house_table.sql"),
        "-- +kiseri Up\ncreate table house (id integer primary key);\n-- +kiseri Down\ndrop table house;\n",
    )
    .unwrap();
    let migrations = read_sql_dir(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let (_driver, db) = database();
    block_on(Migrator::new(&db, migrations).migrate_to_latest()).unwrap();
    assert_eq!(tables(&db), ["house", "kiseri_migration"]);
}

#[test]
fn two_migrators_at_once_apply_each_migration_once() {
    let (_driver, db) = database();
    let outcomes: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let migrator = Migrator::new(&db, [house(), wizard(), owl()]);
                scope.spawn(move || block_on(migrator.migrate_to_latest()).unwrap().len())
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    assert_eq!(outcomes.iter().sum::<usize>(), 3);
    assert_eq!(recorded(&db).len(), 3);
}

#[test]
fn sqlite_rolls_ddl_back_with_the_transaction() {
    let (_driver, db) = database();
    let outcome: Result<()> = block_on(db.transaction(async |trx| {
        trx.schema()
            .create_table("broom")
            .add_column("id", "integer")
            .execute()
            .await?;
        Err(Error::NoResult)
    }));
    assert!(outcome.is_err());
    assert!(tables(&db).is_empty());
}
