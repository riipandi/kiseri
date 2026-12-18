//! Shared setup: a `block_on`, raw statements, and a database seeded with the wizard, house, and
//! spell tables.

#![allow(dead_code)]

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, Kiseri, QueryId, Result};
use kiseri_conformance::seed;
use kiseri_sqlite::SqliteDialect;
use kiseri_turso::TursoDriver;

/// Runs a future to completion on the current thread; the tests need no async runtime.
pub(crate) fn block_on<T>(future: impl Future<Output = T>) -> T {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => thread::park(),
        }
    }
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

/// Runs raw statements on the driver's connection.
pub(crate) async fn run(driver: &TursoDriver, statements: &[&'static str]) -> Result<()> {
    let mut connection = driver.acquire_connection().await?;
    for sql in statements {
        connection.execute_query(&raw(sql)).await?;
    }
    driver.release_connection(connection).await
}

/// An in-memory database with the seed, and a `Kiseri` on a clone of its driver.
pub(crate) fn seeded() -> (TursoDriver, Kiseri) {
    let driver = block_on(TursoDriver::in_memory()).unwrap();
    block_on(run(&driver, seed::SQLITE)).unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver.clone()));
    (driver, db)
}
