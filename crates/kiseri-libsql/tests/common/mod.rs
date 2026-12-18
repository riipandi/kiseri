//! Shared setup: one namespace of the `libsql-server` of `just test-libsql` per case, with the seed
//! loaded, and a driver on it.
//!
//! The namespace is created and deleted through the server's admin API (`--enable-namespaces`), and
//! the driver reaches it with the `x-namespace` header. The addresses come from `KISERI_LIBSQL_URL`
//! (default `http://127.0.0.1:8080`) and `KISERI_LIBSQL_ADMIN_URL` (default `http://127.0.0.1:8081`).

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, Kiseri, QueryId, Result};
use kiseri_conformance::seed;
use kiseri_libsql::{LibsqlDialect, LibsqlDriver, LibsqlDriverBuilder};

pub(crate) fn server_url() -> String {
    std::env::var("KISERI_LIBSQL_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".to_owned())
}

fn admin_address() -> String {
    let url = std::env::var("KISERI_LIBSQL_ADMIN_URL").unwrap_or_else(|_| "http://127.0.0.1:8081".to_owned());
    url.trim_start_matches("http://").trim_end_matches('/').to_owned()
}

/// Sends one request to the admin API with a blocking socket (the namespace calls happen in `Drop`,
/// where no runtime is at hand) and returns the status line's code.
fn admin(method: &str, path: &str) -> u16 {
    let address = admin_address();
    let mut stream = TcpStream::connect(&address).expect("the libsql server's admin port answers");
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let body = if method == "POST" { "{}" } else { "" };
    write!(
        stream,
        "{method} {path} HTTP/1.0\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0)
}

/// A namespace that exists for one case and is deleted when the value drops.
pub(crate) struct Namespace(pub(crate) String);

impl Namespace {
    pub(crate) fn create() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!("kiseri-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst));
        let status = admin("POST", &format!("/v1/namespaces/{name}/create"));
        assert_eq!(status, 200, "creating the namespace {name}");
        Self(name)
    }
}

impl Drop for Namespace {
    fn drop(&mut self) {
        let _ = admin("DELETE", &format!("/v1/namespaces/{}", self.0));
    }
}

/// A `libsql::Database` in `namespace`, over plain HTTP.
pub(crate) async fn database(namespace: &str) -> libsql::Database {
    let mut connector = hyper::client::HttpConnector::new();
    connector.set_nodelay(true);
    libsql::Builder::new_remote(server_url(), String::new())
        .namespace(namespace)
        .connector(connector)
        .build()
        .await
        .expect("a remote database builds without I/O")
}

/// A driver builder on `namespace`, with a pool of two and a wait of one second, as the other pooled
/// drivers' suites use.
pub(crate) async fn builder(namespace: &str) -> LibsqlDriverBuilder {
    LibsqlDriver::with_database(database(namespace).await)
        .max_size(2)
        .wait_timeout(Duration::from_secs(1))
}

/// A statement as written, with no parameters: what a migration or a seed script would run.
pub(crate) fn raw(sql: &'static str) -> CompiledQuery {
    CompiledQuery {
        sql: sql.to_owned(),
        parameters: Vec::new(),
        query: RootNode::Raw(RawNode::new(sql, Vec::new())),
        query_id: QueryId::new(),
    }
}

/// Runs raw statements on one connection of the driver.
pub(crate) async fn run(driver: &LibsqlDriver, statements: &[&'static str]) -> Result<()> {
    let mut connection = driver.acquire_connection().await?;
    for sql in statements {
        connection.execute_query(&raw(sql)).await?;
    }
    driver.release_connection(connection).await
}

/// A namespace with the seed, a driver on it, and a `Kiseri` over that driver. `namespace` is last,
/// so it is deleted after the connections are gone.
pub(crate) struct Seeded {
    pub(crate) db: Kiseri,
    pub(crate) driver: LibsqlDriver,
    pub(crate) namespace: Namespace,
}

pub(crate) async fn seeded() -> Seeded {
    seeded_with(|builder| builder).await
}

pub(crate) async fn seeded_with(configure: impl FnOnce(LibsqlDriverBuilder) -> LibsqlDriverBuilder) -> Seeded {
    let namespace = Namespace::create();
    let driver = configure(builder(&namespace.0).await).build().await.unwrap();
    run(&driver, seed::SQLITE).await.unwrap();
    let db = Kiseri::new(LibsqlDialect::new(driver.clone()));
    Seeded { db, driver, namespace }
}
