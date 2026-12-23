//! The driver behind a PgBouncer in transaction mode, where a server connection belongs to a client
//! only for one transaction. The driver connects to `PGBOUNCER_URL`; setup and checks go straight to
//! `DATABASE_URL`. The shared suite runs there too (`conformance.rs`, module `pgbouncer`).
//!
//! Ignored by default; `just test-pgbouncer` runs them with `--include-ignored`.

#![cfg(all(feature = "driver", feature = "runtime-tokio"))]

mod common;

// The module name is the filter the recipes use to run or skip these tests.
mod pgbouncer {
    use std::future::poll_fn;
    use std::pin::pin;
    use std::time::{Duration, Instant};

    use futures_core::Stream;

    use kiseri::migration::{Migration, MigrationError, MigrationState, Migrator};
    use kiseri::sql::{self, AssertSqlSafe};
    use kiseri::{CancelStrategy, Error, Kiseri, QueryCreator, Result, Row};
    use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

    use super::common::{Fixture, database_url, pgbouncer_url, raw_client};

    /// Held by the tests that care which server connection the pooler picks: alone, it is the one
    /// used last.
    static ALONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    const HOUSE: &[&str] = &[
        "create table house (id int4 primary key, name text not null)",
        "insert into house (id, name) values (1, 'Gryffindor'), (2, 'Slytherin')",
    ];

    /// A driver on the pooler with two connections, so a dropped query could be signalled from the
    /// other one.
    async fn pooled() -> Fixture {
        pooled_with(100).await
    }

    /// `pooled`, keeping `statements` prepared statements per connection.
    async fn pooled_with(statements: usize) -> Fixture {
        let wait = Duration::from_secs(5);
        Fixture::with_url(&pgbouncer_url(), TokioRuntime::new(), 2, wait, HOUSE, |builder| {
            builder.transaction_pooler(true).statement_cache_size(statements)
        })
        .await
    }

    /// Selects the houses after `seconds` on the server.
    async fn sleep(db: Kiseri, seconds: String) -> Result<Vec<Row>> {
        db.select_from("house")
            .select("id")
            .and_where(
                "id",
                ">",
                sql::raw(AssertSqlSafe(format!("(select count(*) - 100 from pg_sleep({seconds}))"))),
            )
            .execute()
            .await
    }

    /// The server process that sleeps for `seconds`, waited for when `wanted`, or its end.
    async fn sleeper(control: &tokio_postgres::Client, seconds: &str, wanted: bool) -> Option<i32> {
        let started = Instant::now();
        loop {
            let row = control
                .query_opt(
                    "select pid from pg_stat_activity where wait_event = 'PgSleep' and state = 'active' and query like $1",
                    &[&format!("%pg_sleep({seconds})%")],
                )
                .await
                .unwrap();
            if row.is_some() == wanted {
                return row.map(|row| row.get(0));
            }
            assert!(started.elapsed() < Duration::from_secs(5), "sleeping: {}", !wanted);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// One client runs a query and so sees a server process; the pooler gives that process to a
    /// second client; the first drops another query. Only the dropped one may end.
    ///
    /// `tag` makes the sleeps of a test its own. A round counts when the second client got the very
    /// process the first had seen, which the pooler decides.
    async fn a_dropped_query_ends_alone(strategy: CancelStrategy, tag: &str) {
        let (mine, other) = (pooled().await, pooled().await);
        let control = raw_client(&database_url()).await;
        let db = Kiseri::new(PostgresDialect::new(mine.driver.clone()).cancel_strategy(strategy));
        let mut counted = 0;
        for round in 0..40 {
            if counted == 4 {
                break;
            }
            let row = sql::raw("select pg_backend_pid() as pid").execute(&db).await.unwrap();
            let seen = row[0].get::<i32>("pid").unwrap();
            let theirs = format!("0.7{tag}{round:02}");
            let innocent = tokio::spawn(sleep(other.db.clone(), theirs.clone()));
            if sleeper(&control, &theirs, true).await == Some(seen) {
                counted += 1;
            }
            let dropped = format!("30.{tag}{round:02}");
            let task = tokio::spawn(sleep(db.clone(), dropped.clone()));
            sleeper(&control, &dropped, true).await;
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());

            sleeper(&control, &dropped, false).await;
            let rows = innocent.await.unwrap();
            assert_eq!(
                rows.map(|rows| rows.len()).ok(),
                Some(2),
                "round {round}: another client's query ended"
            );
        }
        assert_eq!(counted, 4, "the pooler never shared the process");
        assert_eq!(db.select_from("house").select("id").execute().await.unwrap().len(), 2);
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn cancel_query_ends_only_the_dropped_query() {
        let _alone = ALONE.lock().await;
        a_dropped_query_ends_alone(CancelStrategy::CancelQuery, "1").await;
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn kill_session_ends_only_the_dropped_query() {
        let _alone = ALONE.lock().await;
        a_dropped_query_ends_alone(CancelStrategy::KillSession, "2").await;
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn a_query_dropped_in_a_transaction_undoes_it() {
        let _alone = ALONE.lock().await;
        let fixture = pooled().await;
        let control = raw_client(&database_url()).await;
        let trx = fixture.db.start_transaction().execute().await.unwrap();
        trx.insert_into("house")
            .values([("id", 3.into()), ("name", "Hufflepuff".into())])
            .execute()
            .await
            .unwrap();
        let query = trx.select_from("house").select("id").and_where(
            "id",
            ">",
            sql::raw("(select count(*) - 100 from pg_sleep(30.3))"),
        );
        let task = tokio::spawn(async move { query.execute().await });
        sleeper(&control, "30.3", true).await;
        task.abort();
        let _ = task.await;
        sleeper(&control, "30.3", false).await;
        assert!(matches!(
            trx.select_from("house").select_all().execute().await,
            Err(Error::TransactionAborted)
        ));
        drop(trx);
        let houses = fixture.db.select_from("house").select("id").execute().await.unwrap();
        assert_eq!(houses.len(), 2);
    }

    /// Guards the setup: the other tests mean something only when clients share server connections.
    /// The pooler opens at most 50 (`default_pool_size` in `compose.yaml`), so 60 clients that stay
    /// connected are all answered only if it takes a server connection back after each statement.
    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn more_clients_than_server_connections_are_answered() {
        let _alone = ALONE.lock().await;
        let mut clients = Vec::new();
        for _ in 0..60 {
            let client = raw_client(&pgbouncer_url()).await;
            client.query_one("select 1", &[]).await.unwrap();
            clients.push(client);
        }
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn the_migrator_refuses_and_leaves_no_lock() {
        let _alone = ALONE.lock().await;
        let fixture = pooled().await;
        let migration = Migration::sql(
            "00000001_create_owl_table.sql",
            "-- +kiseri-up\ncreate table owl (id integer);\n",
        );
        let migrator = Migrator::new(&fixture.db, [migration]);
        let refused = migrator.migrate_to_latest().await;
        assert!(
            matches!(&refused, Err(Error::Migration(error)) if matches!(**error, MigrationError::NoSession)),
            "{refused:?}"
        );
        assert_eq!(migrator.status().await.unwrap()[0].state, MigrationState::Pending);

        let control = raw_client(&database_url()).await;
        let count = |sql: &'static str| {
            let control = &control;
            let schema = &fixture.schema;
            async move { control.query_one(sql, &[schema]).await.unwrap().get::<_, i64>(0) }
        };
        let locks = "select count(*) from pg_locks join pg_stat_activity using (pid) where locktype = 'advisory' and application_name = $1";
        assert_eq!(count(locks).await, 0);
        let tables = "select count(*) from pg_tables where schemaname = $1 and tablename <> 'house'";
        assert_eq!(count(tables).await, 0);
    }

    /// The names of the columns `select *` returns, read by a query or, with `streamed`, a stream.
    /// It binds a parameter and ends in a comment, which the driver's own must not join.
    async fn columns(db: &QueryCreator, streamed: bool) -> Result<Vec<String>> {
        let query = db
            .select_from("house")
            .select_all()
            .and_where("id", "=", 1)
            .modify_end(sql::raw("-- one house"));
        let row = if streamed {
            let mut stream = pin!(query.stream(10));
            let mut row = None;
            while let Some(next) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
                row = Some(next?);
            }
            row.unwrap()
        } else {
            query.execute().await?.remove(0)
        };
        Ok(row.columns().iter().map(ToString::to_string).collect())
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn select_all_follows_a_schema_change_by_another_session() {
        let _alone = ALONE.lock().await;
        for (cache, streamed) in [(100, false), (100, true), (0, false), (0, true)] {
            let case = format!("cache {cache}, streamed {streamed}");
            let fixture = pooled_with(cache).await;
            assert_eq!(columns(&fixture.db, streamed).await.unwrap(), ["id", "name"], "{case}");
            for (change, wanted) in [
                ("alter table house add motto text", &["id", "name", "motto"][..]),
                ("alter table house alter name type varchar(40)", &["id", "name", "motto"]),
                ("alter table house drop name", &["id", "motto"]),
            ] {
                fixture.batch(change).await;
                // The client that knew the statement, on its first try.
                assert_eq!(columns(&fixture.db, streamed).await.unwrap(), wanted, "{case}: {change}");
                // A client that never prepared it meets the pooler's old statement.
                let url = format!("{}?options=-c%20search_path%3D{}", pgbouncer_url(), fixture.schema);
                let newcomer = PostgresDriver::builder(&url)
                    .runtime(TokioRuntime::new())
                    .transaction_pooler(true)
                    .statement_cache_size(cache)
                    .build()
                    .unwrap();
                let newcomer = Kiseri::new(PostgresDialect::new(newcomer));
                assert_eq!(
                    columns(&newcomer, streamed).await.unwrap(),
                    wanted,
                    "{case}: {change}, new client"
                );
            }
        }
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn a_schema_change_fails_one_transaction_and_the_next_one_works() {
        let _alone = ALONE.lock().await;
        for (cache, streamed) in [(100, false), (100, true), (0, false), (0, true)] {
            let case = format!("cache {cache}, streamed {streamed}");
            let fixture = pooled_with(cache).await;
            columns(&fixture.db, streamed).await.unwrap();
            fixture.batch("alter table house add motto text").await;

            let trx = fixture.db.start_transaction().execute().await.unwrap();
            // Ended before the checks: a failed one would leave the transaction open, and dropping the
            // schema would wait for it.
            let first = columns(&trx, streamed).await;
            // The stream dropped after its error has rolled back already.
            let _ = trx.rollback().await;
            assert!(
                matches!(&first, Err(Error::Database(error)) if error.code() == Some("0A000")),
                "{case}: {first:?}"
            );

            let trx = fixture.db.start_transaction().execute().await.unwrap();
            let next = columns(&trx, streamed).await;
            let ended = trx.commit().await;
            assert_eq!(next.unwrap(), ["id", "name", "motto"], "{case}");
            ended.unwrap();
        }
    }

    /// The pooler may run a statement on a server connection that has not seen it. The server plans
    /// it there for the new schema and reports nothing, so the rows no longer fit the columns the
    /// driver knows.
    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn rows_that_do_not_fit_the_statement_fail_once() {
        let _alone = ALONE.lock().await;
        for streamed in [false, true] {
            let fixture = pooled().await;
            columns(&fixture.db, streamed).await.unwrap();
            fixture.batch("alter table house add motto text").await;
            // Open transactions hold the server connections that know the statement, so the pooler
            // has to open one.
            let mut busy = Vec::new();
            for _ in 0..12 {
                let client = raw_client(&pgbouncer_url()).await;
                client.batch_execute("begin; select 1").await.unwrap();
                busy.push(client);
            }
            let first = columns(&fixture.db, streamed).await;
            if let Err(error) = &first {
                assert!(matches!(error, Error::Driver(_)), "streamed {streamed}: {error:?}");
            }
            assert_eq!(
                columns(&fixture.db, streamed).await.unwrap(),
                ["id", "name", "motto"],
                "streamed {streamed}, after {first:?}"
            );
        }
    }
}
