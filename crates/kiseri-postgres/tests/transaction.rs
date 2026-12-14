//! Transactions, savepoints, pinned connections, streams, and cancellation against a real Postgres
//! (`DATABASE_URL`, see `.env.example`). Each test has its own schema; a test that waits for the
//! server to cancel a query names its `pg_sleep` with a number no other test uses, so it can find
//! its own backend in `pg_stat_activity`.
//!
//! Ignored by default; `just test-pg` runs them with `--include-ignored`.

#![cfg(feature = "driver")]

mod common;

use std::future::poll_fn;
use std::time::{Duration, Instant};

use deadpool_postgres::tokio_postgres::{self, NoTls};
use futures_core::Stream;
use kiseri::query_builder::SelectQueryBuilder;
use kiseri::sql::{self, AssertSqlSafe};
use kiseri::{AccessMode, CancelStrategy, Error, FromRow, IsolationLevel, Kiseri, QueryCreator, Result};

use common::{Fixture, database_url};

#[derive(Debug, PartialEq, FromRow)]
struct Wizard {
    id: i32,
    first_name: String,
}

async fn count(db: &Kiseri, table: &str) -> usize {
    db.select_from(table).select("id").execute().await.unwrap().len()
}

fn spell(name: &str) -> Vec<(&'static str, kiseri::Value)> {
    vec![("name", name.into())]
}

/// A query that sleeps on the server for `seconds`, then matches every house.
fn sleeping(db: &QueryCreator, seconds: &str) -> SelectQueryBuilder {
    db.select_from("house").select("id").where_(
        "id",
        ">",
        sql::raw(AssertSqlSafe(format!("(select count(*) - 100 from pg_sleep({seconds}))"))),
    )
}

/// A connection to the server from outside the pool, for looking at `pg_stat_activity`.
async fn control() -> tokio_postgres::Client {
    let (client, connection) = tokio_postgres::connect(&database_url(), NoTls).await.unwrap();
    tokio::spawn(connection);
    client
}

/// The backends sleeping in a statement that sleeps for `seconds`. `wait_event` matters: a statement
/// is also `active` while it is parsed, which the driver does in a round trip of its own before
/// it runs, and a query dropped in that gap never reaches the server's sleep.
async fn sleepers(control: &tokio_postgres::Client, seconds: &str) -> Vec<i32> {
    control
        .query(
            "select pid from pg_stat_activity where state = 'active' and wait_event = 'PgSleep' and query like $1 and pid <> pg_backend_pid()",
            &[&format!("%pg_sleep({seconds})%")],
        )
        .await
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect()
}

/// Polls `check` until it holds, and fails the test if it does not within five seconds.
async fn eventually(what: &str, mut check: impl AsyncFnMut() -> bool) {
    let started = Instant::now();
    while !check().await {
        assert!(started.elapsed() < Duration::from_secs(5), "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_transaction_commits_on_ok_and_returns_the_value() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let id = db
        .transaction(async |trx| {
            let row = trx
                .insert_into("spell")
                .values(spell("Lumos"))
                .returning("id")
                .execute_take_first_or_throw()
                .await?;
            trx.insert_into("spell").values(spell("Nox")).execute().await?;
            row.get::<i64>("id")
        })
        .await
        .unwrap();
    assert_eq!(id, 4);
    assert_eq!(count(db, "spell").await, 5);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_transaction_rolls_back_on_err_and_returns_the_error() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let result = db
        .transaction(async |trx| {
            trx.insert_into("spell").values(spell("Lumos")).execute().await?;
            // House 1 exists, so this breaks its primary key.
            trx.insert_into("house")
                .values([("id", 1.into()), ("name", "Gryffindor again".into())])
                .execute()
                .await?;
            Ok::<_, Error>(())
        })
        .await;
    assert!(matches!(result, Err(Error::Database(_))));
    assert_eq!(count(db, "spell").await, 3);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn the_isolation_level_and_access_mode_reach_the_server() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    let trx = db
        .start_transaction()
        .set_isolation_level(IsolationLevel::Serializable)
        .set_access_mode(AccessMode::ReadOnly)
        .execute()
        .await
        .unwrap();
    // A read-only transaction refuses the write (SQLSTATE 25006).
    let refused = trx.insert_into("spell").values(spell("Lumos")).execute().await;
    assert!(matches!(
        &refused,
        Err(Error::Database(error)) if error.code() == Some("25006")
    ));
    drop(trx);

    // Postgres has no `snapshot` level, so the begin statement fails: it was sent with the level.
    let result = db
        .start_transaction()
        .set_isolation_level(IsolationLevel::Snapshot)
        .execute()
        .await;
    assert!(matches!(result, Err(Error::Database(_))));

    let trx = db
        .start_transaction()
        .set_isolation_level(IsolationLevel::RepeatableRead)
        .set_access_mode(AccessMode::ReadWrite)
        .execute()
        .await
        .unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.commit().await.unwrap();
    assert_eq!(count(db, "spell").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn nested_savepoints_roll_back_to_the_right_point() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    async fn count_in(trx: &kiseri::ControlledTransaction) -> usize {
        trx.select_from("spell").select("id").execute().await.unwrap().len()
    }
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.savepoint("one").await.unwrap();
    trx.insert_into("spell").values(spell("Nox")).execute().await.unwrap();
    trx.savepoint("two").await.unwrap();
    trx.insert_into("spell").values(spell("Accio")).execute().await.unwrap();
    assert_eq!(count_in(&trx).await, 6);

    trx.rollback_to_savepoint("two").await.unwrap();
    assert_eq!(count_in(&trx).await, 5);
    trx.release_savepoint("two").await.unwrap();

    trx.rollback_to_savepoint("one").await.unwrap();
    assert_eq!(count_in(&trx).await, 4);
    trx.commit().await.unwrap();
    assert_eq!(count(db, "spell").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_failed_statement_can_be_undone_with_a_savepoint() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.savepoint("before_the_mistake").await.unwrap();
    let failed = trx
        .insert_into("house")
        .values([("id", 1.into()), ("name", "Gryffindor again".into())])
        .execute()
        .await;
    assert!(matches!(failed, Err(Error::Database(_))));
    // Without the savepoint the transaction would be aborted now.
    trx.rollback_to_savepoint("before_the_mistake").await.unwrap();
    trx.commit().await.unwrap();
    assert_eq!(count(db, "spell").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_savepoint_name_cannot_carry_sql() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    let hostile = r#"x"; drop table spell; --"#;
    trx.savepoint(hostile).await.unwrap();
    trx.release_savepoint(hostile).await.unwrap();
    trx.commit().await.unwrap();
    assert_eq!(count(db, "spell").await, 3);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_dropped_uncommitted_transaction_is_rolled_back_before_the_next_use() {
    // One connection: the next query gets the dropped transaction's connection, so it only runs
    // once the rollback has.
    let fixture = Fixture::with_pool(1, Duration::from_secs(5)).await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    drop(trx);
    assert_eq!(count(db, "spell").await, 3);
    db.insert_into("spell").values(spell("Nox")).execute().await.unwrap();
    assert_eq!(count(db, "spell").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_dropped_transaction_future_is_rolled_back() {
    let fixture = Fixture::with_pool(1, Duration::from_secs(5)).await;
    let db = fixture.db.clone();
    let task = tokio::spawn({
        let db = db.clone();
        async move {
            db.transaction(async |trx| {
                trx.insert_into("spell").values(spell("Lumos")).execute().await?;
                std::future::pending::<()>().await;
                Ok::<_, Error>(())
            })
            .await
        }
    });
    // Let the insert run, then drop the whole future.
    tokio::time::sleep(Duration::from_millis(300)).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert_eq!(count(&db, "spell").await, 3);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_committed_transaction_refuses_more_use() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.commit().await.unwrap();
    assert!(trx.is_committed() && !trx.is_rolled_back());
    assert!(matches!(
        trx.select_from("spell").select_all().execute().await,
        Err(Error::TransactionCommitted)
    ));
    assert!(matches!(trx.commit().await, Err(Error::TransactionCommitted)));
    assert!(matches!(trx.rollback().await, Err(Error::TransactionCommitted)));
    assert_eq!(count(db, "spell").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_rolled_back_transaction_refuses_more_use() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.rollback().await.unwrap();
    assert!(trx.is_rolled_back() && !trx.is_committed());
    assert!(matches!(
        trx.select_from("spell").select_all().execute().await,
        Err(Error::TransactionAborted)
    ));
    assert!(matches!(trx.savepoint("s").await, Err(Error::TransactionAborted)));
    assert_eq!(count(db, "spell").await, 3);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn committing_an_aborted_transaction_returns_aborted() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    let failed = trx
        .insert_into("house")
        .values([("id", 1.into()), ("name", "Gryffindor again".into())])
        .execute()
        .await;
    assert!(matches!(failed, Err(Error::Database(_))));
    // Postgres would complete this `COMMIT` as a rollback, without an error.
    assert!(matches!(trx.commit().await, Err(Error::TransactionAborted)));
    assert!(trx.is_rolled_back());
    assert!(matches!(
        trx.select_from("spell").select_all().execute().await,
        Err(Error::TransactionAborted)
    ));
    assert_eq!(count(db, "spell").await, 3, "the earlier insert did not commit");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_closure_that_swallows_the_error_does_not_commit() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let result = db
        .transaction(async |trx| {
            trx.insert_into("spell").values(spell("Lumos")).execute().await?;
            let _ = trx
                .insert_into("house")
                .values([("id", 1.into()), ("name", "Gryffindor again".into())])
                .execute()
                .await;
            Ok::<_, Error>(())
        })
        .await;
    assert!(matches!(result, Err(Error::TransactionAborted)));
    assert_eq!(count(db, "spell").await, 3);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn the_outer_db_inside_a_transaction_uses_another_connection() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let (inside, outside) = db
        .transaction(async |trx| {
            trx.insert_into("spell").values(spell("Lumos")).execute().await?;
            let outside = count(db, "spell").await;
            Ok::<_, Error>((count_trx(trx).await, outside))
        })
        .await
        .unwrap();
    assert_eq!((inside, outside), (4, 3), "the outer db does not see the uncommitted row");
}

async fn count_trx(trx: &kiseri::Transaction) -> usize {
    trx.select_from("spell").select("id").execute().await.unwrap().len()
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_connection_block_pins_one_connection() {
    let fixture = Fixture::with_pool(2, Duration::from_secs(5)).await;
    let db = &fixture.db;
    let checked_out = db
        .connection(async |conn| {
            conn.select_from("house").select_all().execute().await?;
            conn.select_from("spell").select_all().execute().await?;
            let status = fixture.pool.status();
            Ok::<_, Error>(status.size - status.available)
        })
        .await
        .unwrap();
    assert_eq!(checked_out, 1);
    let status = fixture.pool.status();
    assert_eq!(status.size, status.available, "the connection went back to the pool");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn stream_yields_every_row_one_at_a_time() {
    let fixture = Fixture::new().await;
    fixture
        .batch("insert into wizard (first_name) select 'Student ' || g from generate_series(1, 1000) g")
        .await;
    let db = &fixture.db;
    let mut stream = Box::pin(db.select_from("wizard").select_all().stream(100));
    let mut seen = 0;
    while let Some(row) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        row.unwrap();
        seen += 1;
    }
    assert_eq!(seen, 1005);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn stream_as_decodes_into_a_struct() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let mut stream = Box::pin(
        db.select_from("wizard")
            .select(["id", "first_name"])
            .order_by("id")
            .stream_as::<Wizard>(2),
    );
    let mut names = Vec::new();
    while let Some(wizard) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        names.push(wizard.unwrap().first_name);
    }
    assert_eq!(names, ["Harry", "Hermione", "Draco", "Luna", "Cedric"]);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_stream_inside_a_transaction_leaves_the_transaction_open() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    {
        let mut stream = Box::pin(trx.select_from("spell").select("name").stream(2));
        let mut seen = 0;
        while let Some(row) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            row.unwrap();
            seen += 1;
        }
        assert_eq!(seen, 4, "the stream sees the uncommitted row");
    }
    // The stream must not have committed the caller's transaction.
    trx.rollback().await.unwrap();
    assert_eq!(count(db, "spell").await, 3);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_dropped_stream_frees_the_connection() {
    let fixture = Fixture::with_pool(1, Duration::from_secs(5)).await;
    let db = &fixture.db;
    {
        let mut stream = Box::pin(db.select_from("wizard").select_all().stream(1));
        let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
        assert!(matches!(first, Some(Ok(_))));
    }
    assert_eq!(count(db, "wizard").await, 5);
}

/// Runs `query` on a task and waits until the server reports its `pg_sleep(seconds)` as active.
async fn start_sleeping(
    control: &tokio_postgres::Client,
    query: SelectQueryBuilder,
    seconds: &str,
) -> tokio::task::JoinHandle<Result<Vec<kiseri::Row>>> {
    let task = tokio::spawn(async move { query.execute().await });
    eventually("the sleeping query to start", async || {
        !sleepers(control, seconds).await.is_empty()
    })
    .await;
    task
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_dropped_long_query_is_cancelled_on_the_server() {
    // One connection: if the cancel did not free it, the next query would time out.
    let fixture = Fixture::with_pool(1, Duration::from_secs(5)).await;
    let db = &fixture.db;
    let control = control().await;

    let task = start_sleeping(&control, sleeping(db, "31.1"), "31.1").await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());

    eventually("the backend to stop sleeping", async || {
        sleepers(&control, "31.1").await.is_empty()
    })
    .await;
    assert_eq!(count(db, "house").await, 4, "the connection is back and usable");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_cancelled_connection_goes_back_to_the_pool_when_a_control_connection_cancelled_it() {
    let fixture = Fixture::with_pool(2, Duration::from_secs(5)).await;
    let db = &fixture.db;
    let control = control().await;
    // Warm the pool: the victim is its only connection.
    count(db, "house").await;
    assert_eq!(fixture.pool.status().size, 1);

    let task = start_sleeping(&control, sleeping(db, "31.6"), "31.6").await;
    task.abort();
    let _ = task.await;
    eventually("the backend to stop sleeping", async || {
        sleepers(&control, "31.6").await.is_empty()
    })
    .await;
    eventually("the connections to settle", async || {
        let status = fixture.pool.status();
        status.available == status.size
    })
    .await;
    // The cancel used a second connection from the pool, and the victim stayed: two, not one.
    assert_eq!(fixture.pool.status().size, 2);
    assert_eq!(count(db, "house").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_cancel_never_reaches_the_next_query_on_a_reused_connection() {
    let fixture = Fixture::with_pool(3, Duration::from_secs(5)).await;
    let db = &fixture.db;
    for round in 0..150 {
        {
            // Read one row of five and drop: the stream is cancelled while the server is idle or
            // just finished, where a stale cancel could land on whatever runs next.
            let mut stream = Box::pin(db.select_from("wizard").select_all().stream(1));
            let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
            assert!(matches!(first, Some(Ok(_))), "round {round}");
        }
        let rows = db.select_from("house").select_all().execute().await;
        assert!(rows.is_ok(), "round {round}: {rows:?}");
    }
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn the_dialect_default_and_a_builder_override_pick_the_strategy() {
    use kiseri_postgres::PostgresDialect;
    let fixture = Fixture::with_pool(1, Duration::from_secs(5)).await;
    let control = control().await;
    // A dialect whose default is `IgnoreQuery`, with one query overriding it to `CancelQuery`.
    let db = Kiseri::new(PostgresDialect::new(fixture.driver.clone()).cancel_strategy(CancelStrategy::IgnoreQuery));

    let task = start_sleeping(
        &control,
        sleeping(&db, "31.2").cancel_strategy(CancelStrategy::CancelQuery),
        "31.2",
    )
    .await;
    task.abort();
    let _ = task.await;
    eventually("the override to cancel", async || sleepers(&control, "31.2").await.is_empty()).await;
    assert_eq!(count(&db, "house").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn ignore_query_lets_the_statement_finish() {
    let fixture = Fixture::with_pool(1, Duration::from_secs(10)).await;
    let db = &fixture.db;
    let control = control().await;
    let update = db
        .update_table("spell")
        .set("name", "Done")
        .where_("id", ">", sql::raw("(select count(*) - 100 from pg_sleep(1.3))"))
        .cancel_strategy(CancelStrategy::IgnoreQuery);
    let task = tokio::spawn(async move { update.execute().await });
    eventually("the update to start", async || !sleepers(&control, "1.3").await.is_empty()).await;
    let dropped_at = Instant::now();
    task.abort();
    let _ = task.await;
    // The server is still running it, and the connection is held until it ends.
    assert!(!sleepers(&control, "1.3").await.is_empty());
    let done = db
        .select_from("spell")
        .select("id")
        .where_("name", "=", "Done")
        .execute()
        .await
        .unwrap();
    assert_eq!(done.len(), 3, "the update ran to the end and committed");
    assert!(
        dropped_at.elapsed() > Duration::from_millis(400),
        "the next query waited for it"
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn kill_session_ends_the_backend_and_the_pool_drops_the_connection() {
    let fixture = Fixture::with_pool(2, Duration::from_secs(5)).await;
    let db = &fixture.db;
    let control = control().await;
    // Warm the pool so the killed connection is the one the pool counts.
    count(db, "house").await;
    assert_eq!(fixture.pool.status().size, 1);

    let query = sleeping(db, "31.3").cancel_strategy(CancelStrategy::KillSession);
    let task = start_sleeping(&control, query, "31.3").await;
    let pid = sleepers(&control, "31.3").await[0];
    task.abort();
    let _ = task.await;

    eventually("the backend to end", async || {
        control
            .query("select 1 from pg_stat_activity where pid = $1", &[&pid])
            .await
            .unwrap()
            .is_empty()
    })
    .await;
    // The kill borrowed a second connection from the pool as its control connection, which stays;
    // the killed one is gone. Had it gone back, the pool would hold both.
    eventually("the control connection to settle", async || {
        let status = fixture.pool.status();
        status.available == 1
    })
    .await;
    assert_eq!(fixture.pool.status().size, 1, "the killed connection is not in the pool");
    assert_eq!(count(db, "house").await, 4);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_query_cancelled_by_another_session_is_error_cancelled() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let control = control().await;
    let task = start_sleeping(&control, sleeping(db, "31.4"), "31.4").await;
    let pids = sleepers(&control, "31.4").await;
    control
        .execute("select pg_cancel_backend($1)", &[&pids[0]])
        .await
        .unwrap();
    let result = task.await.unwrap();
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_query_dropped_inside_a_transaction_aborts_it_and_cleans_the_connection() {
    let fixture = Fixture::with_pool(1, Duration::from_secs(5)).await;
    let db = fixture.db.clone();
    let control = control().await;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    let query = sleeping(&trx, "31.5");
    let task = start_sleeping(&control, query, "31.5").await;
    task.abort();
    let _ = task.await;
    eventually("the backend to stop sleeping", async || {
        sleepers(&control, "31.5").await.is_empty()
    })
    .await;
    assert!(trx.is_rolled_back());
    assert!(matches!(
        trx.select_from("spell").select_all().execute().await,
        Err(Error::TransactionAborted)
    ));
    drop(trx);
    // The connection went back clean: the insert is gone and no transaction is open.
    assert_eq!(count(&db, "spell").await, 3);
}
