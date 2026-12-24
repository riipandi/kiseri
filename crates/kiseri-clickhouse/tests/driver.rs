//! What the driver does against a real ClickHouse (`CLICKHOUSE_URL`, see `.env.example`): values
//! both ways, inserts, counts, streaming, errors, what the server sees when a query is dropped, and
//! the migration lock. Each test makes its own tables, named for the test, and drops them; the lock
//! tests make a database each.
//!
//! Ignored by default; run them with `cargo test -p kiseri-clickhouse --all-features -- --include-ignored`.

#![cfg(all(feature = "driver", feature = "json", feature = "uuid", feature = "jiff"))]

use std::future::poll_fn;
use std::pin::pin;
use std::time::{Duration, Instant};

use futures_core::Stream;
use jiff::civil::{date, time};
use kiseri::migration::{Migration, MigrationError, Migrator};
use kiseri::sql::{self, AssertSqlSafe};
use kiseri::{CancelStrategy, DatabaseErrorKind, Error, Kiseri, Value};
use kiseri_clickhouse::{ClickhouseDialect, ClickhouseDriver, ClickhouseError};
use serde_json::json;

fn url() -> String {
    std::env::var("CLICKHOUSE_URL").expect("CLICKHOUSE_URL must point at the test database (see .env.example)")
}

fn kiseri() -> Kiseri {
    Kiseri::new(ClickhouseDialect::new(ClickhouseDriver::connect(&url()).unwrap()))
}

async fn run(db: &Kiseri, statement: impl Into<String>) {
    let statement = statement.into();
    if let Err(error) = sql::raw(AssertSqlSafe(statement.clone())).execute(db).await {
        panic!("{statement}: {error}");
    }
}

/// A fresh `name` with `columns`, ordered by its first column. The test drops it.
async fn table(db: &Kiseri, name: &str, columns: &str) {
    run(db, format!("drop table if exists {name}")).await;
    let key = columns.split(' ').next().unwrap();
    run(db, format!("create table {name} ({columns}) engine = MergeTree order by {key}")).await;
}

async fn one(db: &Kiseri, statement: &str) -> Value {
    sql::raw(AssertSqlSafe(statement.to_owned())).execute(db).await.unwrap()[0]
        .get::<Value>(0)
        .unwrap()
}

/// `before`, the bound `value`, and `after`.
fn with_value(before: &str, value: Value, after: &str) -> kiseri::Expression {
    let raw = |text: &str| sql::raw(AssertSqlSafe(text.to_owned()));
    sql::join([raw(before), sql::val(value), raw(after)], sql::raw(""))
}

/// The next item of a stream.
async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    let mut stream = pin!(stream);
    poll_fn(|cx| stream.as_mut().poll_next(cx)).await
}

/// Waits until `statement` returns `expected`, for at most ten seconds.
async fn eventually(db: &Kiseri, statement: &str, expected: i64) {
    let started = Instant::now();
    loop {
        let found = one(db, statement).await;
        if found == Value::I64(expected) {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "{statement} is {found:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn code(error: &Error) -> &str {
    match error {
        Error::Database(error) => error.code().unwrap(),
        other => panic!("{other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn every_value_round_trips_as_rows_and_as_parameters() {
    let db = kiseri();
    let uuid = uuid::Uuid::from_u128(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10);
    let instant: jiff::Timestamp = "1998-05-02T21:59:58.123456Z".parse().unwrap();
    let text = "O'Brien \"\\ \t \r\n \0 {p1:String} \\N é 🦉";
    let cases: Vec<(&str, Value, Value)> = vec![
        ("Bool", true.into(), true.into()),
        ("UInt8", true.into(), 1.into()),
        ("Int64", i64::MIN.into(), i64::MIN.into()),
        ("UInt64", i64::MAX.into(), i64::MAX.into()),
        ("Int32", 2.0.into(), 2.into()),
        ("Float64", (-0.1).into(), (-0.1).into()),
        ("Float64", 1e300.into(), 1e300.into()),
        ("Float64", f64::INFINITY.into(), f64::INFINITY.into()),
        ("Float32", 0.5.into(), 0.5.into()),
        ("Decimal(10, 2)", "-12.5".into(), "-12.50".into()),
        (
            "Decimal(76, 3)",
            "1234567890123456789012345678901234567890.125".into(),
            "1234567890123456789012345678901234567890.125".into(),
        ),
        (
            "Int256",
            "-170141183460469231731687303715884105729".into(),
            "-170141183460469231731687303715884105729".into(),
        ),
        (
            "UInt128",
            "340282366920938463463374607431768211455".into(),
            "340282366920938463463374607431768211455".into(),
        ),
        ("String", text.into(), text.into()),
        ("String", "".into(), "".into()),
        ("String", "NULL".into(), "NULL".into()),
        ("LowCardinality(Nullable(String))", "Hedwig".into(), "Hedwig".into()),
        ("FixedString(3)", "owl".into(), "owl".into()),
        ("Enum8('it''s, (1)' = 1, 'b\\\\' = -2)", "it's, (1)".into(), "it's, (1)".into()),
        ("Enum16('b\\\\' = -300)", "b\\".into(), "b\\".into()),
        ("IPv4", "192.168.0.1".into(), "192.168.0.1".into()),
        ("IPv6", "2001:db8::1".into(), "2001:db8::1".into()),
        ("UUID", uuid.into(), uuid.into()),
        (
            "JSON",
            json!({"house": "Gryffindor", "n": 7}).into(),
            json!({"house": "Gryffindor", "n": 7}).into(),
        ),
        ("JSON", r#"{"a":1}"#.into(), json!({"a": 1}).into()),
        ("String", json!({"a": 1}).into(), r#"{"a":1}"#.into()),
        ("Array(Int32)", "[1,2]".into(), json!([1, 2]).into()),
        ("Date", date(1998, 5, 2).into(), date(1998, 5, 2).into()),
        ("Date32", date(1900, 1, 1).into(), date(1900, 1, 1).into()),
        ("DateTime64(6)", instant.into(), instant.into()),
        ("DateTime64(6, 'Asia/Jakarta')", instant.into(), instant.into()),
        (
            "DateTime64(6)",
            date(1950, 1, 1).at(12, 0, 0, 500_000_000).into(),
            "1950-01-01T12:00:00.5Z".parse::<jiff::Timestamp>().unwrap().into(),
        ),
        // The fraction is cut off, and is no error.
        (
            "DateTime",
            instant.into(),
            "1998-05-02T21:59:58Z".parse::<jiff::Timestamp>().unwrap().into(),
        ),
        ("Nullable(Int32)", Value::Null, Value::Null),
        ("Nullable(DateTime64(6))", Value::Null, Value::Null),
        ("Nullable(UUID)", Value::Null, Value::Null),
    ];
    for (index, (data_type, sent, expected)) in cases.into_iter().enumerate() {
        let name = format!("driver_value_{index}");
        table(&db, &name, &format!("k Int64, v {data_type}")).await;
        // A plain insert goes as rows; one with an expression goes as parameters.
        db.insert_into(name.as_str())
            .values([("k", Value::I64(1)), ("v", sent.clone())])
            .execute()
            .await
            .unwrap_or_else(|error| panic!("{data_type} as a row: {error}"));
        with_value(&format!("insert into {name} (k, v) values (2, "), sent, ")")
            .execute(&db)
            .await
            .unwrap_or_else(|error| panic!("{data_type} as a parameter: {error}"));
        let rows = db
            .select_from(name.as_str())
            .select("v")
            .order_by("k")
            .execute()
            .await
            .unwrap();
        for (path, row) in ["row", "parameter"].iter().zip(&rows) {
            assert_eq!(row.get::<Value>("v").unwrap(), expected, "{data_type} as a {path}");
        }
        assert_eq!(rows.len(), 2);
        run(&db, format!("drop table {name}")).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn bytes_and_the_ends_of_the_ranges_are_read() {
    let db = kiseri();
    table(&db, "driver_bytes", "k Int64, v String").await;
    let bytes = vec![0xff_u8, 0, b'\\', b'\n', 0xc3];
    db.insert_into("driver_bytes")
        .values([("k", Value::I64(1)), ("v", bytes.clone().into())])
        .execute()
        .await
        .unwrap();
    assert_eq!(one(&db, "select v from driver_bytes").await, Value::Bytes(bytes));
    // Bytes that happen to be text come back as text, and still read as bytes.
    db.insert_into("driver_bytes")
        .values([("k", Value::I64(2)), ("v", b"Accio".to_vec().into())])
        .execute()
        .await
        .unwrap();
    let rows = sql::raw("select v from driver_bytes where k = 2")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(rows[0].get::<Value>("v").unwrap(), Value::from("Accio"));
    assert_eq!(rows[0].get::<Vec<u8>>("v").unwrap(), b"Accio");
    run(&db, "drop table driver_bytes").await;

    let error = sql::raw("select 18446744073709551615 as big")
        .execute(&db)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, Error::Decode { column, message } if column == "big" && message.contains("cast")),
        "{error}"
    );
    let error = sql::raw("select uniqState(1) as state").execute(&db).await.unwrap_err();
    assert!(error.to_string().contains("AggregateFunction(uniq, UInt8)"), "{error}");
    assert_eq!(
        one(&db, "select map('a', [tuple(1, 'x')], 'b', []) as m").await,
        json!({"a": [[1, "x"]], "b": []}).into()
    );
    assert_eq!(one(&db, "select null").await, Value::Null);
    assert_eq!(one(&db, "select '23:59:58'::Time").await, time(23, 59, 58, 0).into());
}

/// ClickHouse reads a bare name as the alias of the select list before it looks for a column.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn an_alias_hides_a_column_of_the_same_name_until_the_table_is_named() {
    let db = kiseri();
    table(&db, "driver_alias", "id Int64, name String").await;
    db.insert_into("driver_alias")
        .values([("id", Value::I64(1)), ("name", "Harry".into())])
        .execute()
        .await
        .unwrap();
    let lowered = async |filter: &'static str| {
        db.select_from("driver_alias")
            .select_expr(|eb| [eb.fn_().agg("lower", ["name"]).as_("name")])
            .and_where(filter, "=", "Harry")
            .execute()
            .await
            .unwrap()
            .len()
    };
    assert_eq!(lowered("name").await, 0);
    assert_eq!(lowered("driver_alias.name").await, 1);
    run(&db, "drop table driver_alias").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn a_null_in_a_column_that_is_not_nullable_is_an_error_on_every_path() {
    let db = kiseri();
    for data_type in ["Int32", "Float64", "String", "DateTime", "UUID"] {
        table(&db, "driver_null", &format!("k Int64, v {data_type}")).await;
        let row = db
            .insert_into("driver_null")
            .values([("k", Value::I64(1)), ("v", Value::Null)])
            .execute()
            .await
            .unwrap_err();
        let parameter = with_value("insert into driver_null (k, v) values (1, ", Value::Null, ")")
            .execute(&db)
            .await
            .unwrap_err();
        let select = sql::raw("insert into driver_null (k, v) select 1, null")
            .execute(&db)
            .await
            .unwrap_err();
        for (path, error) in [("row", row), ("parameter", parameter), ("select", select)] {
            let Error::Database(error) = error else {
                panic!("{path}: {error:?}")
            };
            assert_eq!(
                error.kind(),
                DatabaseErrorKind::NotNullViolation,
                "{data_type} as a {path}: {error}"
            );
            assert!(error.as_any().is::<ClickhouseError>());
        }
        assert_eq!(one(&db, "select count() from driver_null").await, Value::I64(0));
    }
    run(&db, "drop table driver_null").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn counts_come_from_inserts_only_and_an_update_is_applied_when_it_returns() {
    let db = kiseri();
    table(&db, "driver_counts", "id Int64, name String").await;
    let rows: Vec<Vec<(&str, Value)>> = (0..100_000)
        .map(|id| vec![("id", Value::I64(id)), ("name", format!("wizard {id}").into())])
        .collect();
    let inserted = db
        .insert_into("driver_counts")
        .values(rows)
        .execute_result()
        .await
        .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(100_000));
    let expression = with_value("insert into driver_counts (id, name) values (-1, ", "Peeves".into(), ")");
    expression.execute(&db).await.unwrap();
    let copied = db
        .insert_into("driver_counts")
        .columns(["id", "name"])
        .expression(
            db.select_from("driver_counts")
                .select(["id", "name"])
                .and_where("id", "<", 5),
        )
        .execute_result()
        .await
        .unwrap();
    assert_eq!(copied.num_inserted_or_updated_rows, Some(6));

    db.update_table("driver_counts")
        .set("name", "Nick")
        .and_where("id", "<", 10)
        .execute()
        .await
        .unwrap();
    assert_eq!(
        one(&db, "select count() from driver_counts where name = 'Nick'").await,
        Value::I64(17)
    );
    db.delete_from("driver_counts")
        .and_where("name", "=", "Nick")
        .execute()
        .await
        .unwrap();
    assert_eq!(one(&db, "select count() from driver_counts").await, Value::I64(99_990));
    run(&db, "drop table driver_counts").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn a_thousand_parameters_run_and_one_more_is_refused_before_it_is_sent() {
    let db = kiseri();
    let select = |count: i64| {
        db.select_from("system.one")
            .select("dummy")
            .and_where("dummy", "in", (0..count).collect::<Vec<_>>())
    };
    assert_eq!(select(1000).execute().await.unwrap().len(), 1);
    let error = select(1001).execute().await.unwrap_err();
    assert!(
        matches!(&error, Error::Driver(inner) if inner.to_string().contains("1001") && inner.to_string().contains("at most 1000")),
        "{error}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn a_stream_yields_every_row_and_an_error_in_the_middle_ends_it() {
    let db = kiseri();
    let numbers = |limit: i64| db.select_from("system.numbers").select("number").limit(limit);
    let mut stream = pin!(numbers(250_000).stream(1000));
    let mut expected = 0;
    while let Some(row) = next(&mut stream).await {
        assert_eq!(row.unwrap().get::<i64>("number").unwrap(), expected);
        expected += 1;
    }
    assert_eq!(expected, 250_000);

    // Small blocks of wide rows: the server sends what fills its buffer, so many megabytes are on
    // their way before it reaches the row that fails.
    let failing = db
        .select_from("system.numbers")
        .select_expr(|_| {
            [
                sql::raw("throwIf(number = 40000, 'the Hogwarts Express is late')").as_("n"),
                sql::raw("repeat('x', 1000)").as_("steam"),
            ]
        })
        .limit(50_000)
        .modify_end(sql::raw("settings max_block_size = 1000, max_threads = 1"));
    let mut stream = pin!(failing.stream(1000));
    let mut rows = 0;
    let error = loop {
        match next(&mut stream).await {
            Some(Ok(_)) => rows += 1,
            Some(Err(error)) => break error,
            None => panic!("the stream ended after {rows} rows with no error"),
        }
    };
    assert!(rows > 0 && rows <= 40_000, "{rows}");
    assert_eq!(code(&error), "395");
    assert!(next(&mut stream).await.is_none());
    assert_eq!(code(&failing.execute().await.unwrap_err()), "395");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn errors_have_their_code_and_no_row_values() {
    let db = kiseri();
    let error = db.select_from("azkaban").select_all().execute().await.unwrap_err();
    assert_eq!(code(&error), "60");

    run(&db, "drop table if exists driver_check").await;
    run(
        &db,
        "create table driver_check (name String, constraint short_name check length(name) < 5) engine = MergeTree order by name",
    )
    .await;
    let error = db
        .insert_into("driver_check")
        .values([("name", "Voldemort".into())])
        .execute()
        .await
        .unwrap_err();
    let Error::Database(error) = error else {
        panic!("{error:?}")
    };
    assert_eq!(error.kind(), DatabaseErrorKind::CheckViolation);
    assert_eq!((error.constraint(), error.table()), (Some("short_name"), Some("driver_check")));
    // Not a number: the message holds the table's random UUID, which can contain its digits.
    assert!(!format!("{error} {error:?}").contains("Voldemort"), "{error}");
    run(&db, "drop table driver_check").await;

    let error = db
        .transaction()
        .execute(async |_| Ok::<_, Error>(()))
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::UnsupportedClause {
                clause: "a transaction",
                dialect: "ClickHouse"
            }
        ),
        "{error}"
    );

    let wrong = url().replacen("kiseri:kiseri@", "kiseri:alohomora@", 1);
    let wrong = Kiseri::new(ClickhouseDialect::new(ClickhouseDriver::connect(&wrong).unwrap()));
    let error = sql::raw("select 1").execute(&wrong).await.unwrap_err();
    assert_eq!(code(&error), "516");
    assert!(!format!("{error} {error:?}").contains("alohomora"));
    let nowhere = ClickhouseDriver::connect("clickhouse://harry:alohomora@127.0.0.1:1/db").unwrap();
    let error = sql::raw("select 1")
        .execute(&Kiseri::new(ClickhouseDialect::new(nowhere)))
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::Driver(_)) && !format!("{error:?}").contains("alohomora"),
        "{error:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn settings_are_sent_and_the_default_ones_can_be_turned_off() {
    let join = "select b.x from (select 1 as x) as a left join (select 2 as x) as b on a.x = b.x";
    assert_eq!(one(&kiseri(), join).await, Value::Null);
    let bare = ClickhouseDriver::builder(&url())
        .default_settings(false)
        .setting("max_result_rows", "2")
        .build()
        .unwrap();
    let bare = Kiseri::new(ClickhouseDialect::new(bare));
    assert_eq!(one(&bare, join).await, Value::I64(0));
    assert_eq!(one(&bare, "select getSetting('max_result_rows')").await, Value::I64(2));
    let error = sql::raw("select '{}'::JSON as j").execute(&bare).await.unwrap_err();
    assert!(
        error.to_string().contains("output_format_binary_write_json_as_string"),
        "{error}"
    );
}

/// How many statements that hold `marker` the server runs.
fn running(marker: &str) -> String {
    // Split, so the statement does not count itself.
    let (head, tail) = marker.split_at(4);
    format!("select count() from system.processes where query like concat('%{head}', '{tail}%')")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn a_dropped_select_is_stopped_and_an_ignored_one_goes_on() {
    let db = kiseri();
    for (strategy, marker, after) in [
        (CancelStrategy::CancelQuery, "drop_cancel", 0),
        (CancelStrategy::KillSession, "drop_kill", 0),
        (CancelStrategy::IgnoreQuery, "drop_ignore", 1),
    ] {
        // Four seconds of sleep with nothing to send, so only a kill stops it early.
        let statement = sql::raw(AssertSqlSafe(format!(
            "select sum(sleepEachRow(0.1)) as {marker} from numbers(40) settings max_block_size = 5"
        )));
        let own =
            Kiseri::new(ClickhouseDialect::new(ClickhouseDriver::connect(&url()).unwrap()).cancel_strategy(strategy));
        let task = tokio::spawn(async move { statement.execute(&own).await });
        eventually(&db, &running(marker), 1).await;
        task.abort();
        let _ = task.await;
        tokio::time::sleep(Duration::from_millis(1000)).await;
        assert_eq!(one(&db, &running(marker)).await, Value::I64(after), "{strategy:?}");
        eventually(&db, &running(marker), 0).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn a_dropped_mutation_stops_waiting_and_the_next_statement_runs() {
    let db = kiseri();
    table(&db, "driver_mutation", "id Int64, slow UInt8").await;
    run(&db, "insert into driver_mutation select number, 0 from numbers(30)").await;
    let other = db.clone();
    let task = tokio::spawn(async move {
        other
            .update_table("driver_mutation")
            .set("slow", sql::raw("sleepEachRow(0.1) + 1"))
            .execute()
            .await
    });
    let marker = "update \"slow\"";
    eventually(&db, &running(marker), 1).await;
    task.abort();
    let _ = task.await;
    eventually(&db, &running(marker), 0).await;
    // The change itself had started, and the server finishes it.
    eventually(&db, "select countIf(slow = 1) from driver_mutation", 30).await;
    run(&db, "drop table driver_mutation").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn a_statement_dropped_the_moment_it_is_sent_does_not_go_on() {
    let db = kiseri();
    for wait in [0, 1, 2, 5, 10] {
        let statement =
            sql::raw("select sum(sleepEachRow(0.1)) as drop_early from numbers(80) settings max_block_size = 1");
        let _ = tokio::time::timeout(Duration::from_millis(wait), statement.execute(&db)).await;
    }
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(one(&db, &running("drop_early")).await, Value::I64(0));
}

/// A database of the test's own, because the lock is one table per database.
async fn database(name: &str) -> Kiseri {
    let db = kiseri();
    run(&db, format!("drop database if exists {name}")).await;
    run(&db, format!("create database {name}")).await;
    let base = url();
    let base = base.rsplit_once('/').unwrap().0;
    Kiseri::new(ClickhouseDialect::new(
        ClickhouseDriver::connect(&format!("{base}/{name}")).unwrap(),
    ))
}

fn migrations(delay: &str) -> Vec<Migration> {
    let text = |body: &str| format!("-- +kiseri-up\n{body}\n");
    vec![
        Migration::sql(
            "00000001_create_wizard.sql",
            &text("create table wizard (id Int64, name String) engine = MergeTree order by id;"),
        ),
        Migration::sql("00000002_wait.sql", &text(&format!("select sleep({delay});"))),
        Migration::sql("00000003_seed.sql", &text("insert into wizard values (1, 'Harry');")),
    ]
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn two_migrators_at_once_run_every_migration_once() {
    let db = database("kiseri_driver_two").await;
    let (first, second) = (Migrator::new(&db, migrations("1")), Migrator::new(&db, migrations("1")));
    let (first, second) = tokio::join!(first.migrate_to_latest(), second.migrate_to_latest());
    let mut ran = [first.unwrap().len(), second.unwrap().len()];
    ran.sort_unstable();
    assert_eq!(ran, [0, 3]);
    assert_eq!(one(&db, "select count() from wizard").await, Value::I64(1));
    assert_eq!(one(&db, "select count() from kiseri_migration").await, Value::I64(3));
    assert_eq!(one(&db, "exists table kiseri_migration_lock").await, Value::I64(0));
    run(&db, "drop database kiseri_driver_two").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL, and takes a minute"]
async fn a_migrator_dropped_half_way_leaves_a_lock_the_next_error_names() {
    let db = database("kiseri_driver_dropped").await;
    let own = db.clone();
    let task = tokio::spawn(async move { Migrator::new(&own, migrations("3")).migrate_to_latest().await });
    eventually(
        &db,
        "select count() from system.tables where database = currentDatabase() and name = 'wizard'",
        1,
    )
    .await;
    task.abort();
    let _ = task.await;
    let tables = db.introspection().get_tables().await.unwrap();
    assert_eq!(tables.iter().map(|table| table.name.as_str()).collect::<Vec<_>>(), ["wizard"]);

    let error = Migrator::new(&db, migrations("0"))
        .migrate_to_latest()
        .await
        .unwrap_err();
    assert!(error.to_string().contains("drop table kiseri_migration_lock"), "{error}");

    run(&db, "drop table kiseri_migration_lock").await;
    let ran = Migrator::new(&db, migrations("3")).migrate_to_latest().await.unwrap();
    assert_eq!(ran.len(), 2);
    run(&db, "drop database kiseri_driver_dropped").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs CLICKHOUSE_URL"]
async fn a_lock_taken_over_stops_the_run_and_stays() {
    let db = database("kiseri_driver_lost").await;
    let own = db.clone();
    let task = tokio::spawn(async move { Migrator::new(&own, migrations("2")).migrate_to_latest().await });
    eventually(
        &db,
        "select count() from system.tables where database = currentDatabase() and name = 'wizard'",
        1,
    )
    .await;
    run(&db, "drop table kiseri_migration_lock").await;
    run(&db, "create table kiseri_migration_lock (n Int8) engine = MergeTree order by n").await;
    let error = task.await.unwrap().unwrap_err();
    let Error::Migration(error) = &error else {
        panic!("{error:?}")
    };
    let MigrationError::Failed { cause, .. } = &**error else {
        panic!("{error:?}")
    };
    assert!(
        matches!(&**cause, Error::Migration(cause) if matches!(**cause, MigrationError::LockLost)),
        "{cause:?}"
    );
    assert_eq!(one(&db, "select count() from wizard").await, Value::I64(0));
    assert_eq!(one(&db, "exists table kiseri_migration_lock").await, Value::I64(1));
    run(&db, "drop database kiseri_driver_lost").await;
}
