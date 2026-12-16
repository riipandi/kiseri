//! Each connection keeps the statements it prepared, up to the builder's size. The server's own
//! list (`pg_prepared_statements`, read from the same session) shows what is held: a pool of one
//! connection makes every query and every look share a session.
//!
//! Ignored by default; `just test-pg` runs them with `--include-ignored`.

#![cfg(all(feature = "driver", any(feature = "runtime-tokio", feature = "runtime-smol")))]

mod common;

use std::time::Duration;

#[cfg(feature = "runtime-tokio")]
use kiseri::Result;
use kiseri::driver::Driver;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::sql::AssertSqlSafe;
use kiseri::{CompiledQuery, QueryId};
#[cfg(feature = "runtime-tokio")]
use kiseri_postgres::TokioRuntime;
use kiseri_postgres::{PostgresDriver, Runtime};

use common::Fixture;

async fn fixture_on(runtime: impl Runtime, size: usize) -> Fixture {
    let wait = Duration::from_millis(300);
    Fixture::with_builder(runtime, 1, wait, &[SEED], |builder| builder.statement_cache_size(size)).await
}

#[cfg(feature = "runtime-tokio")]
async fn fixture(size: usize) -> Fixture {
    fixture_on(TokioRuntime::new(), size).await
}

const SEED: &str = "
    create table wizard (id int4 primary key, first_name text not null, last_name text not null);
    insert into wizard values (1, 'Harry', 'Potter'), (2, 'Hermione', 'Granger');";

fn raw(sql: &str) -> CompiledQuery {
    CompiledQuery {
        sql: sql.to_owned(),
        parameters: Vec::new(),
        query: RootNode::Raw(RawNode::new(AssertSqlSafe(sql.to_owned()), Vec::new())),
        query_id: QueryId::new(),
    }
}

/// The statements the connection's session holds, other than the one that asks.
async fn held(driver: &PostgresDriver) -> Vec<String> {
    let mut connection = driver.acquire_connection().await.unwrap();
    let result = connection
        .execute_query(&raw("select statement from pg_prepared_statements"))
        .await
        .unwrap();
    driver.release_connection(connection).await.unwrap();
    result
        .rows
        .iter()
        .map(|row| row.get::<String>("statement").unwrap())
        .filter(|sql| !sql.contains("pg_prepared_statements"))
        .collect()
}

async fn a_repeated_statement_is_prepared_once(fixture: Fixture) {
    for id in [1, 2, 1] {
        let rows = fixture
            .db
            .select_from("wizard")
            .select("first_name")
            .and_where("id", "=", id)
            .execute()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
    }
    assert_eq!(
        held(&fixture.driver).await,
        [r#"select "first_name" from "wizard" where "id" = $1"#]
    );
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_repeated_statement_is_prepared_once_on_tokio() {
    a_repeated_statement_is_prepared_once(fixture(100).await).await;
}

#[cfg(feature = "runtime-smol")]
#[test]
#[ignore = "needs DATABASE_URL"]
fn a_repeated_statement_is_prepared_once_on_smol() {
    async_io::block_on(async {
        a_repeated_statement_is_prepared_once(fixture_on(kiseri_postgres::SmolRuntime::new(), 100).await).await;
    });
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn the_cache_never_holds_more_than_its_size() {
    let fixture = fixture(3).await;
    for n in 0..8 {
        let mut connection = fixture.driver.acquire_connection().await.unwrap();
        connection
            .execute_query(&raw(&format!("select {n} as spell")))
            .await
            .unwrap();
        fixture.driver.release_connection(connection).await.unwrap();
        // The look-up itself takes a slot, so at most size - 1 others remain.
        assert!(held(&fixture.driver).await.len() <= 3, "after statement {n}");
    }
    let remaining = held(&fixture.driver).await;
    assert_eq!(remaining.len(), 2, "{remaining:?}");
    assert!(remaining.contains(&"select 7 as spell".to_owned()), "{remaining:?}");
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_cache_of_zero_prepares_each_run_and_keeps_nothing() {
    let fixture = fixture(0).await;
    for _ in 0..3 {
        let rows = fixture.db.select_from("wizard").select_all().execute().await.unwrap();
        assert_eq!(rows.len(), 2);
    }
    assert!(held(&fixture.driver).await.is_empty());
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_statement_the_schema_outgrew_is_prepared_again_outside_a_transaction() -> Result<()> {
    let fixture = fixture(100).await;
    let query = || fixture.db.select_from("wizard").select_all();
    assert_eq!(query().execute().await?[0].columns().len(), 3);

    // Another session changes the table, so this connection's cached `select *` is stale.
    fixture.batch("alter table wizard add column house text").await;
    let rows = query().execute().await?;
    assert_eq!(rows[0].columns().len(), 4);
    assert_eq!(query().execute().await?.len(), 2);
    Ok(())
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_stale_statement_fails_a_transaction_once_and_then_works() -> Result<()> {
    let fixture = fixture(100).await;
    let query = || fixture.db.select_from("wizard").select_all();
    query().execute().await?;
    fixture.batch("alter table wizard add column house text").await;

    let inside = fixture
        .db
        .transaction()
        .execute(async |tx| tx.select_from("wizard").select_all().execute().await)
        .await;
    assert!(inside.is_err(), "the transaction is aborted by the stale statement");

    assert_eq!(query().execute().await?[0].columns().len(), 4);
    let again = fixture
        .db
        .transaction()
        .execute(async |tx| tx.select_from("wizard").select_all().execute().await)
        .await?;
    assert_eq!(again.len(), 2);
    Ok(())
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_schema_change_through_the_connection_clears_its_statements() -> Result<()> {
    let fixture = fixture(100).await;
    fixture.db.select_from("wizard").select_all().execute().await?;
    assert_eq!(held(&fixture.driver).await.len(), 1);
    fixture
        .db
        .schema()
        .alter_table("wizard")
        .add_column("house", "text")
        .execute()
        .await?;
    assert!(held(&fixture.driver).await.is_empty());
    Ok(())
}
