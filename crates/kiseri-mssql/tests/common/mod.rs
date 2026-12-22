//! What the SQL Server conformance run shares: a database per case on the server `MSSQL_URL`
//! names, seeded, and dropped when the case ends.

use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use kiseri::Kiseri;
use kiseri::sql::{self, AssertSqlSafe};
use kiseri_conformance::{Fixture, Profile, seed};
use kiseri_mssql::{MssqlDialect, MssqlDriver};

static COUNTER: AtomicU32 = AtomicU32::new(0);

pub(crate) fn block_on<T>(future: impl Future<Output = T>) -> T {
    // Worker threads of their own: the driver runs each statement and each cleanup on a task of
    // the runtime, and the `KILL` of a dropped query must run while the case goes on.
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

fn on_server(url: &str) -> Kiseri {
    Kiseri::new(MssqlDialect::new(MssqlDriver::builder(url).max_size(1).build().unwrap()))
}

/// A fresh database, seeded, with a driver on it. The database keeps the server's binary UTF-8
/// collation of the compose setup, and read committed snapshot, so a reader does not wait behind a
/// writer, as on Postgres; snapshot isolation is on for the isolation level cases.
pub(crate) async fn seeded(profile: Profile) -> Fixture {
    let base = std::env::var("MSSQL_URL")
        .unwrap_or_else(|_| panic!("MSSQL_URL must point at the test server (see .env.example)"));
    let name = format!("kiseri_cf_{}_{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst));

    let server = on_server(&base);
    for statement in [
        format!("create database [{name}] collate Latin1_General_100_BIN2_UTF8"),
        format!("alter database [{name}] set read_committed_snapshot on with rollback immediate"),
        format!("alter database [{name}] set allow_snapshot_isolation on"),
    ] {
        sql::raw(AssertSqlSafe(statement)).execute(&server).await.unwrap();
    }
    let guard = Database {
        base: base.clone(),
        name: name.clone(),
    };

    let url = with_database(&base, &name);
    let setup = on_server(&url);
    for statement in seed::MSSQL {
        sql::raw(*statement).execute(&setup).await.unwrap();
    }
    drop(setup);

    // Two connections, the most a case may rely on, waiting one second for a free one.
    let driver = MssqlDriver::builder(&url)
        .max_size(2)
        .wait_timeout(Duration::from_secs(1))
        .build()
        .unwrap();
    let db = Kiseri::new(MssqlDialect::new(driver.clone()));
    Fixture::new(db, driver, profile, guard).in_schema("dbo")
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
                    let server = on_server(&base);
                    // Single user first, so a connection a dropped case left open cannot block the drop.
                    for statement in [
                        format!("alter database [{name}] set single_user with rollback immediate"),
                        format!("drop database if exists [{name}]"),
                    ] {
                        let _ = sql::raw(AssertSqlSafe(statement)).execute(&server).await;
                    }
                });
        })
        .join()
        .unwrap();
    }
}
