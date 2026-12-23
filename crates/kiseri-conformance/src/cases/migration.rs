//! The `Migrator`: batches, rollback forms, failures, checksums, order, status, hooks, Rust
//! migrations, two migrators at once, and seeds. The migrations make `owl`, `broom`, and `cauldron`,
//! and the seed cases make `portrait`, which the seed does not have.

#![allow(missing_docs)]

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::Poll;

use kiseri::driver::BoxFuture;
use kiseri::introspection::DatabaseMetadataOptions;
use kiseri::migration::{
    Migration, MigrationDirection, MigrationError, MigrationInfo, MigrationResult, MigrationState, Migrator, Seed,
    read_sql_dir,
};
use kiseri::{Error, QueryCreator, Result};

use super::{table_names, tables_of};
use crate::Fixture;

fn sql_file(file: &str, up: &str, down: &str) -> Migration {
    let down = if down.is_empty() {
        String::new()
    } else {
        format!("-- +kiseri-down\n{down}\n")
    };
    Migration::sql(file, &format!("-- +kiseri-up\n{up}\n{down}"))
}

fn owl(f: &Fixture) -> Migration {
    sql_file(
        "00000001_create_owl_table.sql",
        &format!(
            "create table owl (id integer primary key, name {} not null);",
            f.profile.text_type
        ),
        "drop table owl;",
    )
}

fn broom(f: &Fixture) -> Migration {
    sql_file(
        "00000002_create_broom_table.sql",
        &format!(
            "create table broom (id integer primary key, name {} not null, owl_id integer{});",
            f.profile.text_type,
            if f.profile.enforced_keys {
                " references owl (id)"
            } else {
                ""
            }
        ),
        "drop table broom;",
    )
}

fn cauldron(f: &Fixture) -> Migration {
    sql_file(
        "00000003_create_cauldron_table.sql",
        &format!(
            "create table cauldron (id integer primary key, name {} not null);",
            f.profile.text_type
        ),
        "drop table cauldron;",
    )
}

fn names(results: &[MigrationResult]) -> Vec<&str> {
    results.iter().map(|result| result.name.as_str()).collect()
}

/// The recorded migrations as `(name, batch)`, in the order they ran.
async fn recorded(f: &Fixture) -> Vec<(String, u32)> {
    f.db.select_from("kiseri_migration")
        .select(["name", "batch"])
        .order_by("version")
        .execute()
        .await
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

fn applied(list: &[(&str, u32)]) -> Vec<(String, u32)> {
    list.iter().map(|(name, batch)| ((*name).to_owned(), *batch)).collect()
}

/// Polls both futures on the current task until each is done.
async fn join2<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
    let (mut a, mut b) = (pin!(a), pin!(b));
    let (mut done_a, mut done_b) = (None, None);
    poll_fn(|cx| {
        if done_a.is_none()
            && let Poll::Ready(value) = a.as_mut().poll(cx)
        {
            done_a = Some(value);
        }
        if done_b.is_none()
            && let Poll::Ready(value) = b.as_mut().poll(cx)
        {
            done_b = Some(value);
        }
        if done_a.is_some() && done_b.is_some() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    (done_a.unwrap(), done_b.unwrap())
}

pub async fn the_migration_table_has_the_recorded_columns(f: &Fixture) {
    Migrator::new(&f.db, [owl(f)]).migrate_to_latest().await.unwrap();
    let options = DatabaseMetadataOptions {
        with_internal_tables: true,
        ..Default::default()
    };
    let table = tables_of(f, options)
        .await
        .into_iter()
        .find(|table| table.name == "kiseri_migration")
        .unwrap();
    let names: Vec<_> = table.columns.iter().map(|col| col.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "name",
            "version",
            "batch",
            "checksum",
            "executed_at",
            "execution_time_ms"
        ]
    );
    // The key column's nullability reads differently between databases; the rest are `not null`.
    assert!(table.columns[1..].iter().all(|col| !col.is_nullable));
}

pub async fn migrate_to_latest_runs_every_pending_migration_in_one_batch(f: &Fixture) {
    let migrator = Migrator::new(&f.db, [cauldron(f), owl(f), broom(f)]);
    let results = migrator.migrate_to_latest().await.unwrap();
    assert_eq!(
        names(&results),
        [
            "00000001_create_owl_table",
            "00000002_create_broom_table",
            "00000003_create_cauldron_table"
        ]
    );
    assert!(
        results
            .iter()
            .all(|result| result.batch == 1 && result.direction == MigrationDirection::Up)
    );
    assert_eq!(table_names(f).await, ["broom", "cauldron", "kiseri_migration", "owl"]);
    assert_eq!(
        recorded(f).await,
        applied(&[
            ("00000001_create_owl_table", 1),
            ("00000002_create_broom_table", 1),
            ("00000003_create_cauldron_table", 1)
        ])
    );

    let rows =
        f.db.select_from("kiseri_migration")
            .select(["version", "checksum", "execution_time_ms"])
            .order_by("version")
            .execute()
            .await
            .unwrap();
    assert_eq!(rows[1].get::<i64>("version").unwrap(), 2);
    assert_eq!(rows[1].get::<String>("checksum").unwrap(), broom(f).checksum());
    assert!(rows[1].get::<i64>("execution_time_ms").unwrap() >= 0);

    assert!(migrator.migrate_to_latest().await.unwrap().is_empty());
}

pub async fn a_later_run_is_the_next_batch(f: &Fixture) {
    Migrator::new(&f.db, [owl(f)]).migrate_to_latest().await.unwrap();
    let results = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)])
        .migrate_to_latest()
        .await
        .unwrap();
    assert_eq!(
        names(&results),
        ["00000002_create_broom_table", "00000003_create_cauldron_table"]
    );
    assert!(results.iter().all(|result| result.batch == 2));
}

pub async fn migrate_up_applies_the_next_migration_as_its_own_batch(f: &Fixture) {
    let migrator = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    assert_eq!(names(&migrator.migrate_up().await.unwrap()), ["00000001_create_owl_table"]);
    assert_eq!(names(&migrator.migrate_up().await.unwrap()), ["00000002_create_broom_table"]);
    assert_eq!(
        recorded(f).await,
        applied(&[("00000001_create_owl_table", 1), ("00000002_create_broom_table", 2)])
    );
}

pub async fn rollback_batch_undoes_exactly_the_last_batch(f: &Fixture) {
    Migrator::new(&f.db, [owl(f)]).migrate_to_latest().await.unwrap();
    let migrator = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    migrator.migrate_to_latest().await.unwrap();

    let results = migrator.rollback_batch().await.unwrap();
    assert_eq!(
        names(&results),
        ["00000003_create_cauldron_table", "00000002_create_broom_table"]
    );
    assert!(
        results
            .iter()
            .all(|result| result.batch == 2 && result.direction == MigrationDirection::Down)
    );
    assert_eq!(table_names(f).await, ["kiseri_migration", "owl"]);
    assert_eq!(recorded(f).await, applied(&[("00000001_create_owl_table", 1)]));

    let results = migrator.rollback_batch().await.unwrap();
    assert_eq!(names(&results), ["00000001_create_owl_table"]);
    assert!(migrator.rollback_batch().await.unwrap().is_empty());
}

pub async fn migrate_down_undoes_the_last_steps_across_batches(f: &Fixture) {
    let migrator = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    migrator.migrate_up().await.unwrap();
    migrator.migrate_to_latest().await.unwrap();
    let results = migrator.migrate_down(2).await.unwrap();
    assert_eq!(
        names(&results),
        ["00000003_create_cauldron_table", "00000002_create_broom_table"]
    );
    assert_eq!(recorded(f).await, applied(&[("00000001_create_owl_table", 1)]));
    assert!(migrator.migrate_down(0).await.unwrap().is_empty());
    assert_eq!(migrator.migrate_down(10).await.unwrap().len(), 1);
}

pub async fn migrate_to_goes_up_and_down_and_keeps_the_target(f: &Fixture) {
    let migrator = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    let results = migrator.migrate_to("00000002_create_broom_table").await.unwrap();
    assert_eq!(names(&results), ["00000001_create_owl_table", "00000002_create_broom_table"]);
    assert_eq!(table_names(f).await, ["broom", "kiseri_migration", "owl"]);

    migrator.migrate_to_latest().await.unwrap();
    let results = migrator.migrate_to("00000001_create_owl_table").await.unwrap();
    assert_eq!(
        names(&results),
        ["00000003_create_cauldron_table", "00000002_create_broom_table"]
    );
    assert_eq!(table_names(f).await, ["kiseri_migration", "owl"]);

    let error = migration_error(migrator.migrate_to("00000009_create_wand_table").await);
    assert!(matches!(error, MigrationError::NotFound { name } if name == "00000009_create_wand_table"));
}

pub async fn reset_undoes_every_migration(f: &Fixture) {
    let migrator = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    migrator.migrate_to_latest().await.unwrap();
    assert_eq!(migrator.reset().await.unwrap().len(), 3);
    assert_eq!(table_names(f).await, ["kiseri_migration"]);
    assert!(recorded(f).await.is_empty());
}

pub async fn a_failing_migration_leaves_no_row_and_no_ddl(f: &Fixture) {
    let broken = sql_file(
        "00000002_create_broom_table.sql",
        "create table broom (id integer primary key);\ninsert into spell_book (name) values ('Lumos');",
        "",
    );
    let migrator = Migrator::new(&f.db, [owl(f), broken, cauldron(f)]);
    let MigrationError::Failed {
        migration,
        direction,
        cause,
        completed,
    } = migration_error(migrator.migrate_to_latest().await)
    else {
        panic!("expected Failed");
    };
    assert_eq!(migration, "00000002_create_broom_table");
    assert_eq!(direction, MigrationDirection::Up);
    assert!(matches!(*cause, Error::Database(_)));
    assert_eq!(names(&completed), ["00000001_create_owl_table"]);
    // The first statement's table was rolled back with the migration; the earlier one stays. Without
    // transactional DDL the table is already committed, and only the row is missing.
    if f.profile.transactional_ddl {
        assert_eq!(table_names(f).await, ["kiseri_migration", "owl"]);
    } else {
        assert_eq!(table_names(f).await, ["broom", "kiseri_migration", "owl"]);
    }
    assert_eq!(recorded(f).await, applied(&[("00000001_create_owl_table", 1)]));
}

pub async fn no_transaction_keeps_the_statements_that_ran_before_a_failure(f: &Fixture) {
    let broken = Migration::sql(
        "00000001_create_broom_table.sql",
        "-- +kiseri-no-transaction\n-- +kiseri-up\ncreate table broom (id integer primary key);\ninsert into spell_book (name) values ('Lumos');\n",
    );
    assert!(!broken.uses_transaction());
    migration_error(Migrator::new(&f.db, [broken]).migrate_to_latest().await);
    assert_eq!(table_names(f).await, ["broom", "kiseri_migration"]);
    assert!(recorded(f).await.is_empty());
}

pub async fn a_down_that_fails_keeps_the_row_and_the_ddl(f: &Fixture) {
    let broken = sql_file(
        "00000001_create_owl_table.sql",
        "create table owl (id integer primary key);",
        "drop table owl;\ndrop table cauldron;",
    );
    let migrator = Migrator::new(&f.db, [broken]);
    migrator.migrate_to_latest().await.unwrap();
    let error = migration_error(migrator.reset().await);
    assert!(matches!(
        error,
        MigrationError::Failed {
            direction: MigrationDirection::Down,
            ..
        }
    ));
    // Without transactional DDL the first `drop table` committed before the second failed.
    if f.profile.transactional_ddl {
        assert_eq!(table_names(f).await, ["kiseri_migration", "owl"]);
    } else {
        assert_eq!(table_names(f).await, ["kiseri_migration"]);
    }
    assert_eq!(recorded(f).await.len(), 1);
}

pub async fn a_rollback_that_reaches_a_migration_without_down_fails_before_anything_runs(f: &Fixture) {
    let forward_only = sql_file(
        "00000002_create_broom_table.sql",
        "create table broom (id integer primary key);",
        "",
    );
    let migrator = Migrator::new(&f.db, [owl(f), forward_only, cauldron(f)]);
    migrator.migrate_to_latest().await.unwrap();
    let error = migration_error(migrator.migrate_down(2).await);
    assert!(matches!(error, MigrationError::Irreversible { migration } if migration == "00000002_create_broom_table"));
    assert_eq!(table_names(f).await, ["broom", "cauldron", "kiseri_migration", "owl"]);
    assert_eq!(recorded(f).await.len(), 3);
    // The migration after it can still go.
    assert_eq!(migrator.migrate_down(1).await.unwrap().len(), 1);
}

pub async fn a_changed_file_fails_unless_the_checksum_is_ignored(f: &Fixture) {
    Migrator::new(&f.db, [owl(f), broom(f)])
        .migrate_to_latest()
        .await
        .unwrap();
    let edited = sql_file(
        "00000001_create_owl_table.sql",
        &format!(
            "create table owl (id integer primary key, name {0} not null, species {0});",
            f.profile.text_type
        ),
        "drop table owl;",
    );
    let migrator = Migrator::new(&f.db, [edited, broom(f), cauldron(f)]);
    let error = migration_error(migrator.migrate_to_latest().await);
    assert!(
        matches!(&error, MigrationError::ChecksumMismatch { migration, .. } if migration == "00000001_create_owl_table")
    );
    assert!(!table_names(f).await.contains(&"cauldron".to_owned()));

    let results = migrator
        .clone()
        .ignore_checksum(true)
        .migrate_to_latest()
        .await
        .unwrap();
    assert_eq!(names(&results), ["00000003_create_cauldron_table"]);
}

pub async fn a_migration_below_the_latest_applied_one_fails_unless_unordered_is_allowed(f: &Fixture) {
    Migrator::new(&f.db, [owl(f), cauldron(f)])
        .migrate_to_latest()
        .await
        .unwrap();
    let migrator = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    let error = migration_error(migrator.migrate_to_latest().await);
    assert!(matches!(&error, MigrationError::OutOfOrder { migration, latest }
        if migration == "00000002_create_broom_table" && latest == "00000003_create_cauldron_table"));
    assert!(error.to_string().contains("00000002_create_broom_table"));
    assert!(!table_names(f).await.contains(&"broom".to_owned()));

    let unordered = migrator.clone().allow_unordered(true);
    let results = unordered.migrate_to_latest().await.unwrap();
    assert_eq!(names(&results), ["00000002_create_broom_table"]);
    assert_eq!(results[0].batch, 2);
    // It rolls back with its batch, not by version.
    let results = unordered.rollback_batch().await.unwrap();
    assert_eq!(names(&results), ["00000002_create_broom_table"]);
}

pub async fn an_applied_migration_without_a_file_fails(f: &Fixture) {
    Migrator::new(&f.db, [owl(f), broom(f)])
        .migrate_to_latest()
        .await
        .unwrap();
    let error = migration_error(Migrator::new(&f.db, [owl(f), cauldron(f)]).migrate_to_latest().await);
    assert!(matches!(error, MigrationError::Missing { migration } if migration == "00000002_create_broom_table"));
    assert!(!table_names(f).await.contains(&"cauldron".to_owned()));

    // The last applied one missing counts too.
    let error = migration_error(Migrator::new(&f.db, [broom(f)]).migrate_to_latest().await);
    assert!(matches!(error, MigrationError::Missing { migration } if migration == "00000001_create_owl_table"));
}

pub async fn duplicate_versions_fail_before_the_database_is_touched(f: &Fixture) {
    let twin = sql_file("00000001_create_wand_table.sql", "create table wand (id integer);", "");
    let error = migration_error(Migrator::new(&f.db, [owl(f), twin]).migrate_to_latest().await);
    assert!(matches!(error, MigrationError::DuplicateVersion { version: 1, .. }));
    assert!(table_names(f).await.is_empty());
}

pub async fn a_migration_that_did_not_parse_fails_the_run(f: &Fixture) {
    let error = migration_error(
        Migrator::new(&f.db, [owl(f), Migration::sql("00000002_broken.sql", "select 1;")])
            .migrate_to_latest()
            .await,
    );
    assert!(matches!(error, MigrationError::Parse { file, .. } if file == "00000002_broken.sql"));
    assert!(table_names(f).await.is_empty());
}

pub async fn status_lists_applied_pending_changed_and_missing(f: &Fixture) {
    let migrator = Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    let before = migrator.status().await.unwrap();
    assert!(
        before
            .iter()
            .all(|status| status.state == MigrationState::Pending && status.batch.is_none())
    );
    // Reading the status does not create the migration table.
    assert!(table_names(f).await.is_empty());

    migrator.migrate_up().await.unwrap();
    Migrator::new(&f.db, [owl(f), broom(f)])
        .migrate_to_latest()
        .await
        .unwrap();
    let edited = sql_file("00000001_create_owl_table.sql", "create table owl (id integer);", "");
    let wand = sql_file("00000004_create_wand_table.sql", "create table wand (id integer);", "");
    let statuses = Migrator::new(&f.db, [edited, cauldron(f), wand])
        .status()
        .await
        .unwrap();
    let summary: Vec<_> = statuses
        .iter()
        .map(|status| (status.name.as_str(), status.state, status.batch))
        .collect();
    assert_eq!(
        summary,
        [
            ("00000001_create_owl_table", MigrationState::Changed, Some(1)),
            ("00000002_create_broom_table", MigrationState::Missing, Some(2)),
            ("00000003_create_cauldron_table", MigrationState::Pending, None),
            ("00000004_create_wand_table", MigrationState::Pending, None),
        ]
    );
    assert!(statuses[0].executed_at.as_deref().is_some_and(|at| at.len() >= 19));
}

pub async fn hooks_fire_in_order_around_each_migration(f: &Fixture) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let (migrating, migrated, failed) = (Arc::clone(&log), Arc::clone(&log), Arc::clone(&log));
    let broken = sql_file(
        "00000002_create_broom_table.sql",
        "insert into spell_book (name) values ('Lumos');",
        "",
    );
    let migrator = Migrator::new(&f.db, [owl(f), broken, cauldron(f)])
        .on_migrating(move |info: &MigrationInfo| migrating.lock().unwrap().push(format!("migrating {}", info.name)))
        .on_migrated(move |result: &MigrationResult| migrated.lock().unwrap().push(format!("migrated {}", result.name)))
        .on_failed(move |info: &MigrationInfo, error: &Error| {
            assert!(matches!(error, Error::Database(_)));
            failed.lock().unwrap().push(format!("failed {}", info.name));
        });
    migration_error(migrator.migrate_to_latest().await);
    assert_eq!(
        *log.lock().unwrap(),
        [
            "migrating 00000001_create_owl_table",
            "migrated 00000001_create_owl_table",
            "migrating 00000002_create_broom_table",
            "failed 00000002_create_broom_table",
        ]
    );
}

fn create_owl(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("owl")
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

/// Creates `broom`, then fails on a table that does not exist.
fn fail_after_create(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("broom")
            .add_column("id", "integer")
            .execute()
            .await?;
        db.insert_into("spell_book")
            .values([("name", "Lumos".into())])
            .execute()
            .await?;
        Ok(())
    })
}

pub async fn rust_migrations_run_up_and_down_on_the_migrators_connection(f: &Fixture) {
    let migration = Migration::rust("00000001_create_owl_table.rs", "pub async fn up() {}", create_owl).down(drop_owl);
    assert!(migration.has_down() && migration.uses_transaction());
    let migrator = Migrator::new(&f.db, [migration]);
    migrator.migrate_to_latest().await.unwrap();
    let rows = f.db.select_from("owl").select("name").execute().await.unwrap();
    assert_eq!(rows[0].get::<String>("name").unwrap(), "Hedwig");
    migrator.rollback_batch().await.unwrap();
    assert_eq!(table_names(f).await, ["kiseri_migration"]);
}

pub async fn a_rust_migration_rolls_back_with_its_transaction_and_runs_outside_one_when_asked(f: &Fixture) {
    let transactional = Migration::rust("00000001_create_broom_table.rs", "fn up() {}", fail_after_create);
    migration_error(Migrator::new(&f.db, [transactional]).migrate_to_latest().await);
    if f.profile.transactional_ddl {
        assert_eq!(table_names(f).await, ["kiseri_migration"]);
    } else {
        // The `create table` committed as it ran, whatever the migration's transaction.
        assert_eq!(table_names(f).await, ["broom", "kiseri_migration"]);
        f.db.schema().drop_table("broom").execute().await.unwrap();
    }

    let plain = Migration::rust("00000001_create_broom_table.rs", "fn up() {}", fail_after_create).transaction(false);
    assert!(!plain.uses_transaction());
    migration_error(Migrator::new(&f.db, [plain]).migrate_to_latest().await);
    assert_eq!(table_names(f).await, ["broom", "kiseri_migration"]);
}

pub async fn a_rust_migration_without_down_is_irreversible(f: &Fixture) {
    let migrator = Migrator::new(
        &f.db,
        [Migration::rust(
            "00000001_create_owl_table.rs",
            "fn up() {}",
            create_owl,
        )],
    );
    migrator.migrate_to_latest().await.unwrap();
    let error = migration_error(migrator.reset().await);
    assert!(matches!(error, MigrationError::Irreversible { .. }));
}

pub async fn the_migration_table_name_is_configurable(f: &Fixture) {
    Migrator::new(&f.db, [owl(f)])
        .table("hogwarts_migration")
        .migrate_to_latest()
        .await
        .unwrap();
    assert_eq!(table_names(f).await, ["hogwarts_migration", "owl"]);
}

pub async fn migrations_read_from_a_folder_run(f: &Fixture) {
    let dir = std::env::temp_dir().join(format!("kiseri-conformance-migration-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("00000001_create_owl_table.sql"),
        "-- +kiseri-up\ncreate table owl (id integer primary key);\n-- +kiseri-down\ndrop table owl;\n",
    )
    .unwrap();
    let migrations = read_sql_dir(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    Migrator::new(&f.db, migrations).migrate_to_latest().await.unwrap();
    assert_eq!(table_names(f).await, ["kiseri_migration", "owl"]);
}

pub async fn two_migrators_at_once_apply_each_migration_once(f: &Fixture) {
    let make = || Migrator::new(&f.db, [owl(f), broom(f), cauldron(f)]);
    let (first, second) = (make(), make());
    let (a, b) = join2(first.migrate_to_latest(), second.migrate_to_latest()).await;
    if f.profile.migration_lock {
        let (a, b) = (a.unwrap(), b.unwrap());
        assert_eq!(a.len() + b.len(), 3, "each migration ran once: {a:?} {b:?}");
        assert_eq!(recorded(f).await.len(), 3);
    } else {
        // Without a lock the run that comes second may fail on a table the first made.
        assert!(a.is_ok() || b.is_ok(), "neither migrator finished: {a:?} {b:?}");
        let recorded = recorded(f).await;
        let names: std::collections::BTreeSet<_> = recorded.iter().map(|(name, _)| name).collect();
        assert_eq!(names.len(), recorded.len(), "a migration was recorded twice: {recorded:?}");
    }
}

async fn create_portrait(f: &Fixture) {
    f.db.schema()
        .create_table("portrait")
        .add_column_with("id", "integer", |col| col.primary_key())
        .add_column_with("name", "text", |col| col.not_null())
        .execute()
        .await
        .unwrap();
}

async fn portraits(f: &Fixture) -> Vec<String> {
    let rows =
        f.db.select_from("portrait")
            .select("name")
            .order_by("id")
            .execute()
            .await
            .unwrap();
    rows.iter().map(|row| row.get::<String>("name").unwrap()).collect()
}

fn paint_the_fat_lady(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.insert_into("portrait")
            .values([("id", 3.into()), ("name", "The Fat Lady".into())])
            .execute()
            .await
            .map(drop)
    })
}

/// Inserts a portrait and then fails on a table that does not exist.
fn paint_then_fail(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.insert_into("portrait")
            .values([("id", 4.into()), ("name", "Sir Cadogan".into())])
            .execute()
            .await?;
        db.select_from("azkaban").select_all().execute().await.map(drop)
    })
}

pub async fn sql_and_rust_seeds_commit_their_rows(f: &Fixture) {
    create_portrait(f).await;
    let sql = Seed::sql(
        "paint_portraits.sql",
        "insert into portrait (id, name) values (1, 'Violet');\ninsert into portrait (id, name) values (2, 'Nearly Headless Nick');\n",
    );
    sql.validate().unwrap();
    if !f.profile.transactions {
        super::assert_refused(sql.run(&f.db).await);
        super::assert_refused(Seed::rust("paint_the_fat_lady.rs", paint_the_fat_lady).run(&f.db).await);
        assert!(portraits(f).await.is_empty());
        return;
    }
    sql.run(&f.db).await.unwrap();
    Seed::rust("paint_the_fat_lady.rs", paint_the_fat_lady)
        .run(&f.db)
        .await
        .unwrap();
    assert_eq!(portraits(f).await, ["Violet", "Nearly Headless Nick", "The Fat Lady"]);
}

pub async fn a_failing_seed_rolls_back_all_of_its_changes(f: &Fixture) {
    if super::refuses_transactions(f).await {
        return;
    }
    create_portrait(f).await;
    Seed::rust("paint_the_fat_lady.rs", paint_the_fat_lady)
        .run(&f.db)
        .await
        .unwrap();

    let sql = Seed::sql(
        "paint_portraits.sql",
        "insert into portrait (id, name) values (1, 'Violet');\ninsert into portrait (id, name, nope) values (2, 'Nick', 1);\n",
    );
    assert!(matches!(sql.run(&f.db).await, Err(Error::Database(_))));
    assert!(matches!(
        Seed::rust("paint_then_fail.rs", paint_then_fail).run(&f.db).await,
        Err(Error::Database(_))
    ));
    // Neither seed left a row, and the connection is free for the next query.
    assert_eq!(portraits(f).await, ["The Fat Lady"]);

    let broken = Seed::sql("broken.sql", "insert into portrait (id, name) values (1, 'Violet')\n");
    assert!(matches!(broken.validate(), Err(Error::Migration(_))));
    assert!(matches!(broken.run(&f.db).await, Err(Error::Migration(_))));
}
