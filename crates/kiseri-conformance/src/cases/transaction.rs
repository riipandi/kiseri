//! Transactions, savepoints, and pinned connections.

#![allow(missing_docs)]

use std::cell::Cell;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::{Duration, Instant};

use kiseri::{AccessMode, Error, IsolationLevel, QueryCreator, Value};

use super::refuses_transactions;
use crate::Fixture;

async fn count(db: &QueryCreator, table: &str) -> usize {
    db.select_from(table).select("id").execute().await.unwrap().len()
}

/// A savepoint command or an isolation level the database lacks fails with a refused clause, before
/// any SQL reaches the database.
fn is_refused<T>(result: &kiseri::Result<T>) -> bool {
    matches!(result, Err(Error::UnsupportedClause { .. }))
}

fn spell(name: &str) -> Vec<(&'static str, Value)> {
    vec![("name", name.into())]
}

pub async fn a_transaction_commits_on_ok_and_returns_the_value(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let id =
        f.db.transaction()
            .execute(async |trx| {
                let insert = trx.insert_into("spell").values(spell("Lumos"));
                let id = if f.profile.returning_insert {
                    insert
                        .returning("id")
                        .execute_take_first_or_throw()
                        .await?
                        .get::<i64>("id")?
                } else {
                    insert
                        .execute_result()
                        .await?
                        .insert_id
                        .expect("the driver reports the insert id")
                };
                trx.insert_into("spell").values(spell("Nox")).execute().await?;
                Ok::<_, Error>(id)
            })
            .await
            .unwrap();
    assert_eq!(id, 4);
    assert_eq!(count(&f.db, "spell").await, 5);
}

pub async fn a_transaction_rolls_back_on_err_and_returns_the_error(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let result =
        f.db.transaction()
            .execute(async |trx| {
                trx.insert_into("spell").values(spell("Lumos")).execute().await?;
                // The second insert breaks the unique name.
                trx.insert_into("spell").values(spell("Lumos")).execute().await?;
                Ok::<_, Error>(())
            })
            .await;
    assert!(matches!(result, Err(Error::Database(_))));
    assert_eq!(count(&f.db, "spell").await, 3);
}

pub async fn a_user_error_rolls_back_too(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    #[derive(Debug)]
    enum SpellError {
        Database,
        Forbidden,
    }
    impl From<Error> for SpellError {
        fn from(_: Error) -> Self {
            Self::Database
        }
    }
    let result =
        f.db.transaction()
            .execute(async |trx| {
                trx.insert_into("spell").values(spell("Crucio")).execute().await?;
                Err::<(), _>(SpellError::Forbidden)
            })
            .await;
    assert!(matches!(result, Err(SpellError::Forbidden)));
    assert_eq!(count(&f.db, "spell").await, 3);
}

pub async fn nested_savepoints_roll_back_to_the_right_point(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    if !f.profile.savepoints {
        // The refusal comes before the database, so the transaction goes on.
        assert!(is_refused(&trx.savepoint("one").await));
        assert!(is_refused(&trx.rollback_to_savepoint("one").await));
        assert!(is_refused(&trx.release_savepoint("one").await));
        trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
        trx.commit().await.unwrap();
        assert_eq!(count(&f.db, "spell").await, 4);
        return;
    }
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.savepoint("one").await.unwrap();
    trx.insert_into("spell").values(spell("Nox")).execute().await.unwrap();
    trx.savepoint("two").await.unwrap();
    trx.insert_into("spell").values(spell("Accio")).execute().await.unwrap();
    assert_eq!(count(&trx, "spell").await, 6);

    trx.rollback_to_savepoint("two").await.unwrap();
    assert_eq!(count(&trx, "spell").await, 5);
    trx.release_savepoint("two").await.unwrap();

    trx.rollback_to_savepoint("one").await.unwrap();
    assert_eq!(count(&trx, "spell").await, 4);
    trx.commit().await.unwrap();
    assert_eq!(count(&f.db, "spell").await, 4);
    let names: Vec<String> =
        f.db.select_from("spell")
            .select("name")
            .execute()
            .await
            .unwrap()
            .iter()
            .map(|row| row.get("name").unwrap())
            .collect();
    assert!(names.contains(&"Lumos".to_owned()) && !names.contains(&"Nox".to_owned()));
}

pub async fn a_failed_statement_can_be_undone_with_a_savepoint(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    if !f.profile.savepoints {
        assert!(is_refused(&trx.savepoint("before_the_mistake").await));
        // No savepoint to go back to: the failure leaves a rollback of the whole transaction.
        let failed = trx.insert_into("spell").values(spell("Patronus Charm")).execute().await;
        assert!(matches!(failed, Err(Error::Database(_))));
        trx.rollback().await.unwrap();
        assert_eq!(count(&f.db, "spell").await, 3);
        return;
    }
    trx.savepoint("before_the_mistake").await.unwrap();
    let failed = trx.insert_into("spell").values(spell("Patronus Charm")).execute().await;
    assert!(matches!(failed, Err(Error::Database(_))));
    // Where a failure aborts the transaction, only the savepoint brings it back.
    trx.rollback_to_savepoint("before_the_mistake").await.unwrap();
    trx.commit().await.unwrap();
    assert_eq!(count(&f.db, "spell").await, 4);
}

pub async fn a_savepoint_name_cannot_carry_sql(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    let hostile = r#"x"; drop table spell; --"#;
    if f.profile.savepoints {
        trx.savepoint(hostile).await.unwrap();
        trx.release_savepoint(hostile).await.unwrap();
    } else {
        assert!(is_refused(&trx.savepoint(hostile).await));
        assert!(is_refused(&trx.release_savepoint(hostile).await));
    }
    trx.commit().await.unwrap();
    assert_eq!(count(&f.db, "spell").await, 3);
}

pub async fn transaction_settings_follow_the_profile(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    // The level goes in only where the driver takes one; the access mode goes in everywhere.
    let begin = |level: IsolationLevel, mode: AccessMode| {
        let builder = f.db.start_transaction().set_access_mode(mode);
        if f.profile.isolation_levels {
            builder.set_isolation_level(level).execute()
        } else {
            builder.execute()
        }
    };
    let trx = begin(IsolationLevel::Serializable, AccessMode::ReadOnly).await.unwrap();
    let write = trx.insert_into("spell").values(spell("Lumos")).execute().await;
    if f.profile.transaction_settings {
        // A read-only transaction refuses the write, and a level the database lacks fails the begin.
        assert!(matches!(write, Err(Error::Database(_))));
        drop(trx);
        let snapshot =
            f.db.start_transaction()
                .set_isolation_level(IsolationLevel::Snapshot)
                .execute()
                .await;
        if f.profile.isolation_levels {
            // The database refuses the level, or the driver does before it sends the begin.
            assert!(matches!(snapshot, Err(Error::Database(_) | Error::Driver(_))));
        } else {
            assert!(is_refused(&snapshot));
        }

        let trx = begin(IsolationLevel::RepeatableRead, AccessMode::ReadWrite)
            .await
            .unwrap();
        trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
        trx.commit().await.unwrap();
    } else {
        write.unwrap();
        trx.commit().await.unwrap();
        let snapshot =
            f.db.start_transaction()
                .set_isolation_level(IsolationLevel::Snapshot)
                .execute()
                .await
                .unwrap();
        snapshot.rollback().await.unwrap();
    }
    assert_eq!(count(&f.db, "spell").await, 4);
}

pub async fn a_closure_transaction_follows_the_settings_profile(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let read_only = {
        let builder = f.db.transaction().set_access_mode(AccessMode::ReadOnly);
        let builder = if f.profile.isolation_levels {
            builder.set_isolation_level(IsolationLevel::Serializable)
        } else {
            builder
        };
        builder
            .execute(async |trx| trx.insert_into("spell").values(spell("Lumos")).execute().await)
            .await
    };
    let snapshot =
        f.db.transaction()
            .set_isolation_level(IsolationLevel::Snapshot)
            .execute(async |trx| trx.select_from("spell").select("id").execute().await)
            .await;
    if f.profile.transaction_settings {
        // A read-only transaction refuses the write, and a level the database lacks fails the begin.
        assert!(matches!(read_only, Err(Error::Database(_))));
        if f.profile.isolation_levels {
            assert!(matches!(snapshot, Err(Error::Database(_) | Error::Driver(_))));
        } else {
            assert!(is_refused(&snapshot));
        }
        assert_eq!(count(&f.db, "spell").await, 3);
        let builder = f.db.transaction().set_access_mode(AccessMode::ReadWrite);
        let builder = if f.profile.isolation_levels {
            builder.set_isolation_level(IsolationLevel::RepeatableRead)
        } else {
            builder
        };
        builder
            .execute(async |trx| trx.insert_into("spell").values(spell("Lumos")).execute().await)
            .await
            .unwrap();
    } else {
        read_only.unwrap();
        snapshot.unwrap();
    }
    assert_eq!(count(&f.db, "spell").await, 4);
}

pub async fn a_dropped_uncommitted_transaction_is_rolled_back(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    drop(trx);
    // The same name again: it waits for the rollback where the dropped transaction still holds the
    // name, and fails if the first insert had been committed.
    f.db.insert_into("spell")
        .values(spell("Lumos"))
        .execute()
        .await
        .unwrap();
    assert_eq!(count(&f.db, "spell").await, 4);
}

pub async fn a_dropped_transaction_future_is_rolled_back(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let inserted = Cell::new(false);
    {
        let future = f.db.transaction().execute(async |trx| {
            trx.insert_into("spell").values(spell("Lumos")).execute().await?;
            inserted.set(true);
            std::future::pending::<()>().await;
            Ok::<_, Error>(())
        });
        let mut future = pin!(future);
        poll_fn(|cx| {
            assert!(future.as_mut().poll(cx).is_pending());
            if inserted.get() { Poll::Ready(()) } else { Poll::Pending }
        })
        .await;
    }
    f.db.insert_into("spell")
        .values(spell("Lumos"))
        .execute()
        .await
        .unwrap();
    assert_eq!(count(&f.db, "spell").await, 4);
}

pub async fn a_committed_transaction_refuses_more_use(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.commit().await.unwrap();
    assert!(trx.is_committed() && !trx.is_rolled_back());
    assert!(matches!(
        trx.select_from("spell").select_all().execute().await,
        Err(Error::TransactionCommitted)
    ));
    assert!(matches!(trx.commit().await, Err(Error::TransactionCommitted)));
    assert!(matches!(trx.rollback().await, Err(Error::TransactionCommitted)));
    assert_eq!(count(&f.db, "spell").await, 4);
}

pub async fn a_rolled_back_transaction_refuses_more_use(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    trx.rollback().await.unwrap();
    assert!(trx.is_rolled_back() && !trx.is_committed());
    assert!(matches!(
        trx.select_from("spell").select_all().execute().await,
        Err(Error::TransactionAborted)
    ));
    // Where savepoints are refused, the refusal comes before the transaction's state is read.
    let savepoint = trx.savepoint("s").await;
    if f.profile.savepoints {
        assert!(matches!(savepoint, Err(Error::TransactionAborted)));
    } else {
        assert!(is_refused(&savepoint));
    }
    assert_eq!(count(&f.db, "spell").await, 3);
}

pub async fn a_failed_statement_aborts_the_transaction_where_the_database_says_so(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let trx = f.db.start_transaction().execute().await.unwrap();
    trx.insert_into("spell").values(spell("Lumos")).execute().await.unwrap();
    let failed = trx.insert_into("spell").values(spell("Patronus Charm")).execute().await;
    assert!(matches!(failed, Err(Error::Database(_))));
    if f.profile.aborts_after_error {
        // A bare `COMMIT` would complete as a rollback without an error.
        assert!(matches!(trx.commit().await, Err(Error::TransactionAborted)));
        assert!(trx.is_rolled_back());
        assert!(matches!(
            trx.select_from("spell").select_all().execute().await,
            Err(Error::TransactionAborted)
        ));
        assert_eq!(count(&f.db, "spell").await, 3, "the earlier insert did not commit");
    } else {
        trx.commit().await.unwrap();
        assert_eq!(count(&f.db, "spell").await, 4, "the earlier insert committed");
    }
}

pub async fn a_closure_that_swallows_an_error_commits_only_where_the_transaction_survives(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let result =
        f.db.transaction()
            .execute(async |trx| {
                trx.insert_into("spell").values(spell("Lumos")).execute().await?;
                let _ = trx.insert_into("spell").values(spell("Patronus Charm")).execute().await;
                Ok::<_, Error>(())
            })
            .await;
    if f.profile.aborts_after_error {
        assert!(matches!(result, Err(Error::TransactionAborted)));
        assert_eq!(count(&f.db, "spell").await, 3);
    } else {
        result.unwrap();
        assert_eq!(count(&f.db, "spell").await, 4);
    }
}

pub async fn the_outer_db_inside_a_transaction_follows_the_connection_model(f: &Fixture) {
    if refuses_transactions(f).await {
        return;
    }
    let started = Instant::now();
    let outer =
        f.db.transaction()
            .execute(async |trx| {
                trx.insert_into("spell").values(spell("Lumos")).execute().await?;
                // Kysely hangs here on SQLite; a single connection is held by the transaction.
                let outer = f.db.select_from("spell").select_all().execute().await;
                Ok::<_, Error>(outer)
            })
            .await
            .unwrap();
    if f.profile.single_connection {
        assert!(matches!(outer, Err(Error::ConnectionBusy)));
        assert!(started.elapsed() < Duration::from_secs(5));
    } else {
        assert_eq!(outer.unwrap().len(), 3, "the outer db does not see the uncommitted row");
    }
    assert_eq!(count(&f.db, "spell").await, 4, "the transaction itself committed");
}

pub async fn a_connection_block_pins_one_connection(f: &Fixture) {
    let (inside, outer) =
        f.db.connection(async |conn| {
            // A temporary table lives on the connection that made it.
            let mut owl = conn.schema().create_table("owl");
            if f.profile.temp_tables {
                owl = owl.temporary();
            }
            owl.add_column("name", "text").execute().await?;
            conn.insert_into("owl")
                .values([("name", "Hedwig".into())])
                .execute()
                .await?;
            let inside = conn.select_from("owl").select_all().execute().await?;
            let outer = f.db.select_from("owl").select_all().execute().await;
            conn.schema().drop_table("owl").execute().await?;
            Ok::<_, Error>((inside, outer))
        })
        .await
        .unwrap();
    assert_eq!(inside.len(), 1);
    if f.profile.single_connection {
        assert!(matches!(outer, Err(Error::ConnectionBusy)));
    } else if f.profile.temp_tables {
        // Another connection does not have the table: the block held its own.
        assert!(matches!(outer, Err(Error::Database(_))));
    } else {
        // No connection-bound state: the regular table the block made is the same for every connection.
        assert_eq!(outer.unwrap().len(), 1);
    }
    // The connection went back when the block ended.
    assert_eq!(count(&f.db, "spell").await, 3);
}
