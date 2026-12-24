//! The shared behavior suite on ClickHouse: one database per case, dropped when the case ends.
//!
//! Ignored by default; `just test-clickhouse` runs it with `--include-ignored` against
//! `CLICKHOUSE_URL`. The user of the URL must be allowed to create and drop databases
//! (`.env.example`, `compose.yaml`).

#![cfg(feature = "driver")]

use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};

use kiseri::Kiseri;
use kiseri::sql::{self, AssertSqlSafe};
use kiseri_clickhouse::{ClickhouseDialect, ClickhouseDriver};
use kiseri_conformance::{Fixture, Harness, Profile, seed};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Clickhouse;

impl Harness for Clickhouse {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: false,
            native_value_types: true,
            unique_violation_code: None,
            primary_key_violation_code: None,
            missing_table_code: Some("60"),
            single_connection: false,
            transaction_settings: false,
            savepoints: false,
            isolation_levels: false,
            foreign_key_actions: false,
            aborts_after_error: false,
            temp_tables: false,
            ignore_query_finishes: true,
            migration_lock: true,
            endless_number: "(select count(*) from system.numbers where sipHash64(number) = 0)",
            slow_number: "(select 1000000 + count(*) + sum(sleepEachRow(0.5)) from numbers(2))",
            returning_insert: false,
            returning_update: false,
            returning_delete: false,
            on_conflict: false,
            update_from: false,
            with_before_insert: true,
            materialized_ctes: true,
            aggregate_filter: true,
            index_if_exists: true,
            drop_index_on_table: true,
            view_columns_keep_shape: false,
            partial_indexes: false,
            inline_references: false,
            transactional_ddl: false,
            first_insert_id: false,
            text_type: "text",
            cast_integer: "bigint",
            cast_float: "double precision",
            uuid_as_text: false,
            not_null_names_table: false,
            unique_names_table: false,
            functional_indexes: true,
            json_as_text: false,
            multi_table_writes: false,
            explain_format: None,
            explain_options: "plan indexes = 1",
            rejects_second_statement: true,
            create_table_as: true,
            alter_table_renames: true,
            explain: true,
            duplicate_key_upserts: false,
            view_columns_keep_nullability: true,
            drop_index_if_exists: true,
            transactions: false,
            enforced_keys: false,
            change_counts: false,
            nullable_by_default: false,
            auto_increment: false,
            default_values: false,
            explain_writes: false,
            not_materialized_ctes: false,
            create_index: false,
            datetime_is_instant: true,
            sql_after_values: true,
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        // Worker threads of their own: the driver runs each statement on a task of the runtime, and
        // the `kill query` of a dropped one must run while the case goes on.
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    async fn seeded() -> Fixture {
        let base = std::env::var("CLICKHOUSE_URL")
            .unwrap_or_else(|_| panic!("CLICKHOUSE_URL must point at the test server (see .env.example)"));
        let name = format!("kiseri_cf_{}_{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst));
        run(&on_server(&base), format!("create database {name}")).await.unwrap();
        let guard = Database {
            base: base.clone(),
            name: name.clone(),
        };

        let driver = ClickhouseDriver::connect(&with_database(&base, &name)).unwrap();
        let db = Kiseri::new(ClickhouseDialect::new(driver.clone()));
        for statement in seed::CLICKHOUSE {
            sql::raw(*statement).execute(&db).await.unwrap();
        }
        let version = sql::raw("select version() as version").execute(&db).await.unwrap()[0]
            .get::<String>("version")
            .unwrap();
        let profile = Profile {
            sql_after_values: !version.starts_with("26.3."),
            ..Self::profile()
        };
        Fixture::new(db, driver, profile, guard).in_schema(name)
    }
}

fn on_server(url: &str) -> Kiseri {
    Kiseri::new(ClickhouseDialect::new(ClickhouseDriver::connect(url).unwrap()))
}

async fn run(db: &Kiseri, statement: String) -> kiseri::Result<()> {
    sql::raw(AssertSqlSafe(statement)).execute(db).await.map(drop)
}

/// `url` with its database name replaced by `name`.
fn with_database(url: &str, name: &str) -> String {
    let authority = url.find("://").map_or(0, |at| at + 3);
    let end = url[authority..].find('/').map_or(url.len(), |slash| authority + slash);
    format!("{}/{name}", &url[..end])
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
                    let _ = run(&on_server(&base), format!("drop database if exists {name} sync")).await;
                });
        })
        .join()
        .unwrap();
    }
}

kiseri_conformance::conformance_tests!(Clickhouse, #[ignore = "needs CLICKHOUSE_URL"]);
