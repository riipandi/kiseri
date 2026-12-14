---
title: Testing a driver
description: "Run the conformance suite from kiseri-conformance against a new driver: the Harness you write, the Profile that records intended differences, and the seed."
---

# Testing a driver

:::warning Unreleased
The suite exists in the repository and can change before v0.1.0. See [Building your driver](/guide/drivers/building).
:::

Do not write your own tests for what every driver must do. `kiseri-conformance` is the behavior suite that `kiseri-sqlite` and `kiseri-postgres` run: queries, values, error kinds, transactions, streams, cancellation, schema builders, introspection, and the migrator. It depends on `kiseri` only, so it names no dialect, and a driver crate of yours runs it the same way.

The crate is not published (`publish = false`), so a driver crate depends on it by path, from a checkout of the repository, as a development dependency:

```toml
[dev-dependencies]
kiseri-conformance = { path = "../kiseri/crates/kiseri-conformance" }
```

## What you write

You implement the `Harness` trait on a type in `tests/conformance.rs`, and call the `conformance_tests!` macro with it. The macro turns each case into one `#[test]` in a `conformance` module.

| `Harness` item | What it does |
| --- | --- |
| `profile()` | Returns your driver's `Profile`: its intended differences |
| `block_on(future)` | Runs a future to completion on your driver's runtime. A driver that needs no runtime can poll with a small `block_on` of its own |
| `seeded()` | Returns a `Fixture` over a fresh database that already holds the seed. It runs once per case, so the database must be new each time |

The seed is the `house`, `wizard`, and `spell` tables, as SQL for each dialect: `seed::SQLITE` and `seed::POSTGRES`. The suite has no seed for another database, so you run an equivalent of the SQLite or Postgres one as setup statements for yours, and add yours to the crate if you want it shared. The driver holds one connection or a pool of two, and a case relies on no more than that.

This is the SQLite harness, which shows every piece:

```rust
use std::future::Future;
use std::time::Duration;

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
            single_connection: true,
            transaction_settings: false,
            aborts_after_error: false,
            endless_number: "(with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c)",
            slow_number: "(with recursive c(x) as (select 1 union all select x + 1 from c where x < 4000000) select count(*) from c)",
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        common::block_on(future)
    }

    async fn seeded() -> Fixture {
        // A short wait, so a case that finds the connection held fails soon.
        let driver = SqliteDriver::in_memory()
            .unwrap()
            .acquire_timeout(Duration::from_millis(300));
        common::run(&driver, seed::SQLITE).await.unwrap();
        let db = Kiseri::new(SqliteDialect::new(driver.clone()));
        Fixture::new(db, driver, Self::profile(), ())
    }
}

kiseri_conformance::conformance_tests!(Sqlite);
```

`common` is the test crate's own helper module: its `block_on` and a `run` that sends one setup statement through the driver.

## The `Profile`

Where drivers differ on purpose, the difference is a field of `Profile` that a case asserts. A driver says how it differs; it never skips a case.

| Field | Set it to `true` or a value when |
| --- | --- |
| `reports_insert_id` | An insert reports the new row's id in `InsertResult::insert_id` (SQLite does, Postgres does not) |
| `native_value_types` | JSON, UUID, and dates come back as their own `Value` variants rather than as text or bytes (Postgres) |
| `unique_violation_code`, `primary_key_violation_code`, `missing_table_code` | These are the `DatabaseError::code` values your database gives for those failures |
| `single_connection` | The outer `Kiseri` finds no connection while a transaction holds the only one, and fails with `ConnectionBusy` after the driver's timeout |
| `transaction_settings` | `set_isolation_level` and `set_access_mode` reach the database, so a read-only transaction refuses writes |
| `aborts_after_error` | A failed statement leaves the transaction unusable until a rollback, and a commit returns `TransactionAborted` |
| `endless_number`, `slow_number` | Dialect text: a scalar subquery that never returns, and one that returns after a moment. The cancellation cases use them |

A difference that has no field here is a question for the suite, not a reason to skip a case.

## Running it

The suite runs with an ordinary `cargo test`. The value cases (`json_round_trips`, `uuid_round_trips`, `dates_and_timestamps_round_trip`) are generated only when your driver crate has a Cargo feature of that name, which is why the driver crate forwards `json`, `uuid`, and `jiff` to `kiseri`.

To see which cases a driver fails, read the test names: each says what it checks, such as `a_dropped_long_query_is_interrupted` or `a_unique_violation_maps_to_its_kind`. The cases cover the contracts of [the driver](/guide/drivers/building/driver): transactions that roll back when dropped, streams that end on an error, error kinds, and cancellation.
