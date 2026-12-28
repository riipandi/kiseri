//! What the driver does against a real MySQL (`MYSQL_URL`, see `.env.example`): the session setup,
//! counts and ids, transactions, streaming, errors, and what the server sees when a query is
//! dropped. Each test makes its own tables, named for the test, and drops them.
//!
//! Ignored by default; run them with `cargo test -p kiseri-mysql --all-features -- --include-ignored`.

#![cfg(feature = "driver")]

use std::future::poll_fn;
use std::pin::pin;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::driver::{AccessMode, IsolationLevel};
use kiseri::sql::{self, AssertSqlSafe};
use kiseri::{CancelStrategy, DatabaseErrorKind, Error, Kiseri, Value};
use kiseri_mysql::{AnyMysqlDialect, MysqlDialect, MysqlDriver};
use mysql_async::prelude::Queryable;

fn url() -> String {
    std::env::var("MYSQL_URL").expect("MYSQL_URL must point at the test database (see .env.example)")
}

async fn kiseri(max_size: usize) -> Kiseri {
    let driver = MysqlDriver::builder(&url())
        .max_size(max_size)
        .wait_timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    Kiseri::new(MysqlDialect::new(driver))
}

/// A connection from outside the driver, for what only the server can say.
async fn control() -> mysql_async::Conn {
    mysql_async::Conn::new(mysql_async::Opts::from_url(&url()).unwrap())
        .await
        .unwrap()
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
                    let mut conn = control().await;
                    let _ = conn.query_drop(format!("drop table if exists {name}")).await;
                });
        })
        .join()
        .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn the_session_is_set_up_and_set_up_again_after_a_reset() {
    let db = kiseri(1).await;
    let check = async |db: &Kiseri| {
        let session = sql::raw(
            "select @@character_set_client as client, @@character_set_connection as connection, \
             @@character_set_results as results, @@time_zone as zone, @@sql_mode as mode",
        )
        .execute(db)
        .await
        .unwrap();
        let row = &session[0];
        for column in ["client", "connection", "results"] {
            assert_eq!(row.get::<String>(column).unwrap(), "utf8mb4", "{column}");
        }
        assert_eq!(row.get::<String>("zone").unwrap(), "+00:00");
        assert!(!row.get::<String>("mode").unwrap().contains("NO_BACKSLASH_ESCAPES"));
    };
    check(&db).await;
    // A connection that was reset after a dropped transaction has the same session. The user
    // variable proves the reset happened.
    {
        let trx = db.start_transaction().execute().await.unwrap();
        sql::raw("set @wand = 'holly'").execute(&trx).await.unwrap();
    }
    let variable = sql::raw("select @wand as wand").execute(&db).await.unwrap();
    assert_eq!(
        variable[0].get::<Option<String>>("wand").unwrap(),
        None,
        "the connection was reset"
    );
    check(&db).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn counts_ids_and_values_round_trip() {
    let db = kiseri(2).await;
    let _table = Table::new(
        &db,
        "smoke_wizard",
        "create table smoke_wizard (id int unsigned auto_increment primary key, name varchar(40) not null unique, \
         power decimal(6, 2), ratio double, note text, raw_bytes varbinary(8), flag tinyint(1))",
    )
    .await;

    let inserted = db
        .insert_into("smoke_wizard")
        .values(vec![
            vec![
                ("name", Value::from("Harry")),
                ("power", "9.50".into()),
                ("ratio", 0.25.into()),
            ],
            vec![
                ("name", "Hermione".into()),
                ("power", "10.00".into()),
                ("ratio", 1.5.into()),
            ],
            vec![("name", "Luna".into()), ("power", Value::Null), ("ratio", Value::Null)],
        ])
        .execute_result()
        .await
        .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(3));
    // The first id of the statement, not the last.
    assert_eq!(inserted.insert_id, Some(1));

    // A row the update matches but does not change still counts (CLIENT_FOUND_ROWS).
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
    assert_eq!(rows[2].get::<Option<String>>("power").unwrap(), None);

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

    // Bytes stay bytes.
    db.insert_into("smoke_wizard")
        .values([
            ("name", Value::from("Hedwig")),
            ("raw_bytes", Value::Bytes(vec![0, 255, 7])),
        ])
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

#[cfg(feature = "json")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn json_round_trips() {
    let db = kiseri(1).await;
    let _table = Table::new(&db, "smoke_json", "create table smoke_json (id int primary key, doc json)").await;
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
#[ignore = "needs MYSQL_URL"]
async fn dates_times_and_timestamps_round_trip_in_utc() {
    let db = kiseri(1).await;
    let _table = Table::new(
        &db,
        "smoke_dates",
        "create table smoke_dates (id int primary key, d date, t time(3), dt datetime(6), ts timestamp(6) null)",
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
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_transaction_commits_rolls_back_and_keeps_its_savepoints() {
    let db = kiseri(2).await;
    let _table = Table::new(
        &db,
        "smoke_spell",
        "create table smoke_spell (id int auto_increment primary key, name varchar(40) not null) engine = innodb",
    )
    .await;
    let count = || async {
        db.select_from("smoke_spell")
            .select("id")
            .execute()
            .await
            .unwrap()
            .len()
    };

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
    assert_eq!(count().await, 1);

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
    assert_eq!(count().await, 1, "the insert was rolled back");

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
    trx.release_savepoint("after_accio").await.unwrap();
    trx.commit().await.unwrap();
    assert_eq!(count().await, 2);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_second_statement_on_the_text_protocol_is_refused_and_the_table_remains() {
    let db = kiseri(2).await;
    let _table = Table::new(
        &db,
        "text_spell",
        "create table text_spell (id int primary key, name varchar(40) not null) engine = innodb",
    )
    .await;
    db.insert_into("text_spell")
        .values([("id", Value::from(1)), ("name", Value::from("Lumos"))])
        .execute()
        .await
        .unwrap();

    let error = sql::raw("rollback; drop table text_spell")
        .execute(&db)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, Error::Driver(inner) if inner.to_string().contains("Multiple statements provided")),
        "{error}"
    );
    let rows = db.select_from("text_spell").select("id").execute().await.unwrap();
    assert_eq!(rows.len(), 1, "the table remains");

    let binary = sql::raw("select 1; drop table text_spell").execute(&db).await;
    assert!(binary.is_err(), "the binary path still refuses a second statement");
    let rows = db.select_from("text_spell").select("id").execute().await.unwrap();
    assert_eq!(rows.len(), 1, "the table remains after the binary path");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_transaction_takes_an_isolation_level_and_an_access_mode() {
    let db = kiseri(1).await;
    let _table = Table::new(
        &db,
        "smoke_owl",
        "create table smoke_owl (id int auto_increment primary key, name varchar(40)) engine = innodb",
    )
    .await;
    let level = db
        .transaction()
        .set_isolation_level(IsolationLevel::Serializable)
        .execute(async |trx| {
            // The one-shot setting is not in `@@transaction_isolation`; InnoDB lists it once the
            // transaction has read a table.
            sql::raw("select count(*) as rows_seen from smoke_owl")
                .execute(trx)
                .await?;
            sql::raw(
                "select trx_isolation_level as level, trx_is_read_only as ro from information_schema.innodb_trx \
                 where trx_mysql_thread_id = connection_id()",
            )
            .execute(trx)
            .await
        })
        .await
        .unwrap();
    assert_eq!(level[0].get::<String>("level").unwrap(), "SERIALIZABLE");
    assert_eq!(level[0].get::<i64>("ro").unwrap(), 0);

    let read_only = db
        .transaction()
        .set_access_mode(AccessMode::ReadOnly)
        .execute(async |trx| {
            trx.insert_into("smoke_owl")
                .values([("name", Value::from("Hedwig"))])
                .execute()
                .await
        })
        .await;
    let Err(Error::Database(error)) = read_only else {
        panic!("a write in a read only transaction must fail: {read_only:?}");
    };
    assert_eq!(error.code(), Some("1792"));

    let snapshot = db
        .transaction()
        .set_isolation_level(IsolationLevel::Snapshot)
        .execute(async |_| Ok::<_, Error>(()))
        .await;
    assert!(matches!(snapshot, Err(Error::Driver(_))), "{snapshot:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn server_errors_map_to_their_kinds() {
    let db = kiseri(1).await;
    let _house = Table::new(
        &db,
        "smoke_house",
        "create table smoke_house (id int primary key, name varchar(40) not null unique) engine = innodb",
    )
    .await;
    let _wizard = Table::new(
        &db,
        "smoke_member",
        "create table smoke_member (id int primary key, house_id int, power int, \
         constraint smoke_member_house foreign key (house_id) references smoke_house (id), \
         constraint smoke_member_power check (power >= 0)) engine = innodb",
    )
    .await;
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
    assert_eq!(unique.code(), Some("1062"));
    assert_eq!(unique.table(), Some("smoke_house"));
    assert!(!unique.to_string().contains("Gryffindor"), "{unique}");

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

    let missing = error(db.select_from("smoke_missing").select_all().execute().await);
    assert_eq!(missing.code(), Some("1146"));

    // The connection survived every one of them.
    assert_eq!(
        db.select_from("smoke_house")
            .select("id")
            .execute()
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_stream_reads_chunks_and_gives_the_connection_back() {
    let db = kiseri(1).await;
    let _table = Table::new(&db, "smoke_stream", "create table smoke_stream (id int primary key)").await;
    let ids: Vec<Value> = (1..=250).map(Value::I64).collect();
    let rows: Vec<Vec<(&str, Value)>> = ids.into_iter().map(|id| vec![("id", id)]).collect();
    db.insert_into("smoke_stream").values(rows).execute().await.unwrap();

    let mut stream = pin!(db.select_from("smoke_stream").select("id").order_by("id").stream(100));
    let mut seen = Vec::new();
    while let Some(row) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        seen.push(row.unwrap().get::<i64>("id").unwrap());
    }
    assert_eq!(seen, (1..=250).collect::<Vec<_>>());
    // One connection: the stream gave it back.
    assert_eq!(
        db.select_from("smoke_stream")
            .select("id")
            .execute()
            .await
            .unwrap()
            .len(),
        250
    );
}

/// A connection that kept a dropped stream's task serves the next stream and the next statement:
/// each waits for the rest of the earlier answer to be read, instead of finding the connection
/// gone.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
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

    let driver = MysqlDriver::builder(&url()).max_size(1).build().unwrap();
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
    // The second stream waited for the first one's task, and was dropped in its turn.
    assert_eq!(connection.execute_query(&query).await.unwrap().rows.len(), 500);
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
    drop(stream);
    let mut stream = connection.stream_query(&query, 1000);
    let chunk = poll_fn(|cx| stream.as_mut().poll_next(cx)).await.unwrap().unwrap();
    assert_eq!(chunk.rows.len(), 500);
    drop(stream);
    driver.release_connection(connection).await.unwrap();
}

/// The threads of this test's sleeping statements, as the server lists them.
async fn sleepers(conn: &mut mysql_async::Conn, marker: &str) -> usize {
    let found: Vec<u64> = conn
        .exec(
            "select id from information_schema.processlist where info like ? and info not like '%processlist%'",
            (format!("%{marker}%"),),
        )
        .await
        .unwrap();
    found.len()
}

async fn eventually(what: &str, mut check: impl AsyncFnMut() -> bool) {
    let started = Instant::now();
    while !check().await {
        assert!(started.elapsed() < Duration::from_secs(10), "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn sleeping(db: &Kiseri, marker: &'static str) -> kiseri::query_builder::SelectQueryBuilder {
    sleeping_on(db, "smoke_cancel", marker)
}

fn sleeping_on(db: &Kiseri, table: &'static str, marker: &'static str) -> kiseri::query_builder::SelectQueryBuilder {
    // `sleep` returns 0 after it is interrupted; the comparison keeps the statement a query.
    db.select_from(table).select("id").and_where(
        "id",
        ">=",
        sql::raw(AssertSqlSafe(format!("(select 0 * sleep(31) + 1 /* {marker} */)"))),
    )
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_dropped_long_query_is_killed_and_its_connection_comes_back() {
    // One connection: if the kill did not free it, the next query would time out.
    let db = kiseri(1).await;
    let _table = Table::new(&db, "smoke_cancel", "create table smoke_cancel (id int primary key)").await;
    db.insert_into("smoke_cancel")
        .values([("id", Value::I64(1))])
        .execute()
        .await
        .unwrap();
    let mut control = control().await;

    let query = sleeping(&db, "marker_cancel_one");
    let task = tokio::spawn(async move { query.execute().await });
    eventually("the sleeping query to start", async || {
        sleepers(&mut control, "marker_cancel_one").await > 0
    })
    .await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());

    eventually("the thread to stop sleeping", async || {
        sleepers(&mut control, "marker_cancel_one").await == 0
    })
    .await;
    let started = Instant::now();
    assert_eq!(
        db.select_from("smoke_cancel")
            .select("id")
            .execute()
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(started.elapsed() < Duration::from_secs(5), "the connection came back");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_kill_never_reaches_the_next_query_on_a_reused_connection() {
    let db = kiseri(2).await;
    let _table = Table::new(&db, "smoke_cancel_race", "create table smoke_cancel_race (id int primary key)").await;
    let ids: Vec<Vec<(&str, Value)>> = (1..=5).map(|id| vec![("id", Value::I64(id))]).collect();
    db.insert_into("smoke_cancel_race").values(ids).execute().await.unwrap();
    for round in 0..100 {
        {
            // Read one row of five and drop: the stream is cancelled while the server is idle or
            // just finished, where a stale kill could land on whatever runs next.
            let mut stream = pin!(db.select_from("smoke_cancel_race").select_all().stream(1));
            let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await;
            assert!(matches!(first, Some(Ok(_))), "round {round}");
        }
        let rows = db.select_from("smoke_cancel_race").select("id").execute().await;
        assert_eq!(rows.unwrap().len(), 5, "round {round}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_dropped_transaction_is_rolled_back_before_its_connection_is_reused() {
    let db = kiseri(1).await;
    let _table = Table::new(
        &db,
        "smoke_dropped",
        "create table smoke_dropped (id int auto_increment primary key, name varchar(40)) engine = innodb",
    )
    .await;
    {
        let trx = db.start_transaction().execute().await.unwrap();
        trx.insert_into("smoke_dropped")
            .values([("name", Value::from("Peeves"))])
            .execute()
            .await
            .unwrap();
        // Dropped without a commit or a rollback.
    }
    // The only connection comes back reset: the insert is gone, and it is not in a transaction.
    assert_eq!(
        db.select_from("smoke_dropped")
            .select("id")
            .execute()
            .await
            .unwrap()
            .len(),
        0
    );
    db.insert_into("smoke_dropped")
        .values([("name", Value::from("Nick"))])
        .execute()
        .await
        .unwrap();
    let mut control = control().await;
    let rows: Vec<u64> = control.query("select count(*) from smoke_dropped").await.unwrap();
    assert_eq!(rows, [1], "the next write autocommitted: no transaction was left open");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_dropped_query_with_kill_session_closes_its_connection() {
    let db = kiseri(1).await;
    let _table = Table::new(&db, "smoke_kill", "create table smoke_kill (id int primary key)").await;
    db.insert_into("smoke_kill")
        .values([("id", Value::I64(1))])
        .execute()
        .await
        .unwrap();
    let mut control = control().await;
    let thread = |db: Kiseri| async move {
        sql::raw("select connection_id() as id").execute(&db).await.unwrap()[0]
            .get::<i64>("id")
            .unwrap()
    };
    let before = thread(db.clone()).await;

    let query = sleeping_on(&db, "smoke_kill", "marker_kill_session").cancel_strategy(CancelStrategy::KillSession);
    let task = tokio::spawn(async move { query.execute().await });
    eventually("the sleeping query to start", async || {
        sleepers(&mut control, "marker_kill_session").await > 0
    })
    .await;
    task.abort();
    let _ = task.await;
    eventually("the thread to be gone", async || {
        sleepers(&mut control, "marker_kill_session").await == 0
    })
    .await;

    // The pool's one connection was closed, so the next query runs on a new thread.
    let after = thread(db.clone()).await;
    assert_ne!(before, after);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_dropped_query_with_ignore_query_waits_for_the_statement() {
    let db = kiseri(1).await;
    let _table = Table::new(&db, "smoke_ignore", "create table smoke_ignore (id int primary key)").await;
    db.insert_into("smoke_ignore")
        .values([("id", Value::I64(1))])
        .execute()
        .await
        .unwrap();
    let query = db
        .select_from("smoke_ignore")
        .select("id")
        .and_where("id", ">=", sql::raw("(select 0 * sleep(1) + 1)"))
        .cancel_strategy(CancelStrategy::IgnoreQuery);
    let task = tokio::spawn(async move { query.execute().await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    task.abort();
    let _ = task.await;
    let started = Instant::now();
    assert_eq!(
        db.select_from("smoke_ignore")
            .select("id")
            .execute()
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        started.elapsed() >= Duration::from_millis(400),
        "the connection was kept until the statement ended"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn the_pool_is_bounded_and_a_busy_pool_says_so() {
    let driver = MysqlDriver::builder(&url())
        .max_size(1)
        .wait_timeout(Duration::from_millis(200))
        .build()
        .unwrap();
    let db = Kiseri::new(MysqlDialect::new(driver));
    let trx = db.start_transaction().execute().await.unwrap();
    let busy = sql::raw("select 1 as one").execute(&db).await;
    assert!(matches!(busy, Err(Error::ConnectionBusy)), "{busy:?}");
    trx.rollback().await.unwrap();
    assert!(sql::raw("select 1 as one").execute(&db).await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_wrong_password_is_a_database_error_without_the_password() {
    let right = mysql_async::Opts::from_url(&url()).unwrap();
    let wrong = format!(
        "mysql://{}:crookshanks-is-not-the-password@{}:{}/{}",
        right.user().unwrap_or_default(),
        right.ip_or_hostname(),
        right.tcp_port(),
        right.db_name().unwrap_or_default()
    );
    let db = Kiseri::new(MysqlDialect::new(MysqlDriver::connect(&wrong).unwrap()));
    let error = sql::raw("select 1 as one").execute(&db).await.unwrap_err();
    assert!(matches!(error, Error::Database(_)), "{error:?}");
    assert!(!format!("{error} {error:?}").contains("crookshanks"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn connect_reads_a_mysql_server_as_the_mysql_dialect() {
    let dialect = kiseri_mysql::connect(&url()).await.unwrap();
    assert!(matches!(dialect, AnyMysqlDialect::Mysql(_)), "{dialect:?}");
    let db = Kiseri::new(dialect);
    let rows = sql::raw("select 1 as one").execute(&db).await.unwrap();
    assert_eq!(rows[0].get::<i64>("one").unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn connect_fails_on_a_wrong_password_and_never_echoes_it() {
    let right = mysql_async::Opts::from_url(&url()).unwrap();
    let wrong = format!(
        "mysql://{}:crookshanks@{}:{}/{}",
        right.user().unwrap_or("root"),
        right.ip_or_hostname(),
        right.tcp_port(),
        right.db_name().unwrap_or_default()
    );
    let error = kiseri_mysql::connect(&wrong).await.unwrap_err();
    assert!(matches!(error, Error::Database(_)), "{error:?}");
    assert!(!format!("{error} {error:?}").contains("crookshanks"), "{error}");
}

#[cfg(feature = "tls")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSQL_URL"]
async fn a_connection_can_use_tls() {
    let secure = format!("{}?require_ssl=true&verify_ca=false&verify_identity=false", url());
    let db = Kiseri::new(MysqlDialect::new(MysqlDriver::connect(&secure).unwrap()));
    let status = sql::raw("show session status like 'Ssl_cipher'")
        .execute(&db)
        .await
        .unwrap();
    assert!(
        !status[0].get::<String>("Value").unwrap().is_empty(),
        "the session is encrypted"
    );
}
