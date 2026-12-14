//! The shared behavior suite on in-memory SQLite.

#![cfg(feature = "driver")]

mod common;

use std::future::Future;

use kiseri::Kiseri;
use kiseri_conformance::{Fixture, Harness, Profile, seed};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

struct Sqlite;

impl Harness for Sqlite {
    fn profile() -> Profile {
        Profile {
            reports_insert_id: true,
            native_value_types: false,
            unique_violation_code: "2067",
            primary_key_violation_code: "1555",
            missing_table_code: "1",
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        common::block_on(future)
    }

    async fn seeded() -> Fixture {
        let driver = SqliteDriver::in_memory().unwrap();
        common::run(&driver, seed::SQLITE).await.unwrap();
        Fixture::new(Kiseri::new(SqliteDialect::new(driver)), Self::profile(), ())
    }
}

kiseri_conformance::conformance_tests!(Sqlite);
