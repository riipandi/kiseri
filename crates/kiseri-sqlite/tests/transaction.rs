//! Transactions that SQLite ends on its own (`on conflict rollback`), on an in-memory database. The
//! shared suite covers the rest.

#![cfg(feature = "driver")]

mod common;

use kiseri::{Error, Kiseri};

use common::{block_on, run, seeded};

fn count(db: &Kiseri, table: &str) -> usize {
    block_on(db.select_from(table).select("id").execute()).unwrap().len()
}

fn spell(name: &str) -> Vec<(&'static str, kiseri::Value)> {
    vec![("name", name.into())]
}

#[test]
fn a_transaction_that_sqlite_ends_on_its_own_is_aborted() {
    let (driver, db) = seeded();
    block_on(run(&driver, &["create table owl (name text primary key on conflict rollback)"])).unwrap();
    block_on(db.insert_into("owl").values(spell("Hedwig")).execute()).unwrap();

    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values(spell("Lumos")).execute()).unwrap();
    // `on conflict rollback` makes SQLite end the whole transaction.
    let failed = block_on(trx.insert_into("owl").values(spell("Hedwig")).execute());
    assert!(matches!(failed, Err(Error::Database(_))), "the database's own error comes back");
    assert!(trx.is_rolled_back());
    assert!(matches!(
        block_on(trx.select_from("spell").select_all().execute()),
        Err(Error::TransactionAborted)
    ));
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert_eq!(count(&db, "spell"), 3, "the first insert went with the transaction");
}

#[test]
fn a_commit_after_sqlite_ended_the_transaction_returns_aborted() {
    let (driver, db) = seeded();
    block_on(run(&driver, &["create table owl (name text primary key on conflict rollback)"])).unwrap();
    block_on(db.insert_into("owl").values(spell("Hedwig")).execute()).unwrap();
    let result = block_on(db.transaction().execute(async |trx| {
        // The closure swallows the error that ended the transaction.
        let _ = trx.insert_into("owl").values(spell("Hedwig")).execute().await;
        Ok::<_, Error>(())
    }));
    assert!(matches!(result, Err(Error::TransactionAborted)));
}

#[test]
fn a_closure_transaction_accepts_every_level_and_mode_and_ignores_them() {
    use kiseri::{AccessMode, IsolationLevel};

    let (_driver, db) = seeded();
    let levels = [
        IsolationLevel::ReadUncommitted,
        IsolationLevel::ReadCommitted,
        IsolationLevel::RepeatableRead,
        IsolationLevel::Serializable,
        IsolationLevel::Snapshot,
    ];
    for (n, level) in levels.into_iter().enumerate() {
        // Even a read-only transaction takes the write: SQLite has neither setting.
        let name = format!("Lumos {n}");
        block_on(
            db.transaction()
                .set_isolation_level(level)
                .set_access_mode(AccessMode::ReadOnly)
                .execute(async |trx| trx.insert_into("spell").values(spell(&name)).execute().await),
        )
        .unwrap();
    }
    assert_eq!(count(&db, "spell"), 3 + levels.len());
}
