//! Timings of the Postgres hot path: one statement repeated through the driver with its statement
//! cache on and off, and the same statement on a plain client, prepared once and prepared on every
//! run. They only print and need `DATABASE_URL`; `just bench` runs them.

#![cfg(all(feature = "driver", feature = "runtime-tokio"))]

mod common;

use std::hint::black_box;
use std::time::{Duration, Instant};

use common::Fixture;
use kiseri_postgres::TokioRuntime;

const RUNS: u32 = 2_000;

fn per_run(total: Duration) -> String {
    format!("{:>9.2} us", total.as_secs_f64() * 1e6 / f64::from(RUNS))
}

#[tokio::test]
#[ignore = "a timing, run by `just bench`; needs DATABASE_URL"]
async fn time_one_statement_repeated() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let query = || db.select_from("wizard").select("first_name").and_where("id", "=", 1);

    black_box(query().execute().await.unwrap());
    let start = Instant::now();
    for _ in 0..RUNS {
        black_box(query().execute().await.unwrap());
    }
    let through_driver = start.elapsed();

    let uncached = Fixture::with_builder(TokioRuntime::new(), 8, Duration::from_millis(300), &[], |builder| {
        builder.statement_cache_size(0)
    })
    .await;
    uncached
        .batch("create table wizard (id int4 primary key, first_name text); insert into wizard values (1, 'Harry')")
        .await;
    let query = || {
        uncached
            .db
            .select_from("wizard")
            .select("first_name")
            .and_where("id", "=", 1)
    };
    black_box(query().execute().await.unwrap());
    let start = Instant::now();
    for _ in 0..RUNS {
        black_box(query().execute().await.unwrap());
    }
    let driver_uncached = start.elapsed();

    let client = fixture.client().await;
    let statement = client
        .prepare(r#"select "first_name" from "wizard" where "id" = $1"#)
        .await
        .unwrap();
    black_box(client.query(&statement, &[&1_i32]).await.unwrap());
    let start = Instant::now();
    for _ in 0..RUNS {
        black_box(client.query(&statement, &[&1_i32]).await.unwrap());
    }
    let prepared_once = start.elapsed();

    // `query` with the text prepares it first, so this is the prepare round trip with no driver.
    let sql = r#"select "first_name" from "wizard" where "id" = $1"#;
    let start = Instant::now();
    for _ in 0..RUNS {
        black_box(client.query(sql, &[&1_i32]).await.unwrap());
    }
    let prepared_each_run = start.elapsed();

    println!(
        "postgres one statement  driver {}  driver, cache off {}  client, prepared each run {}  client, prepared once {}",
        per_run(through_driver),
        per_run(driver_uncached),
        per_run(prepared_each_run),
        per_run(prepared_once)
    );
}
