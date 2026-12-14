//! Timings of the SQLite hot path: a statement with one text or blob parameter, through the driver
//! and straight through `rusqlite`. They only print; run them with `just bench`.

#![cfg(feature = "driver")]

mod common;

use std::hint::black_box;
use std::time::{Duration, Instant};

use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::{CompiledQuery, QueryId, Value};
use kiseri_sqlite::SqliteDriver;

use common::block_on;

const SQL: &str = "select typeof(?1) as kind";

fn query(parameter: Value) -> CompiledQuery {
    CompiledQuery {
        sql: SQL.to_owned(),
        parameters: vec![parameter],
        query: RootNode::Raw(RawNode::new(SQL, Vec::new())),
        query_id: QueryId::new(),
    }
}

fn per_run(total: Duration, runs: u32) -> String {
    format!("{:>9.2} us", total.as_secs_f64() * 1e6 / f64::from(runs))
}

/// Times `runs` executions of the statement with `parameter` through the driver, the same through
/// `rusqlite` on a connection of its own, and one clone of the parameter (the copy the driver
/// makes to hand it to the worker thread).
fn time(label: &str, parameter: Value, runs: u32) {
    let driver = SqliteDriver::in_memory().unwrap();
    let query = query(parameter.clone());
    let through_driver = block_on(async {
        let mut connection = driver.acquire_connection().await.unwrap();
        connection.execute_query(&query).await.unwrap();
        let start = Instant::now();
        for _ in 0..runs {
            black_box(connection.execute_query(&query).await.unwrap());
        }
        let elapsed = start.elapsed();
        driver.release_connection(connection).await.unwrap();
        elapsed
    });

    let direct = rusqlite::Connection::open_in_memory().unwrap();
    let run = |connection: &rusqlite::Connection| {
        let mut statement = connection.prepare_cached(SQL).unwrap();
        match &parameter {
            Value::Text(text) => statement.query_row([text], |row| row.get::<_, String>(0)).unwrap(),
            Value::Bytes(bytes) => statement.query_row([bytes], |row| row.get::<_, String>(0)).unwrap(),
            _ => unreachable!(),
        }
    };
    run(&direct);
    let start = Instant::now();
    for _ in 0..runs {
        black_box(run(&direct));
    }
    let through_rusqlite = start.elapsed();

    let start = Instant::now();
    for _ in 0..runs {
        black_box(parameter.clone());
    }
    let clone = start.elapsed();

    println!(
        "sqlite {label:<11} driver {}  rusqlite {}  one clone {}",
        per_run(through_driver, runs),
        per_run(through_rusqlite, runs),
        per_run(clone, runs)
    );
}

#[test]
#[ignore = "a timing, run by `just bench`"]
fn time_parameters_by_size() {
    time("small text", Value::Text("Expecto Patronum".to_owned()), 20_000);
    time("large text", Value::Text("Lumos ".repeat(174_763)), 500);
    time("large blob", Value::Bytes(vec![0x2a; 1 << 20]), 500);
}
