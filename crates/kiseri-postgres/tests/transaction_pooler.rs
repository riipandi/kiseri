//! The driver behind a PgBouncer in transaction mode, where a server connection belongs to a client
//! only for one transaction. The driver connects to `PGBOUNCER_URL`; setup and checks go straight to
//! `DATABASE_URL`. The shared suite runs there too (`conformance.rs`, module `pgbouncer`).
//!
//! Ignored by default; `just test-pgbouncer` runs them with `--include-ignored`.

#![cfg(all(feature = "driver", feature = "runtime-tokio"))]

mod common;

// The module name is the filter the recipes use to run or skip these tests.
mod pgbouncer {
    use std::time::{Duration, Instant};

    use kiseri::migration::{Migration, MigrationError, MigrationState, Migrator};
    use kiseri::sql::{self, AssertSqlSafe};
    use kiseri::{CancelStrategy, Error, Kiseri, Result, Row};
    use kiseri_postgres::{PostgresDialect, TokioRuntime};

    use super::common::{Fixture, database_url, pgbouncer_url, raw_client};

    const HOUSE: &[&str] = &[
        "create table house (id int4 primary key, name text not null)",
        "insert into house (id, name) values (1, 'Gryffindor'), (2, 'Slytherin')",
    ];

    /// A driver on the pooler with two connections, so a dropped query could be signalled from the
    /// other one.
    async fn pooled() -> Fixture {
        let wait = Duration::from_secs(5);
        Fixture::with_url(&pgbouncer_url(), TokioRuntime::new(), 2, wait, HOUSE, |builder| {
            builder.transaction_pooler(true)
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
        a_dropped_query_ends_alone(CancelStrategy::CancelQuery, "1").await;
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn kill_session_ends_only_the_dropped_query() {
        a_dropped_query_ends_alone(CancelStrategy::KillSession, "2").await;
    }

    #[tokio::test]
    #[ignore = "needs PGBOUNCER_URL"]
    async fn a_query_dropped_in_a_transaction_undoes_it() {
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
}
