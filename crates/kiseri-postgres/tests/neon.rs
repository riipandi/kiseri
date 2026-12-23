//! The driver on both endpoints of a real Neon database. It works in one schema with a name of its
//! own and drops only that one. No message shows a connection string.
//!
//! Ignored by default; `just test-neon` runs it.

#![cfg(all(feature = "driver", feature = "runtime-tokio", feature = "neon"))]

// The module name is the filter the recipes use to run or skip these tests.
mod on_neon {
    use std::future::poll_fn;
    use std::pin::pin;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use futures_core::Stream;

    use kiseri::driver::Driver;
    use kiseri::migration::{Migration, MigrationError, MigrationState, Migrator};
    use kiseri::sql::{self, AssertSqlSafe};
    use kiseri::{Error, Kiseri};
    use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

    /// The URL in `variable`, asking for channel binding: the login then fails unless the server
    /// that checks the password holds the certificate the driver saw.
    fn url(variable: &str) -> String {
        let url = std::env::var(variable).unwrap_or_else(|_| panic!("{variable} must name a Neon endpoint"));
        if url.contains("channel_binding=require") {
            return url;
        }
        let separator = if url.contains('?') { '&' } else { '?' };
        format!("{url}{separator}channel_binding=require")
    }

    fn driver(url: &str) -> PostgresDriver {
        PostgresDriver::builder(url)
            .runtime(TokioRuntime::new())
            .max_size(2)
            .build()
            .expect("the endpoint's URL is valid")
    }

    async fn run(db: &Kiseri, text: String) {
        sql::raw(AssertSqlSafe(text)).execute(db).await.unwrap();
    }

    /// Queries, a transaction each way, a stream, and a dropped query, in a table named after the
    /// endpoint.
    async fn the_driver_works(endpoint: &str, db: &Kiseri, schema: &str) {
        run(
            db,
            format!("create table {schema}.{endpoint} (id int4 primary key, name text not null)"),
        )
        .await;
        let houses = db.with_schema(schema);
        let insert = |id: i32, name: &str| [("id", id.into()), ("name", name.into())];
        for (id, name) in [(1, "Gryffindor"), (2, "Slytherin")] {
            houses
                .insert_into(endpoint)
                .values(insert(id, name))
                .execute()
                .await
                .unwrap();
        }

        let trx = houses.start_transaction().execute().await.unwrap();
        trx.insert_into(endpoint)
            .values(insert(3, "Hufflepuff"))
            .execute()
            .await
            .unwrap();
        trx.commit().await.unwrap();
        let trx = houses.start_transaction().execute().await.unwrap();
        trx.insert_into(endpoint)
            .values(insert(4, "Durmstrang"))
            .execute()
            .await
            .unwrap();
        trx.rollback().await.unwrap();

        let query = houses.select_from(endpoint).select("name").order_by("id");
        let names: Vec<String> = query
            .clone()
            .execute()
            .await
            .unwrap()
            .iter()
            .map(|row| row.get("name").unwrap())
            .collect();
        assert_eq!(names, ["Gryffindor", "Slytherin", "Hufflepuff"], "{endpoint}");
        let mut streamed: Vec<String> = Vec::new();
        {
            let mut stream = pin!(query.stream(2));
            while let Some(row) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
                streamed.push(row.unwrap().get("name").unwrap());
            }
        }
        assert_eq!(streamed, names, "{endpoint}");

        // The table's name in the text tells this sleep from the other endpoint's.
        let sleeping = houses.select_from(endpoint).select("id").and_where(
            "id",
            ">",
            sql::raw("(select count(*) from pg_sleep(60))"),
        );
        let task = tokio::spawn(async move { sleeping.execute().await });
        sleeper(db, schema, endpoint, true).await;
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        sleeper(db, schema, endpoint, false).await;
        let left = houses.select_from(endpoint).select("id").execute().await.unwrap();
        assert_eq!(left.len(), 3, "{endpoint}");
    }

    /// Waits until the server runs the sleep of `endpoint`, or no longer does.
    async fn sleeper(db: &Kiseri, schema: &str, endpoint: &str, wanted: bool) {
        let started = Instant::now();
        loop {
            let text = format!(
                "select pid from pg_stat_activity where wait_event = 'PgSleep' and state = 'active' and query like '%\"{schema}\".\"{endpoint}\"%'"
            );
            let rows = sql::raw(AssertSqlSafe(text)).execute(db).await.unwrap();
            if rows.is_empty() != wanted {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "{endpoint}: sleeping is {}",
                !wanted
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// The direct endpoint migrates; the pooled one refuses, and still reads the status.
    async fn migrations_run_on_the_direct_endpoint_only(pooled: &Kiseri, direct: &Kiseri, schema: &str) {
        let migration = Migration::sql(
            "00000001_create_owl_table.sql",
            &format!(
                "-- +kiseri-up\ncreate table {schema}.owl (id integer);\n\n-- +kiseri-down\ndrop table {schema}.owl;\n"
            ),
        );
        let migrator = |db| Migrator::new(db, [migration.clone()]).table(format!("{schema}.kiseri_migration"));
        let refused = migrator(pooled).migrate_to_latest().await;
        assert!(
            matches!(&refused, Err(Error::Migration(error)) if matches!(**error, MigrationError::NoSession)),
            "{refused:?}"
        );
        assert_eq!(migrator(direct).migrate_to_latest().await.unwrap().len(), 1);
        assert_eq!(migrator(pooled).status().await.unwrap()[0].state, MigrationState::Applied);
        assert_eq!(migrator(direct).reset().await.unwrap().len(), 1);
    }

    #[tokio::test]
    #[ignore = "needs NEON_POOLED_URL and NEON_DIRECT_URL (just test-neon)"]
    async fn both_endpoints_work() {
        let (pooled, direct) = (driver(&url("NEON_POOLED_URL")), driver(&url("NEON_DIRECT_URL")));
        assert!(!pooled.keeps_session(), "NEON_POOLED_URL names no pooled endpoint");
        assert!(direct.keeps_session(), "NEON_DIRECT_URL names a pooled endpoint");
        let [pooled, direct] = [pooled, direct].map(|driver| Kiseri::new(PostgresDialect::new(driver)));

        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let schema = format!("kiseri_neon_{}_{nanos}", std::process::id());
        run(&direct, format!("create schema {schema}")).await;
        // In a task of its own, so a failed check still reaches the cleanup.
        let checks = tokio::spawn({
            let (pooled, direct, schema) = (pooled.clone(), direct.clone(), schema.clone());
            async move {
                the_driver_works("pooled", &pooled, &schema).await;
                the_driver_works("direct", &direct, &schema).await;
                migrations_run_on_the_direct_endpoint_only(&pooled, &direct, &schema).await;
            }
        })
        .await;
        run(&direct, format!("drop schema {schema} cascade")).await;
        checks.unwrap();
    }

    /// Neon's certificate names `*.<region>.<cloud>.neon.tech`, so the same server under another
    /// name of `neon.tech` must be refused.
    #[tokio::test]
    #[ignore = "needs NEON_DIRECT_URL (just test-neon)"]
    async fn a_certificate_for_another_name_is_refused() {
        let config: tokio_postgres::Config = url("NEON_DIRECT_URL").parse().expect("the endpoint's URL is valid");
        let Some(tokio_postgres::config::Host::Tcp(host)) = config.get_hosts().first() else {
            panic!("NEON_DIRECT_URL must name a TCP host");
        };
        let address = tokio::net::lookup_host((host.as_str(), 5432))
            .await
            .unwrap()
            .next()
            .unwrap()
            .ip();
        // Made-up credentials: a driver that accepted the certificate would send these.
        let driver = driver(&format!(
            "host=hogwarts.neon.tech hostaddr={address} user=hermione password=crookshanks dbname=hogwarts"
        ));
        let error = driver
            .acquire_connection()
            .await
            .err()
            .expect("the certificate names another host");
        let mut message = error.to_string();
        let mut source = std::error::Error::source(&error);
        while let Some(cause) = source {
            message.push_str(&format!(": {cause}"));
            source = cause.source();
        }
        assert!(message.contains("certificate"), "{message}");
    }
}
