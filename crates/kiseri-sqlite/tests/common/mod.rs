//! Shared setup: a database seeded with the wizard, house, and spell tables, and a `block_on`.

#![allow(dead_code)]

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, Kiseri, QueryId, Result};
use kiseri_sqlite::SqliteDriver;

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
pub(crate) async fn run(driver: &SqliteDriver, statements: &[&'static str]) -> Result<()> {
    let mut connection = driver.acquire_connection().await?;
    for sql in statements {
        connection.execute_query(&raw(sql)).await?;
    }
    driver.release_connection(connection).await
}

pub(crate) const SCHEMA: &[&str] = &[
    "pragma foreign_keys = on",
    "create table house (id integer primary key, name text not null unique, founder text)",
    "create table wizard (
        id integer primary key,
        first_name text not null,
        last_name text not null,
        house_id integer references house (id),
        year integer check (year > 0),
        unique (first_name, last_name)
    )",
    "create table spell (id integer primary key, name text not null unique, incantation text)",
    "insert into house (id, name, founder) values
        (1, 'Gryffindor', 'Godric Gryffindor'),
        (2, 'Slytherin', 'Salazar Slytherin'),
        (3, 'Hufflepuff', 'Helga Hufflepuff'),
        (4, 'Ravenclaw', 'Rowena Ravenclaw')",
    "insert into wizard (id, first_name, last_name, house_id, year) values
        (1, 'Harry', 'Potter', 1, 5),
        (2, 'Hermione', 'Granger', 1, 5),
        (3, 'Draco', 'Malfoy', 2, 5),
        (4, 'Luna', 'Lovegood', 4, 4),
        (5, 'Cedric', 'Diggory', 3, 6),
        (6, 'Albus', 'Dumbledore', 1, null)",
    "insert into spell (id, name, incantation) values
        (1, 'Patronus Charm', 'Expecto Patronum'),
        (2, 'Disarming Charm', 'Expelliarmus'),
        (3, 'Killing Curse', null)",
];

/// An in-memory database with the seed, and a `Kiseri` on a clone of its driver.
pub(crate) fn seeded() -> (SqliteDriver, Kiseri) {
    let driver = SqliteDriver::in_memory().unwrap();
    block_on(run(&driver, SCHEMA)).unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver.clone()));
    (driver, db)
}
