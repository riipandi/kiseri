//! The Migrator against a real Postgres (`DATABASE_URL`), in the per-test schema: `create index
//! concurrently`, the advisory lock, the schema its table lives in, and the table's column types. The
//! rest of the Migrator runs on every driver in `conformance.rs`.

#![cfg(all(feature = "driver", feature = "runtime-tokio"))]

mod common;

use std::time::{Duration, Instant};

use tokio::sync::{Mutex, MutexGuard};

use kiseri::driver::BoxFuture;
use kiseri::migration::{Migration, MigrationState, Migrator};
use kiseri::sql;
use kiseri::{Kiseri, QueryCreator, Result};

use common::Fixture;

/// The migration lock is per database, so every test of this file takes turns: tests read
/// `pg_locks`, time how long the lock takes to come back, and expect to be the first to take it,
/// and a migrator of another test would hold it at the wrong moment.
static TURN: Mutex<()> = Mutex::const_new(());

async fn take_turn() -> MutexGuard<'static, ()> {
    TURN.lock().await
}

fn sql_file(file: &str, up: &str, down: &str) -> Migration {
    let down = if down.is_empty() {
        String::new()
    } else {
        format!("-- +kiseri-down\n{down}\n")
    };
    Migration::sql(file, &format!("-- +kiseri-up\n{up}\n{down}"))
}

fn owl() -> Migration {
    sql_file(
        "00000001_create_owl_table.sql",
        "create table owl (id bigserial primary key, name text not null);",
        "drop table owl;",
    )
}

async fn table_exists(fixture: &Fixture, table: &str) -> bool {
    let rows = fixture
        .db
        .select_from("information_schema.tables")
        .select("table_name")
        .and_where("table_schema", "=", fixture.schema.as_str())
        .and_where("table_name", "=", table)
        .execute()
        .await
        .unwrap();
    !rows.is_empty()
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn no_transaction_runs_create_index_concurrently() {
    let _turn = take_turn().await;
    let fixture = Fixture::new().await;
    let index = Migration::sql(
        "00000001_index_wizard_last_name.sql",
        "-- +kiseri-no-transaction\n\
         -- +kiseri-up\n\
         create index concurrently wizard_last_name_idx on wizard (last_name);\n\
         -- +kiseri-down\n\
         drop index concurrently wizard_last_name_idx;\n",
    );
    let migrator = Migrator::new(&fixture.db, [index]);
    migrator.migrate_to_latest().await.unwrap();
    let exists = |db: &Kiseri| {
        let db = db.clone();
        let schema = fixture.schema.clone();
        async move {
            db.select_from("pg_indexes")
                .select_all()
                .and_where("schemaname", "=", schema.as_str())
                .and_where("indexname", "=", "wizard_last_name_idx")
                .execute()
                .await
                .unwrap()
                .len()
        }
    };
    assert_eq!(exists(&fixture.db).await, 1);
    migrator.reset().await.unwrap();
    assert_eq!(exists(&fixture.db).await, 0);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_function_inside_a_block_runs_as_one_statement() {
    let _turn = take_turn().await;
    let fixture = Fixture::new().await;
    let migration = Migration::sql(
        "00000001_add_house_count_function.sql",
        "-- +kiseri-up\n\
         -- +kiseri-statement-begin\n\
         create function house_count() returns bigint as $$\n\
         begin\n\
         \x20 return (select count(*) from house);\n\
         end;\n\
         $$ language plpgsql;\n\
         -- +kiseri-statement-end\n\
         -- +kiseri-down\n\
         drop function house_count();\n",
    );
    Migrator::new(&fixture.db, [migration])
        .migrate_to_latest()
        .await
        .unwrap();
    let row = fixture.db.select_from("house").select_all().execute().await.unwrap();
    assert_eq!(row.len(), 4);
    fixture.batch("select house_count()").await;
}

/// Counts the advisory locks the migration's own session holds, through `pg_locks`.
fn assert_lock_held(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        let rows = db
            .select_from("pg_locks")
            .select("pid")
            .and_where("locktype", "=", "advisory")
            .and_where("granted", "=", true)
            .and_where("pid", "=", sql::raw("pg_backend_pid()"))
            .execute()
            .await?;
        assert!(!rows.is_empty(), "the migration must run while the advisory lock is held");
        Ok(())
    })
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn the_advisory_lock_is_held_during_a_run_and_released_after() {
    let _turn = take_turn().await;
    let fixture = Fixture::new().await;
    let migration = Migration::rust("00000001_check_lock.rs", "fn up() {}", assert_lock_held);
    Migrator::new(&fixture.db, [migration])
        .migrate_to_latest()
        .await
        .unwrap();
    // The pooled connection went back without the lock.
    let rows = fixture
        .db
        .select_from("pg_locks")
        .select("pid")
        .and_where("locktype", "=", "advisory")
        .execute()
        .await
        .unwrap();
    // No other migrator runs (the tests take turns), so no session holds the lock.
    assert!(rows.is_empty());
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_waiting_migrator_does_not_deadlock_create_index_concurrently() {
    let _turn = take_turn().await;
    let fixture = Fixture::new().await;
    // The sleep keeps the lock held long enough for the second migrator to start waiting.
    let index = || {
        Migration::sql(
            "00000001_index_wizard_last_name.sql",
            "-- +kiseri-no-transaction\n\
             -- +kiseri-up\n\
             select pg_sleep(2) is not null;\n\
             create index concurrently wizard_last_name_idx on wizard (last_name);\n",
        )
    };
    let (first, second) = (Migrator::new(&fixture.db, [index()]), Migrator::new(&fixture.db, [index()]));
    let (a, b) = tokio::join!(first.migrate_to_latest(), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        second.migrate_to_latest().await
    });
    assert_eq!(a.unwrap().len(), 1);
    assert!(b.unwrap().is_empty(), "the second migrator finds nothing left to do");
}

fn slow_up(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("cauldron")
            .add_column("id", "integer")
            .execute()
            .await?;
        // Long enough to drop the run in the middle of it.
        db.select_from("house")
            .select("id")
            .and_where("id", ">", sql::raw("(select count(*) - 100 from pg_sleep(3))"))
            .execute()
            .await?;
        Ok(())
    })
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_dropped_run_frees_the_lock_and_rolls_back() {
    let _turn = take_turn().await;
    let fixture = Fixture::new().await;
    let slow = Migration::rust("00000001_create_cauldron_table.rs", "fn up() {}", slow_up);
    let dropped = tokio::time::timeout(
        Duration::from_millis(600),
        Migrator::new(&fixture.db, [slow]).migrate_to_latest(),
    )
    .await;
    assert!(dropped.is_err(), "the run should still be sleeping: {dropped:?}");

    let started = Instant::now();
    let results = Migrator::new(&fixture.db, [owl()]).migrate_to_latest().await.unwrap();
    assert_eq!(results.len(), 1);
    assert!(started.elapsed() < Duration::from_secs(2), "the lock must not outlive the run");
    assert!(!table_exists(&fixture, "cauldron").await);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn status_ignores_a_same_named_table_in_another_schema() {
    let _turn = take_turn().await;
    let fixture = Fixture::new().await;
    let decoy = format!("{}_decoy", fixture.schema);
    // A table of the migrator's name outside the search path, holding a migration nobody has.
    fixture
        .batch(&format!(
            r#"create schema "{decoy}";
            create table "{decoy}".kiseri_migration (
                name varchar(255) primary key, version bigint not null, batch integer not null,
                checksum varchar(64) not null, executed_at timestamp not null, execution_time_ms integer not null
            );
            insert into "{decoy}".kiseri_migration values ('00000009_phantom', 9, 1, 'x', now(), 1);"#
        ))
        .await;

    let migrator = Migrator::new(&fixture.db, [owl()]);
    let before = migrator.status().await.unwrap();
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].state, MigrationState::Pending);

    // The run creates its own table in the current schema, so status and run agree.
    migrator.migrate_to_latest().await.unwrap();
    let after = migrator.status().await.unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].state, MigrationState::Applied);

    // A name with a schema reads that schema's table.
    let decoyed = Migrator::new(&fixture.db, [owl()]).table(format!("{decoy}.kiseri_migration"));
    let states: Vec<_> = decoyed
        .status()
        .await
        .unwrap()
        .into_iter()
        .map(|status| (status.name, status.state))
        .collect();
    assert_eq!(
        states,
        [
            ("00000001_create_owl_table".to_owned(), MigrationState::Pending),
            ("00000009_phantom".to_owned(), MigrationState::Missing),
        ]
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn the_migration_table_has_the_recorded_shape() {
    let _turn = take_turn().await;
    let fixture = Fixture::new().await;
    Migrator::new(&fixture.db, [owl()]).migrate_to_latest().await.unwrap();
    let rows = fixture
        .db
        .select_from("information_schema.columns")
        .select(["column_name", "data_type", "is_nullable"])
        .and_where("table_schema", "=", fixture.schema.as_str())
        .and_where("table_name", "=", "kiseri_migration")
        .order_by("ordinal_position")
        .execute()
        .await
        .unwrap();
    let columns: Vec<(String, String, String)> = rows
        .iter()
        .map(|row| {
            (
                row.get("column_name").unwrap(),
                row.get("data_type").unwrap(),
                row.get("is_nullable").unwrap(),
            )
        })
        .collect();
    let expected = [
        ("name", "character varying", "NO"),
        ("version", "bigint", "NO"),
        ("batch", "integer", "NO"),
        ("checksum", "character varying", "NO"),
        ("executed_at", "timestamp without time zone", "NO"),
        ("execution_time_ms", "integer", "NO"),
    ];
    let expected: Vec<_> = expected
        .into_iter()
        .map(|(a, b, c)| (a.to_owned(), b.to_owned(), c.to_owned()))
        .collect();
    assert_eq!(columns, expected);
}
