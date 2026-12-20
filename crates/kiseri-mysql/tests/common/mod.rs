//! What the MySQL and MariaDB conformance runs share: a database per case on the server a URL
//! names, seeded, and dropped when the case ends.

use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Profile, seed};
use kiseri_mysql::MysqlDriver;
use mysql_async::prelude::Queryable;

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Options for a connection made outside the driver: `mysql_async` takes the `mysql` scheme only.
fn opts(url: &str) -> mysql_async::Opts {
    let url = match url.get(..8) {
        Some(scheme) if scheme.eq_ignore_ascii_case("mariadb:") => format!("mysql:{}", &url[8..]),
        _ => url.to_owned(),
    };
    mysql_async::Opts::from_url(&url).unwrap()
}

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

/// A fresh database on the server `variable` names, seeded, with a driver on it and the `Kiseri`
/// that `dialect` builds on that driver.
pub(crate) async fn seeded(variable: &str, profile: Profile, dialect: fn(MysqlDriver) -> Kiseri) -> Fixture {
    let base = std::env::var(variable)
        .unwrap_or_else(|_| panic!("{variable} must point at the test server (see .env.example)"));
    let name = format!("kiseri_cf_{}_{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst));

    let mut conn = mysql_async::Conn::new(opts(&base)).await.unwrap();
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
    let db = dialect(driver.clone());
    Fixture::new(
        db,
        driver,
        profile,
        Database {
            base,
            name: name.clone(),
        },
    )
    .in_schema(name)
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
                    let mut conn = mysql_async::Conn::new(opts(&base)).await.unwrap();
                    let _ = conn.query_drop(format!("drop database if exists `{name}`")).await;
                    let _ = conn.disconnect().await;
                });
        })
        .join()
        .unwrap();
    }
}
