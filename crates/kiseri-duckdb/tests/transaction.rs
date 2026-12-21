//! Transactions on DuckDB: the commit and the rollback, `read only`, the abort that DuckDB 2.0
//! applies to every error, and what the adapter refuses.

#![cfg(feature = "driver")]

mod common;

use kiseri::driver::Driver;
use kiseri::{AccessMode, Error, IsolationLevel, Kiseri};

use common::{block_on, seeded};

fn count(db: &Kiseri, table: &str) -> usize {
    block_on(db.select_from(table).select("id").execute()).unwrap().len()
}

fn spell(id: i64, name: &str) -> Vec<(&'static str, kiseri::Value)> {
    vec![("id", id.into()), ("name", name.into())]
}

#[test]
fn a_transaction_commits_on_ok_and_rolls_back_on_err() {
    let (_driver, db) = seeded();

    block_on(
        db.transaction()
            .execute(async |trx| trx.insert_into("spell").values(spell(10, "Lumos")).execute().await),
    )
    .unwrap();
    assert_eq!(count(&db, "spell"), 4);

    let result = block_on(db.transaction().execute(async |trx| {
        trx.insert_into("spell").values(spell(11, "Nox")).execute().await?;
        Err::<(), _>(Error::Driver(std::sync::Arc::new(std::io::Error::other("Obliviate"))))
    }));
    assert!(result.is_err());
    assert_eq!(count(&db, "spell"), 4, "the insert went with the transaction");
}

#[test]
fn ddl_is_transactional() {
    let (_driver, db) = seeded();
    let result = block_on(db.transaction().execute(async |trx| {
        kiseri::sql::raw("create table owl (id integer)").execute(trx).await?;
        Err::<(), _>(Error::Driver(std::sync::Arc::new(std::io::Error::other("Obliviate"))))
    }));
    assert!(result.is_err());
    assert!(
        block_on(db.select_from("owl").select_all().execute()).is_err(),
        "the table was rolled back"
    );
}

#[test]
fn a_read_only_transaction_reads_and_refuses_a_write() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().set_access_mode(AccessMode::ReadOnly).execute()).unwrap();
    assert_eq!(block_on(trx.select_from("spell").select("id").execute()).unwrap().len(), 3);
    let error = block_on(trx.insert_into("spell").values(spell(10, "Lumos")).execute()).unwrap_err();
    assert!(error.to_string().contains("read-only"), "{error}");
    // The refused write aborted the transaction, as every error does.
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn an_error_aborts_the_transaction_and_a_commit_reports_it() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell(10, "Lumos")).execute()).unwrap();

    let failed = block_on(trx.insert_into("spell").values(spell(1, "Duplicate")).execute());
    assert!(matches!(failed, Err(Error::Database(_))));
    // DuckDB refuses every later statement until the rollback.
    let refused = block_on(trx.select_from("spell").select_all().execute());
    assert!(refused.unwrap_err().to_string().contains("aborted"));
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert!(trx.is_rolled_back());
    assert_eq!(count(&db, "spell"), 3, "the first insert went with the transaction");
}

#[test]
fn a_rollback_after_an_error_ends_the_aborted_transaction() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell(10, "Lumos")).execute()).unwrap();
    assert!(block_on(trx.insert_into("spell").values(spell(1, "Duplicate")).execute()).is_err());
    block_on(trx.rollback()).unwrap();
    assert_eq!(count(&db, "spell"), 3);
    block_on(db.insert_into("spell").values(spell(10, "Lumos")).execute()).unwrap();
}

#[test]
fn a_closure_that_swallows_the_error_still_gets_transaction_aborted() {
    let (_driver, db) = seeded();
    let result = block_on(db.transaction().execute(async |trx| {
        let _ = trx.insert_into("spell").values(spell(1, "Duplicate")).execute().await;
        Ok::<_, Error>(())
    }));
    assert!(matches!(result, Err(Error::TransactionAborted)), "{result:?}");
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn a_rolled_back_transaction_leaves_the_connection_usable() {
    let (_driver, db) = seeded();
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell(10, "Lumos")).execute()).unwrap();
    block_on(trx.rollback()).unwrap();
    assert_eq!(count(&db, "spell"), 3);
    block_on(db.insert_into("spell").values(spell(10, "Lumos")).execute()).unwrap();
    assert_eq!(count(&db, "spell"), 4);
}

#[test]
fn a_connection_dropped_inside_a_transaction_rolls_it_back() {
    let (driver, db) = seeded();
    let mut connection = block_on(driver.acquire_connection()).unwrap();
    block_on(connection.begin_transaction(Default::default())).unwrap();
    drop(connection);
    // The next caller finds no open transaction: a `begin` would fail inside one.
    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell(10, "Lumos")).execute()).unwrap();
    block_on(trx.rollback()).unwrap();
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn isolation_levels_and_savepoints_are_refused_before_any_sql_is_sent() {
    let (_driver, db) = seeded();

    let error = block_on(
        db.transaction()
            .set_isolation_level(IsolationLevel::Serializable)
            .execute(async |trx| trx.select_from("spell").select_all().execute().await),
    )
    .unwrap_err();
    assert!(matches!(error, Error::UnsupportedClause { .. }), "{error:?}");

    let trx = block_on(db.start_transaction().execute()).unwrap();
    let error = block_on(trx.savepoint("sp")).unwrap_err();
    assert!(matches!(error, Error::UnsupportedClause { .. }), "{error:?}");
    // The refusal sent nothing, so the transaction is still good.
    assert_eq!(block_on(trx.select_from("spell").select("id").execute()).unwrap().len(), 3);
    block_on(trx.commit()).unwrap();
}
