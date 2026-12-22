//! What the driver does against a real SQL Server (`MSSQL_URL`, see `.env.example`): counts and
//! values, transactions and their isolation levels, savepoints, streaming, errors, what the
//! server sees when a query is dropped, and the migration lock. Each test makes its own tables,
//! named for the test, and drops them.
//!
//! Ignored by default; run them with `cargo test -p kiseri-mssql --all-features -- --include-ignored`.

#![cfg(feature = "driver")]

use std::future::poll_fn;
use std::pin::pin;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::dialect::DialectAdapter;
use kiseri::driver::{AccessMode, IsolationLevel};
use kiseri::sql::{self, AssertSqlSafe};
use kiseri::{CancelStrategy, DatabaseErrorKind, Error, Kiseri, Value};
use kiseri_mssql::{MssqlAdapter, MssqlDialect, MssqlDriver, MssqlError};

fn url() -> String {
    std::env::var("MSSQL_URL").expect("MSSQL_URL must point at the test database (see .env.example)")
}

fn kiseri_with(max_size: usize) -> Kiseri {
    kiseri_cancelling(max_size, CancelStrategy::CancelQuery)
}

fn kiseri_cancelling(max_size: usize, strategy: CancelStrategy) -> Kiseri {
    let driver = MssqlDriver::builder(&url())
        .max_size(max_size)
        .wait_timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    Kiseri::new(MssqlDialect::new(driver).cancel_strategy(strategy))
}

async fn kiseri(max_size: usize) -> Kiseri {
    kiseri_with(max_size)
}

async fn run(db: &Kiseri, statement: &'static str) {
    sql::raw(statement).execute(db).await.unwrap();
}

/// Makes `table` fresh: dropped, then created by `ddl`, and dropped again when the test ends.
struct Table(&'static str);

impl Table {
    async fn new(db: &Kiseri, name: &'static str, ddl: &'static str) -> Self {
        run(db, Box::leak(format!("drop table if exists {name}").into_boxed_str())).await;
        run(db, ddl).await;
        Self(name)
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        let name = self.0;
        // From a thread of its own: the test's runtime may be shutting down.
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    let db = kiseri_with(1);
                    let _ = sql::raw(AssertSqlSafe(format!("drop table if exists {name}")))
                        .execute(&db)
                        .await;
                });
        })
        .join()
        .unwrap();
    }
}

async fn one_i64(db: &Kiseri, statement: &'static str) -> i64 {
    sql::raw(statement).execute(db).await.unwrap()[0]
        .get::<i64>("n")
        .unwrap()
}

async fn count(db: &Kiseri, table: &'static str) -> usize {
    db.select_from(table).select("id").execute().await.unwrap().len()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn counts_and_values_round_trip() {
    let db = kiseri(2).await;
    let _table = Table::new(
        &db,
        "smoke_wizard",
        "create table smoke_wizard (id int identity primary key, name nvarchar(40) not null unique, \
         power decimal(6, 2), ratio float, note nvarchar(max), raw_bytes varbinary(8), flag bit, cash money)",
    )
    .await;

    let inserted = db
        .insert_into("smoke_wizard")
        .values(vec![
            vec![
                ("name", Value::from("Harry")),
                ("power", "9.50".into()),
                ("ratio", 0.25.into()),
                ("flag", true.into()),
                ("cash", "12.5".into()),
            ],
            vec![
                ("name", "Hermione".into()),
                ("power", "10.00".into()),
                ("ratio", 1.5.into()),
                ("flag", false.into()),
                ("cash", "1.25".into()),
            ],
            vec![
                ("name", "Luna".into()),
                ("power", Value::Null),
                ("ratio", Value::Null),
                ("flag", Value::Null),
                ("cash", Value::Null),
            ],
        ])
        .execute_result()
        .await
        .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(3));
    assert_eq!(inserted.insert_id, None, "SQL Server reports no insert id; `output` does");

    let updated = db
        .update_table("smoke_wizard")
        .set("power", "9.50")
        .and_where("name", "=", "Harry")
        .execute_result()
        .await
        .unwrap();
    assert_eq!(updated.num_updated_rows, 1);

    let rows = db
        .select_from("smoke_wizard")
        .select_all()
        .order_by("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].get::<i64>("id").unwrap(), 1);
    assert_eq!(rows[0].get::<String>("name").unwrap(), "Harry");
    assert_eq!(rows[0].get::<String>("power").unwrap(), "9.50");
    assert_eq!(rows[0].get::<f64>("ratio").unwrap(), 0.25);
    assert!(rows[0].get::<bool>("flag").unwrap());
    assert_eq!(rows[0].get::<String>("cash").unwrap(), "12.5000");
    assert_eq!(rows[2].get::<Option<String>>("power").unwrap(), None);
    assert_eq!(rows[2].get::<Option<bool>>("flag").unwrap(), None);

    // `output` returns the generated ids.
    let ids = db
        .insert_into("smoke_wizard")
        .values([("name", Value::from("Neville"))])
        .returning("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(ids[0].get::<i64>("id").unwrap(), 4);

    // Text with a quote, a backslash, and a multi-byte character is bound, not written.
    let name = "O'Brien \\ Dumbledore \u{1F9D9}";
    db.insert_into("smoke_wizard")
        .values([("name", Value::from(name))])
        .execute()
        .await
        .unwrap();
    let back = db
        .select_from("smoke_wizard")
        .select("name")
        .and_where("name", "=", name)
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(back.get::<String>("name").unwrap(), name);

    // Text past 4000 characters takes `nvarchar(max)`.
    let long = "Accio ".repeat(1000);
    db.insert_into("smoke_wizard")
        .values([("name", Value::from("Hedwig")), ("note", Value::from(long.as_str()))])
        .execute()
        .await
        .unwrap();
    let note = db
        .select_from("smoke_wizard")
        .select("note")
        .and_where("name", "=", "Hedwig")
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(note.get::<String>("note").unwrap(), long);
    db.update_table("smoke_wizard")
        .set("raw_bytes", Value::Bytes(vec![0, 255, 7]))
        .and_where("name", "=", "Hedwig")
        .execute()
        .await
        .unwrap();
    let bytes = db
        .select_from("smoke_wizard")
        .select("raw_bytes")
        .and_where("name", "=", "Hedwig")
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(bytes.get::<Vec<u8>>("raw_bytes").unwrap(), [0, 255, 7]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_trigger_does_not_change_the_count_of_the_statement() {
    let db = kiseri(1).await;
    let _log = Table::new(&db, "smoke_trigger_log", "create table smoke_trigger_log (n nvarchar(10))").await;
    let _table = Table::new(
        &db,
        "smoke_trigger",
        "create table smoke_trigger (id int identity primary key, n nvarchar(10))",
    )
    .await;
    // Without parameters the text is not sent with `@params`, which `create trigger` needs.
    run(
        &db,
        "create trigger smoke_trigger_after on smoke_trigger after insert as \
         insert into smoke_trigger_log select n from inserted; insert into smoke_trigger_log select n from inserted",
    )
    .await;
    let inserted = db
        .insert_into("smoke_trigger")
        .values(vec![
            vec![("n", Value::from("a"))],
            vec![("n", "b".into())],
            vec![("n", "c".into())],
        ])
        .execute_result()
        .await
        .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(3));
}

#[cfg(feature = "uuid")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn uuids_round_trip() {
    let db = kiseri(1).await;
    let _table = Table::new(
        &db,
        "smoke_uuid",
        "create table smoke_uuid (id int primary key, token uniqueidentifier)",
    )
    .await;
    let token = uuid::Uuid::parse_str("a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11").unwrap();
    db.insert_into("smoke_uuid")
        .values([("id", Value::I64(1)), ("token", Value::Uuid(token))])
        .execute()
        .await
        .unwrap();
    let row = db
        .select_from("smoke_uuid")
        .select("token")
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<uuid::Uuid>("token").unwrap(), token);
}

#[cfg(feature = "json")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn json_travels_as_text() {
    let db = kiseri(1).await;
    let _table = Table::new(
        &db,
        "smoke_json",
        "create table smoke_json (id int primary key, doc nvarchar(max))",
    )
    .await;
    let doc = serde_json::json!({"house": "Ravenclaw", "wands": [1, 2]});
    db.insert_into("smoke_json")
        .values([("id", Value::I64(1)), ("doc", Value::Json(doc.clone()))])
        .execute()
        .await
        .unwrap();
    let row = db
        .select_from("smoke_json")
        .select("doc")
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<serde_json::Value>("doc").unwrap(), doc);
}

#[cfg(feature = "jiff")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn dates_times_and_timestamps_round_trip() {
    let db = kiseri(1).await;
    let _table = Table::new(
        &db,
        "smoke_dates",
        "create table smoke_dates (id int primary key, d date, t time(3), dt datetime2(6), ts datetimeoffset(6), \
         legacy datetime, small smalldatetime)",
    )
    .await;
    let datetime: jiff::civil::DateTime = "1997-06-26T08:30:15.123456".parse().unwrap();
    let instant: jiff::Timestamp = "1997-06-26T08:30:15.5Z".parse().unwrap();
    db.insert_into("smoke_dates")
        .values([
            ("id", Value::I64(1)),
            ("d", Value::Date(datetime.date())),
            ("t", Value::Time("08:30:15.125".parse().unwrap())),
            ("dt", Value::DateTime(datetime)),
            ("ts", Value::Timestamp(instant)),
            ("legacy", Value::DateTime("2001-09-11T08:46:30".parse().unwrap())),
            ("small", Value::DateTime("2001-09-11T08:46:00".parse().unwrap())),
        ])
        .execute()
        .await
        .unwrap();
    let row = db
        .select_from("smoke_dates")
        .select_all()
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<jiff::civil::Date>("d").unwrap(), datetime.date());
    assert_eq!(row.get::<jiff::civil::Time>("t").unwrap(), "08:30:15.125".parse().unwrap());
    assert_eq!(row.get::<jiff::civil::DateTime>("dt").unwrap(), datetime);
    assert_eq!(row.get::<jiff::Timestamp>("ts").unwrap(), instant);
    assert_eq!(
        row.get::<jiff::civil::DateTime>("legacy").unwrap(),
        "2001-09-11T08:46:30".parse().unwrap()
    );
    assert_eq!(
        row.get::<jiff::civil::DateTime>("small").unwrap(),
        "2001-09-11T08:46:00".parse().unwrap()
    );

    // The ends of the `date` range survive.
    let ends = sql::raw("select cast('0001-01-01' as date) as first, cast('9999-12-31' as date) as last")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(ends[0].get::<jiff::civil::Date>("first").unwrap(), jiff::civil::date(1, 1, 1));
    assert_eq!(
        ends[0].get::<jiff::civil::Date>("last").unwrap(),
        jiff::civil::date(9999, 12, 31)
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn the_session_has_the_settings_filtered_indexes_need() {
    let db = kiseri(1).await;
    let row = sql::raw(
        "select cast(sessionproperty('QUOTED_IDENTIFIER') as int) as quoted, \
         cast(sessionproperty('ANSI_NULLS') as int) as nulls, cast(sessionproperty('ANSI_PADDING') as int) as padding",
    )
    .execute(&db)
    .await
    .unwrap();
    for column in ["quoted", "nulls", "padding"] {
        assert_eq!(row[0].get::<i64>(column).unwrap(), 1, "{column}");
    }
    let _table = Table::new(
        &db,
        "smoke_filtered",
        "create table smoke_filtered (id int primary key, name nvarchar(40))",
    )
    .await;
    run(
        &db,
        "create unique index smoke_filtered_name on smoke_filtered (name) where name is not null",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_transaction_commits_rolls_back_and_keeps_its_savepoints() {
    let db = kiseri(2).await;
    let _table = Table::new(
        &db,
        "smoke_spell",
        "create table smoke_spell (id int identity primary key, name nvarchar(40) not null)",
    )
    .await;

    db.transaction()
        .execute(async |trx| {
            trx.insert_into("smoke_spell")
                .values([("name", Value::from("Lumos"))])
                .execute()
                .await
                .map(drop)
        })
        .await
        .unwrap();
    assert_eq!(count(&db, "smoke_spell").await, 1);

    let failed: Result<(), Error> = db
        .transaction()
        .execute(async |trx| {
            trx.insert_into("smoke_spell")
                .values([("name", Value::from("Nox"))])
                .execute()
                .await?;
            Err(Error::Cancelled)
        })
        .await;
    assert!(matches!(failed, Err(Error::Cancelled)));
    assert_eq!(count(&db, "smoke_spell").await, 1, "the insert was rolled back");

    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("smoke_spell")
        .values([("name", Value::from("Accio"))])
        .execute()
        .await
        .unwrap();
    trx.savepoint("after_accio").await.unwrap();
    trx.insert_into("smoke_spell")
        .values([("name", Value::from("Reparo"))])
        .execute()
        .await
        .unwrap();
    trx.rollback_to_savepoint("after_accio").await.unwrap();
    // The savepoint survives its own rollback, so a second rollback to it works.
    trx.insert_into("smoke_spell")
        .values([("name", Value::from("Incendio"))])
        .execute()
        .await
        .unwrap();
    trx.rollback_to_savepoint("after_accio").await.unwrap();
    // `release` is a no-op: SQL Server has no such statement, and the savepoint stays usable.
    trx.release_savepoint("after_accio").await.unwrap();
    trx.rollback_to_savepoint("after_accio").await.unwrap();
    trx.commit().await.unwrap();
    assert_eq!(count(&db, "smoke_spell").await, 2);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn the_isolation_level_is_set_and_reset_on_a_reused_connection() {
    // One connection: every transaction below runs on the same session.
    let db = kiseri(1).await;
    let level = |db: Kiseri| async move {
        one_i64_named(&db, "select cast(transaction_isolation_level as bigint) as n from sys.dm_exec_sessions where session_id = @@spid")
            .await
    };
    // 1 read uncommitted, 2 read committed, 3 repeatable read, 4 serializable, 5 snapshot.
    for (asked, expected) in [
        (IsolationLevel::ReadUncommitted, 1),
        (IsolationLevel::RepeatableRead, 3),
        (IsolationLevel::Serializable, 4),
        (IsolationLevel::Snapshot, 5),
        (IsolationLevel::ReadCommitted, 2),
    ] {
        let inside = db
            .transaction()
            .set_isolation_level(asked)
            .execute(async |trx| {
                sql::raw("select cast(transaction_isolation_level as bigint) as n from sys.dm_exec_sessions where session_id = @@spid")
                    .execute(trx)
                    .await
            })
            .await
            .unwrap();
        assert_eq!(inside[0].get::<i64>("n").unwrap(), expected, "{asked:?}");
        assert_eq!(level(db.clone()).await, 2, "{asked:?} is reset after the transaction");
    }
    // A transaction that sets no level runs at read committed, whatever the last one left.
    let inside = db
        .transaction()
        .execute(async |trx| {
            sql::raw("select cast(transaction_isolation_level as bigint) as n from sys.dm_exec_sessions where session_id = @@spid")
                .execute(trx)
                .await
        })
        .await
        .unwrap();
    assert_eq!(inside[0].get::<i64>("n").unwrap(), 2);

    // A rolled-back transaction resets it too.
    let failed: Result<(), Error> = db
        .transaction()
        .set_isolation_level(IsolationLevel::Serializable)
        .execute(async |_| Err(Error::Cancelled))
        .await;
    assert!(failed.is_err());
    assert_eq!(level(db.clone()).await, 2);

    // So does a dropped one.
    {
        let _trx = db
            .start_transaction()
            .set_isolation_level(IsolationLevel::Serializable)
            .execute()
            .await
            .unwrap();
    }
    assert_eq!(level(db.clone()).await, 2);

    // SQL Server has no read only transaction; the mode is ignored, as Kysely ignores it.
    let _table = Table::new(
        &db,
        "smoke_owl",
        "create table smoke_owl (id int identity primary key, name nvarchar(40))",
    )
    .await;
    db.transaction()
        .set_access_mode(AccessMode::ReadOnly)
        .execute(async |trx| {
            trx.insert_into("smoke_owl")
                .values([("name", Value::from("Hedwig"))])
                .execute()
                .await
        })
        .await
        .unwrap();
    assert_eq!(count(&db, "smoke_owl").await, 1);
}

async fn one_i64_named(db: &Kiseri, statement: &'static str) -> i64 {
    one_i64(db, statement).await
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn server_errors_map_to_their_kinds_and_never_carry_a_value() {
    let db = kiseri(1).await;
    let _house = Table::new(
        &db,
        "smoke_house",
        "create table smoke_house (id int primary key, name nvarchar(40) not null, \
         constraint smoke_house_name unique (name))",
    )
    .await;
    let _member = Table::new(
        &db,
        "smoke_member",
        "create table smoke_member (id int primary key, house_id int, power int, \
         constraint smoke_member_house foreign key (house_id) references smoke_house (id), \
         constraint smoke_member_power check (power >= 0))",
    )
    .await;
    run(&db, "create unique index smoke_house_alias on smoke_house (id) where id < 0").await;
    db.insert_into("smoke_house")
        .values([("id", Value::I64(1)), ("name", "Gryffindor".into())])
        .execute()
        .await
        .unwrap();

    let error = |result: kiseri::Result<_>| match result {
        Err::<Vec<kiseri::Row>, _>(Error::Database(error)) => error,
        other => panic!("{other:?}"),
    };
    let unique = error(
        db.insert_into("smoke_house")
            .values([("id", Value::I64(2)), ("name", "Gryffindor".into())])
            .execute()
            .await,
    );
    assert_eq!(unique.kind(), DatabaseErrorKind::UniqueViolation);
    assert_eq!(unique.code(), Some("2627"));
    assert_eq!(unique.table(), Some("smoke_house"));
    assert_eq!(unique.constraint(), Some("smoke_house_name"));
    let shown = format!("{unique} {unique:?}");
    assert!(!shown.contains("Gryffindor"), "the duplicate value is cut: {shown}");

    // A primary key says the same, with a number as the value.
    let primary = error(
        db.insert_into("smoke_house")
            .values([("id", Value::I64(1)), ("name", "Slytherin".into())])
            .execute()
            .await,
    );
    assert_eq!(primary.kind(), DatabaseErrorKind::UniqueViolation);
    assert!(!format!("{primary}").contains("(1)"), "{primary}");

    // A unique index answers 2601.
    run(
        &db,
        "create unique index smoke_house_unique_name on smoke_house (name) where id > 100",
    )
    .await;
    db.insert_into("smoke_house")
        .values([("id", Value::I64(101)), ("name", "Hufflepuff".into())])
        .execute()
        .await
        .unwrap();
    let index = error(
        db.insert_into("smoke_house")
            .values([("id", Value::I64(102)), ("name", "Hufflepuff".into())])
            .execute()
            .await,
    );
    assert_eq!(index.kind(), DatabaseErrorKind::UniqueViolation);
    assert!(!format!("{index} {index:?}").contains("Hufflepuff"), "{index}");

    let not_null = error(
        db.insert_into("smoke_house")
            .values([("id", Value::I64(3)), ("name", Value::Null)])
            .execute()
            .await,
    );
    assert_eq!(not_null.kind(), DatabaseErrorKind::NotNullViolation);

    let foreign = error(
        db.insert_into("smoke_member")
            .values([("id", Value::I64(1)), ("house_id", Value::I64(9))])
            .execute()
            .await,
    );
    assert_eq!(foreign.kind(), DatabaseErrorKind::ForeignKeyViolation);
    assert_eq!(foreign.constraint(), Some("smoke_member_house"));

    let check = error(
        db.insert_into("smoke_member")
            .values([("id", Value::I64(1)), ("power", Value::I64(-1))])
            .execute()
            .await,
    );
    assert_eq!(check.kind(), DatabaseErrorKind::CheckViolation);
    assert_eq!(check.constraint(), Some("smoke_member_power"));

    // A reference from another table to a row says the same in the other direction.
    db.insert_into("smoke_member")
        .values([("id", Value::I64(1)), ("house_id", Value::I64(1))])
        .execute()
        .await
        .unwrap();
    let referenced = error(db.delete_from("smoke_house").and_where("id", "=", 1).execute().await);
    assert_eq!(referenced.kind(), DatabaseErrorKind::ForeignKeyViolation);

    let missing = error(db.select_from("smoke_missing").select_all().execute().await);
    assert_eq!(missing.code(), Some("208"));
    assert!(missing.to_string().contains("smoke_missing"), "{missing}");

    // The connection survived every one of them.
    assert_eq!(count(&db, "smoke_house").await, 2);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn the_server_error_exposes_its_state_and_class() {
    let db = kiseri(1).await;
    let Err(Error::Database(error)) = sql::raw("select 1 / 0 as n").execute(&db).await else {
        panic!("a division by zero is an error");
    };
    assert_eq!(error.code(), Some("8134"));
    let error = error.as_any().downcast_ref::<MssqlError>().unwrap();
    assert_eq!(error.class(), 16);
    assert!(error.state() >= 1);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_failed_statement_leaves_the_transaction_open_until_the_caller_decides() {
    let db = kiseri(1).await;
    let _table = Table::new(&db, "smoke_open", "create table smoke_open (id int primary key)").await;
    let trx = db.start_transaction().execute().await.unwrap();
    trx.insert_into("smoke_open")
        .values([("id", Value::I64(1))])
        .execute()
        .await
        .unwrap();
    let duplicate = trx
        .insert_into("smoke_open")
        .values([("id", Value::I64(1))])
        .execute()
        .await;
    assert!(matches!(duplicate, Err(Error::Database(_))));
    // With XACT_ABORT off, the first insert is still part of the transaction.
    trx.insert_into("smoke_open")
        .values([("id", Value::I64(2))])
        .execute()
        .await
        .unwrap();
    trx.commit().await.unwrap();
    assert_eq!(count(&db, "smoke_open").await, 2);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_deadlock_victim_rolls_back_without_an_error_of_its_own() {
    let db = kiseri(2).await;
    let _table = Table::new(&db, "smoke_deadlock", "create table smoke_deadlock (id int primary key, n int)").await;
    db.insert_into("smoke_deadlock")
        .values(vec![
            vec![("id", Value::I64(1)), ("n", Value::I64(0))],
            vec![("id", Value::I64(2)), ("n", Value::I64(0))],
        ])
        .execute()
        .await
        .unwrap();

    let bump = |db: Kiseri, first: i64, second: i64| async move {
        let trx = db.start_transaction().execute().await.unwrap();
        trx.update_table("smoke_deadlock")
            .set("n", 1)
            .and_where("id", "=", first)
            .execute()
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let result = trx
            .update_table("smoke_deadlock")
            .set("n", 1)
            .and_where("id", "=", second)
            .execute()
            .await;
        match result {
            Ok(_) => {
                trx.commit().await.unwrap();
                None
            }
            Err(Error::Database(error)) => {
                // The server ended the transaction, so the handle reports it aborted and gives the
                // connection back; nothing is sent.
                assert!(trx.is_rolled_back());
                assert!(matches!(trx.rollback().await, Err(Error::TransactionAborted)));
                Some(error.code().map(str::to_owned))
            }
            Err(other) => panic!("{other:?}"),
        }
    };
    let (a, b) = tokio::join!(tokio::spawn(bump(db.clone(), 1, 2)), tokio::spawn(bump(db.clone(), 2, 1)));
    let outcomes = [a.unwrap(), b.unwrap()];
    let victims: Vec<_> = outcomes.iter().flatten().collect();
    assert_eq!(victims.len(), 1, "one of the two is chosen as the victim: {outcomes:?}");
    assert_eq!(victims[0].as_deref(), Some("1205"));
    // Both connections are usable again.
    assert_eq!(count(&db, "smoke_deadlock").await, 2);
    assert_eq!(count(&db, "smoke_deadlock").await, 2);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_stream_reads_chunks_and_gives_the_connection_back() {
    let db = kiseri(1).await;
    let _table = Table::new(&db, "smoke_stream", "create table smoke_stream (id int primary key)").await;
    let rows: Vec<Vec<(&str, Value)>> = (1..=250).map(|id| vec![("id", Value::I64(id))]).collect();
    db.insert_into("smoke_stream").values(rows).execute().await.unwrap();

    let mut stream = pin!(db.select_from("smoke_stream").select("id").order_by("id").stream(100));
    let mut seen = Vec::new();
    while let Some(row) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        seen.push(row.unwrap().get::<i64>("id").unwrap());
    }
    assert_eq!(seen, (1..=250).collect::<Vec<_>>());
    assert_eq!(count(&db, "smoke_stream").await, 250);
}

/// A connection that kept a dropped stream's task serves the next stream and the next statement.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_connection_whose_stream_was_dropped_serves_the_next_statement() {
    use kiseri::driver::Driver;

    let db = kiseri(1).await;
    let _table = Table::new(
        &db,
        "smoke_chunks_dropped",
        "create table smoke_chunks_dropped (id int primary key)",
    )
    .await;
    let rows: Vec<Vec<(&str, Value)>> = (1..=500).map(|id| vec![("id", Value::I64(id))]).collect();
    db.insert_into("smoke_chunks_dropped")
        .values(rows)
        .execute()
        .await
        .unwrap();
    let query = db
        .select_from("smoke_chunks_dropped")
        .select("id")
        .order_by("id")
        .compile()
        .unwrap();

    let driver = MssqlDriver::builder(&url()).max_size(1).build().unwrap();
    let mut connection = driver.acquire_connection().await.unwrap();
    for _ in 0..2 {
        let mut stream = connection.stream_query(&query, 10);
        assert_eq!(
            poll_fn(|cx| stream.as_mut().poll_next(cx))
                .await
                .unwrap()
                .unwrap()
                .rows
                .len(),
            10
        );
    }
    assert_eq!(connection.execute_query(&query).await.unwrap().rows.len(), 500);
    let mut stream = connection.stream_query(&query, 1000);
    let chunk = poll_fn(|cx| stream.as_mut().poll_next(cx)).await.unwrap().unwrap();
    assert_eq!(chunk.rows.len(), 500);
    drop(stream);
    driver.release_connection(connection).await.unwrap();
}

async fn session_wand(db: &Kiseri) -> Option<String> {
    let rows = sql::raw("select cast(session_context(N'wand') as nvarchar(40)) as wand")
        .execute(db)
        .await
        .unwrap();
    rows[0].get::<Option<String>>("wand").unwrap()
}

/// A table of its own per test, and a batch that writes one row to it after three seconds.
struct Marker {
    name: &'static str,
    _table: Table,
}

impl Marker {
    async fn new(db: &Kiseri, name: &'static str) -> Self {
        let ddl = Box::leak(format!("create table {name} (n int)").into_boxed_str());
        Self {
            name,
            _table: Table::new(db, name, ddl).await,
        }
    }

    fn batch(&self) -> kiseri::Expression {
        sql::raw(AssertSqlSafe(format!(
            "waitfor delay '00:00:03'; insert into {} (n) values (1)",
            self.name
        )))
    }

    async fn rows(&self, db: &Kiseri) -> usize {
        let statement = Box::leak(format!("select count(*) as n from {}", self.name).into_boxed_str());
        one_i64(db, statement).await as usize
    }
}

/// Runs `batch` on its own task and aborts the task half a second in.
async fn drop_the_batch(db: &Kiseri, marker: &Marker) {
    let task = tokio::spawn({
        let db = db.clone();
        let batch = marker.batch();
        async move { batch.execute(&db).await }
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
}

/// A statement that is still running, and that writes a row when it is allowed to finish: the
/// row proves whether the server ran it to the end.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_dropped_waitfor_is_killed_and_its_connection_comes_back() {
    let db = kiseri(1).await;
    let marker = Marker::new(&db, "smoke_marker_cancel").await;
    drop_the_batch(&db, &marker).await;

    // One connection: if the statement kept it, the next query would wait for the pool.
    let started = Instant::now();
    assert_eq!(marker.rows(&db).await, 0);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the pool got a connection back at once"
    );
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(marker.rows(&db).await, 0, "the killed batch never reached its insert");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_dropped_waitfor_with_kill_session_closes_its_connection() {
    let db = kiseri_cancelling(1, CancelStrategy::KillSession);
    let marker = Marker::new(&db, "smoke_marker_kill").await;
    // Session ids are reused, so the session is told apart by a value only it holds.
    run(&db, "exec sp_set_session_context N'wand', N'holly'").await;
    assert_eq!(session_wand(&db).await.as_deref(), Some("holly"));
    drop_the_batch(&db, &marker).await;
    assert_eq!(
        session_wand(&db).await,
        None,
        "the session was closed, and the next query ran on a new one"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_dropped_waitfor_with_ignore_query_waits_for_the_statement() {
    let db = kiseri_cancelling(1, CancelStrategy::IgnoreQuery);
    let marker = Marker::new(&db, "smoke_marker_ignore").await;
    run(&db, "exec sp_set_session_context N'wand', N'holly'").await;
    drop_the_batch(&db, &marker).await;
    let started = Instant::now();
    assert_eq!(marker.rows(&db).await, 1, "the batch ran to its insert");
    assert!(
        started.elapsed() >= Duration::from_secs(2),
        "the connection was kept until the statement ended"
    );
    assert_eq!(session_wand(&db).await.as_deref(), Some("holly"), "the same session served it");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_dropped_query_in_a_transaction_does_not_leave_it_open() {
    let db = kiseri(1).await;
    let marker = Marker::new(&db, "smoke_marker_dropped_transaction").await;
    {
        let trx = db.start_transaction().execute().await.unwrap();
        trx.insert_into("smoke_marker_dropped_transaction")
            .values([("n", Value::I64(7))])
            .execute()
            .await
            .unwrap();
        // Dropped without a commit or a rollback.
    }
    assert_eq!(marker.rows(&db).await, 0, "the insert is gone");
    assert_eq!(one_i64(&db, "select @@trancount as n").await, 0);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_kill_never_reaches_the_next_query_on_a_reused_connection() {
    let db = kiseri(2).await;
    let _table = Table::new(&db, "smoke_cancel_race", "create table smoke_cancel_race (id int primary key)").await;
    let ids: Vec<Vec<(&str, Value)>> = (1..=5).map(|id| vec![("id", Value::I64(id))]).collect();
    db.insert_into("smoke_cancel_race").values(ids).execute().await.unwrap();
    for round in 0..50 {
        {
            let mut stream = pin!(db.select_from("smoke_cancel_race").select_all().stream(1));
            let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
            assert!(matches!(first, Some(Ok(_))), "round {round}");
        }
        let rows = db.select_from("smoke_cancel_race").select("id").execute().await;
        assert_eq!(rows.unwrap().len(), 5, "round {round}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn the_pool_is_bounded_and_a_busy_pool_says_so() {
    let driver = MssqlDriver::builder(&url())
        .max_size(1)
        .wait_timeout(Duration::from_millis(200))
        .build()
        .unwrap();
    let db = Kiseri::new(MssqlDialect::new(driver));
    let trx = db.start_transaction().execute().await.unwrap();
    let busy = sql::raw("select 1 as one").execute(&db).await;
    assert!(matches!(busy, Err(Error::ConnectionBusy)), "{busy:?}");
    trx.rollback().await.unwrap();
    assert!(sql::raw("select 1 as one").execute(&db).await.is_ok());
}

fn with_password(password: &str) -> String {
    let url = url();
    let (scheme, rest) = url.split_once("://").unwrap();
    let (login, host) = rest.split_once('@').unwrap();
    let user = login.split_once(':').map_or(login, |(user, _)| user);
    format!("{scheme}://{user}:{password}@{host}")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_wrong_password_is_a_database_error_without_the_password() {
    let wrong = with_password("crookshanks-is-not-the-password");
    let db = Kiseri::new(MssqlDialect::new(MssqlDriver::connect(&wrong).unwrap()));
    let error = sql::raw("select 1 as one").execute(&db).await.unwrap_err();
    assert!(matches!(error, Error::Database(_)), "{error:?}");
    assert!(!format!("{error} {error:?}").contains("crookshanks"), "{error}");
    assert!(!format!("{:?}", MssqlDriver::builder(&wrong)).contains("crookshanks"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn an_ado_string_connects_too() {
    let url = url();
    let rest = url.split_once("://").unwrap().1;
    let (login, host) = rest.split_once('@').unwrap();
    let (user, password) = login.split_once(':').unwrap();
    let (address, tail) = host.split_once('/').unwrap();
    let database = tail.split('?').next().unwrap();
    let ado = format!(
        "server=tcp:{};user id={user};password={password};database={database};trustservercertificate=true",
        address.replace(':', ",")
    );
    let db = Kiseri::new(MssqlDialect::new(MssqlDriver::connect(&ado).unwrap()));
    assert_eq!(one_i64(&db, "select 1 as n").await, 1);
}

/// One run holds the migration lock on its connection; another waits, and takes it when the first
/// lets go. The second run's wait is cut off by the test, not by a timeout in the adapter.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn the_migration_lock_makes_a_second_run_wait() {
    let first = kiseri(1).await;
    let second = kiseri(1).await;
    let adapter = MssqlAdapter;

    first
        .connection(async |holder| {
            let lock = adapter.acquire_migration_lock(holder).await?;
            let waiting = second
                .connection(async |waiter| {
                    let blocked =
                        tokio::time::timeout(Duration::from_millis(600), adapter.acquire_migration_lock(waiter)).await;
                    assert!(blocked.is_err(), "the second run waits while the first holds the lock");
                    Ok::<_, Error>(())
                })
                .await;
            waiting?;
            adapter.release_migration_lock(holder, lock).await?;
            second
                .connection(async |waiter| {
                    let taken =
                        tokio::time::timeout(Duration::from_secs(5), adapter.acquire_migration_lock(waiter)).await;
                    let lock = taken.expect("the lock is free after the release")?;
                    adapter.release_migration_lock(waiter, lock).await
                })
                .await
        })
        .await
        .unwrap();
}

/// A migration the server aborts (a compile error ends the batch and its transaction) must not
/// leave its session lock on a connection that goes back to the pool: the second run would wait
/// for it forever.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MSSQL_URL"]
async fn a_migration_the_server_aborts_frees_the_lock_for_the_next_run() {
    use kiseri::migration::{Migration, Migrator};

    let db = kiseri(2).await;
    // `text` has no place in a UTF-8 collation (error 4188), which ends the batch.
    let bad = || {
        vec![Migration::sql(
            "00000001_create_owl_table.sql",
            "-- +kiseri-up\ncreate table smoke_owl_bad (id integer primary key, name text not null);\n",
        )]
    };
    let (first, second) = (Migrator::new(&db, bad()), Migrator::new(&db, bad()));
    let both = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(first.migrate_to_latest(), second.migrate_to_latest())
    })
    .await
    .expect("neither run waits for the other's lock forever");
    assert!(both.0.is_err() && both.1.is_err());
}
