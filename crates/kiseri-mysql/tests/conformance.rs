//! The shared behavior suite on MySQL: one database per case, dropped when the case ends.
//!
//! Ignored by default; `just test-mysql` runs it with `--include-ignored` against `MYSQL_URL`. The
//! user of the URL must be allowed to create and drop databases (`.env.example`, `compose.yaml`).

#![cfg(feature = "driver")]

use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile, seed};
use kiseri_mysql::{MysqlDialect, MysqlDriver};
use mysql_async::prelude::Queryable;

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Mysql;

impl Harness for Mysql {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: true,
            native_value_types: true,
            unique_violation_code: Some("1062"),
            primary_key_violation_code: Some("1062"),
            missing_table_code: Some("1146"),
            single_connection: false,
            transaction_settings: true,
            aborts_after_error: false,
            temp_tables: true,
            ignore_query_finishes: true,
            migration_lock: true,
            endless_number: "(select 1000000 + sleep(30))",
            slow_number: "(select 1000000 + sleep(0.4))",
            returning_insert: false,
            returning_update: false,
            returning_delete: false,
            on_conflict: false,
            update_from: false,
            with_before_insert: false,
            materialized_ctes: false,
            aggregate_filter: false,
            index_if_exists: false,
            drop_index_on_table: true,
            view_columns_keep_shape: true,
            partial_indexes: false,
            inline_references: false,
            transactional_ddl: false,
            first_insert_id: true,
            text_type: "varchar(100)",
            cast_integer: "signed",
            cast_float: "double",
            uuid_as_text: true,
            not_null_names_table: false,
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        // Worker threads of their own: the driver runs each statement and each cleanup on a task of
        // the runtime, and the `KILL` of a dropped query must run while the case goes on.
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    async fn seeded() -> Fixture {
        let base = std::env::var("MYSQL_URL").expect("MYSQL_URL must point at the test server (see .env.example)");
        let name = format!("kiseri_cf_{}_{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst));

        let mut conn = mysql_async::Conn::new(mysql_async::Opts::from_url(&base).unwrap())
            .await
            .unwrap();
        conn.query_drop(format!("create database `{name}` character set utf8mb4 collate utf8mb4_bin"))
            .await
            .unwrap();
        conn.query_drop(format!("use `{name}`")).await.unwrap();
        for statement in seed::MYSQL {
            conn.query_drop(*statement).await.unwrap();
        }
        conn.disconnect().await.unwrap();

        // Two connections, the most a case may rely on, waiting one second for a free one.
        let driver = MysqlDriver::builder(&with_database(&base, &name))
            .max_size(2)
            .wait_timeout(Duration::from_secs(1))
            .build()
            .unwrap();
        let db = Kiseri::new(MysqlDialect::new(driver.clone()));
        Fixture::new(
            db,
            driver,
            Self::profile(),
            Database {
                base,
                name: name.clone(),
            },
        )
        .in_schema(name)
    }
}

/// `url` with its database name replaced by `name`.
fn with_database(url: &str, name: &str) -> String {
    let (head, query) = url
        .split_once('?')
        .map_or((url, None), |(head, query)| (head, Some(query)));
    let authority_end = head.find("://").map_or(0, |at| at + 3);
    let head = head[authority_end..]
        .find('/')
        .map_or(head, |slash| &head[..authority_end + slash]);
    match query {
        Some(query) => format!("{head}/{name}?{query}"),
        None => format!("{head}/{name}"),
    }
}

/// Drops the case's database when the case ends, also when it panicked.
struct Database {
    base: String,
    name: String,
}

impl Drop for Database {
    fn drop(&mut self) {
        let (base, name) = (self.base.clone(), self.name.clone());
        // From a thread of its own: the case's runtime may be shutting down.
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    let mut conn = mysql_async::Conn::new(mysql_async::Opts::from_url(&base).unwrap())
                        .await
                        .unwrap();
                    let _ = conn.query_drop(format!("drop database if exists `{name}`")).await;
                    let _ = conn.disconnect().await;
                });
        })
        .join()
        .unwrap();
    }
}

kiseri_conformance::conformance_tests!(Mysql, #[ignore = "needs MYSQL_URL"]);
