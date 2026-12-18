//! The driver against a real Postgres (`DATABASE_URL`, see `.env.example`). Each test builds its
//! own schema, points the pool at it with `search_path`, and drops only that schema.
//!
//! Ignored by default; `just test-pg` runs them with `--include-ignored`. The feature variants
//! (`json`, `uuid`, `jiff`) run when those features are on (`--all-features`).

#![cfg(all(feature = "driver", feature = "runtime-tokio"))]

mod common;

use std::time::Duration;

use kiseri::driver::Driver;
use kiseri::{Error, Kiseri, Value};
use kiseri_postgres::PostgresDialect;
use kiseri_postgres::{PostgresDriver, PostgresError};

use common::{Fixture, database_url};

#[test]
fn debug_output_leaves_the_password_out() {
    let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts").unwrap();
    let printed = format!("{driver:?}");
    assert!(printed.contains("hermione"), "{printed}");
    assert!(!printed.contains("crookshanks"), "{printed}");

    let error =
        PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:notaport/hogwarts").unwrap_err();
    let printed = format!("{error} {error:?}");
    assert!(!printed.contains("crookshanks"), "{printed}");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn connect_runs_a_query_through_the_default_pool() {
    let driver = PostgresDriver::connect(&database_url()).unwrap();
    let db = Kiseri::new(PostgresDialect::new(driver));
    let rows = db
        .select_from("pg_catalog.pg_namespace")
        .select("nspname")
        .and_where("nspname", "=", "pg_catalog")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String>("nspname").unwrap(), "pg_catalog");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn an_unreachable_server_is_a_driver_error() {
    let driver = PostgresDriver::connect("postgres://kiseri:kiseri@127.0.0.1:1/none").unwrap();
    let db = Kiseri::new(PostgresDialect::new(driver));
    let result = db.select_from("wizard").select_all().execute().await;
    assert!(matches!(result, Err(Error::Driver(_))));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_malformed_url_is_a_driver_error() {
    assert!(matches!(PostgresDriver::connect("not a url ["), Err(Error::Driver(_))));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn parameters_bind_to_int2_int4_and_int8_columns() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    // `age` is int2, `house_id` and `id` are int4, `spell.id` is int8, `limit` is int8; every one
    // gets the same `Value::I64`.
    let by_age = db
        .select_from("wizard")
        .select("id")
        .and_where("age", "=", 16)
        .execute()
        .await
        .unwrap();
    assert_eq!(by_age.len(), 1);
    let by_id = db
        .select_from("wizard")
        .select("id")
        .and_where("id", "=", 2)
        .execute()
        .await
        .unwrap();
    assert_eq!(by_id[0].get::<i64>("id").unwrap(), 2);
    let spell = db
        .select_from("spell")
        .select("name")
        .and_where("id", "=", 3_i64)
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(spell.get::<String>("name").unwrap(), "Sectumsempra");
    let big = db
        .select_from("spell")
        .select("id")
        .and_where("id", "<", i64::MAX)
        .execute()
        .await
        .unwrap();
    assert_eq!(big.len(), 3);

    // A value too large for the column's type is refused before it reaches the server.
    let too_big = db
        .select_from("wizard")
        .select("id")
        .and_where("age", "=", 40_000)
        .execute()
        .await;
    assert!(matches!(too_big, Err(Error::Driver(_))));
    let too_big = db
        .select_from("wizard")
        .select("id")
        .and_where("id", "=", 3_000_000_000_i64)
        .execute()
        .await;
    assert!(matches!(too_big, Err(Error::Driver(_))));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn numbers_text_and_bytes_round_trip() {
    let fixture = Fixture::new().await;
    fixture
        .batch("create table sample (n numeric(12, 3), b bytea, t text, v varchar(8), c char(4), f4 float4, f8 float8, oid_ oid)")
        .await;
    let db = &fixture.db;
    let inserted = db
        .insert_into("sample")
        .values([
            ("n", Value::from(2.5)),
            ("b", Value::from(vec![0_u8, 255, 7])),
            ("t", Value::from("Hogwarts")),
            ("v", Value::from("Dobby")),
            ("c", Value::from("Ron")),
            ("f4", Value::from(1.5)),
            ("f8", Value::from(-0.25)),
            ("oid_", Value::from(42)),
        ])
        .execute_result()
        .await
        .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(1));
    db.insert_into("sample")
        .values([("n", Value::from(-1234567)), ("t", Value::Null)])
        .execute()
        .await
        .unwrap();

    let rows = db
        .select_from("sample")
        .select_all()
        .order_by("n")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows[0].get::<String>("n").unwrap(), "-1234567.000");
    assert!(matches!(rows[0].values()[2], Value::Null));
    assert_eq!(rows[1].get::<String>("n").unwrap(), "2.500");
    assert_eq!(rows[1].get::<Vec<u8>>("b").unwrap(), [0, 255, 7]);
    assert_eq!(rows[1].get::<String>("t").unwrap(), "Hogwarts");
    assert_eq!(rows[1].get::<String>("v").unwrap(), "Dobby");
    assert_eq!(rows[1].get::<String>("c").unwrap(), "Ron ");
    assert_eq!(rows[1].get::<f64>("f4").unwrap(), 1.5);
    assert_eq!(rows[1].get::<f64>("f8").unwrap(), -0.25);
    assert_eq!(rows[1].get::<i64>("oid_").unwrap(), 42);

    let spells = db
        .select_from("spell")
        .select(["id", "mana"])
        .order_by("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(spells[0].get::<String>("mana").unwrap(), "12.50");
    assert_eq!(spells[2].get::<String>("mana").unwrap(), "30.00");
    let cheap = db
        .select_from("spell")
        .select("name")
        .and_where("mana", "<", 2)
        .execute()
        .await
        .unwrap();
    assert_eq!(cheap.len(), 1);
    let weak = db
        .select_from("spell")
        .select("name")
        .and_where("power", "<", 2.0)
        .execute()
        .await
        .unwrap();
    assert_eq!(weak[0].get::<String>("name").unwrap(), "Wingardium Leviosa");

    // A column type with no `Value` names the column instead of guessing.
    fixture
        .batch("create table net (addr inet); insert into net values ('127.0.0.1')")
        .await;
    let result = db.select_from("net").select_all().execute().await;
    assert!(matches!(result, Err(Error::Decode { column, .. }) if column == "addr"));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn constraint_errors_carry_the_sqlstate_and_keep_the_detail_out_of_their_text() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    let unique = db
        .insert_into("house")
        .values([("id", Value::from(9)), ("name", Value::from("Gryffindor"))])
        .execute()
        .await
        .unwrap_err();
    let Error::Database(database) = &unique else {
        unreachable!()
    };
    assert_eq!(database.constraint(), Some("house_name_key"));
    assert_eq!(database.table(), Some("house"));
    let postgres = database.as_any().downcast_ref::<PostgresError>().unwrap();
    assert_eq!(postgres.db_error().schema(), Some(fixture.schema.as_str()));
    // The server's detail names the duplicate row (`Key (name)=(Gryffindor)`); the error keeps it
    // out of its text and its source chain, and `db_error()` still has it.
    assert!(
        postgres
            .db_error()
            .detail()
            .is_some_and(|detail| detail.contains("Gryffindor"))
    );
    assert!(!format!("{unique}").contains("Gryffindor"), "{unique}");
    assert!(!format!("{unique:?}").contains("Gryffindor"), "{unique:?}");
    assert!(std::error::Error::source(postgres).is_none());

    let foreign_key = db
        .insert_into("wizard")
        .values([("first_name", Value::from("Tom")), ("house_id", Value::from(99))])
        .execute()
        .await
        .unwrap_err();
    let Error::Database(database) = &foreign_key else {
        unreachable!()
    };
    assert_eq!(database.code(), Some("23503"));
    assert_eq!(database.constraint(), Some("wizard_house_id_fkey"));
    assert_eq!(database.table(), Some("wizard"));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_busy_pool_times_out_with_connection_busy() {
    let fixture = Fixture::with_pool_size(1).await;
    let held = fixture.driver.acquire_connection().await.unwrap();
    let result = fixture.db.select_from("house").select_all().execute().await;
    assert!(matches!(result, Err(Error::ConnectionBusy)));
    fixture.driver.release_connection(held).await.unwrap();
    assert_eq!(
        fixture
            .db
            .select_from("house")
            .select_all()
            .execute()
            .await
            .unwrap()
            .len(),
        4
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_connection_block_holds_one_connection_of_the_pool() {
    let fixture = Fixture::with_pool(2, Duration::from_secs(5)).await;
    let db = &fixture.db;
    let backends = db
        .connection(async |conn| {
            conn.select_from("house").select_all().execute().await?;
            conn.select_from("spell").select_all().execute().await?;
            // The block holds its connection, so this query opens the pool's second one.
            db.select_from("house").select_all().execute().await?;
            Ok::<_, Error>(fixture.backend_states().await.len())
        })
        .await
        .unwrap();
    assert_eq!(backends, 2);
    // Both went back to the pool: it is full and idle, with none held.
    assert!(fixture.backend_states().await.iter().all(|state| state == "idle"));
}

#[cfg(feature = "json")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn json_binds_to_a_json_column() {
    let fixture = Fixture::new().await;
    fixture.batch("create table potion (id int4 primary key, a json)").await;
    let document = serde_json::json!({"name": "Polyjuice", "steps": [1, 2, 3], "brewed": null});
    fixture
        .db
        .insert_into("potion")
        .values([("id", Value::from(1)), ("a", Value::Json(document.clone()))])
        .execute()
        .await
        .unwrap();
    let row = fixture
        .db
        .select_from("potion")
        .select_all()
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<serde_json::Value>("a").unwrap(), document);
}

#[cfg(feature = "jiff")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_utc_instant_does_not_bind_to_a_zoneless_column() {
    let fixture = Fixture::new().await;
    fixture
        .batch("create table lesson (dt timestamp, ts timestamptz)")
        .await;
    let timestamp: jiff::Timestamp = "1992-06-24T12:30:00Z".parse().unwrap();
    let wrong = fixture
        .db
        .select_from("lesson")
        .select_all()
        .and_where("dt", "=", Value::Timestamp(timestamp))
        .execute()
        .await;
    assert!(matches!(wrong, Err(Error::Driver(_))));
    let wrong = fixture
        .db
        .select_from("lesson")
        .select_all()
        .and_where("ts", "=", Value::DateTime(jiff::civil::datetime(1991, 9, 1, 11, 0, 0, 0)))
        .execute()
        .await;
    assert!(matches!(wrong, Err(Error::Driver(_))));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_required_tls_without_a_connector_fails_instead_of_connecting_in_the_clear() {
    // The URL asks for TLS and `connect` has no connector, so the connection must not open.
    let url = format!(
        "{}{}sslmode=require",
        database_url(),
        if database_url().contains('?') { '&' } else { '?' }
    );
    let driver = PostgresDriver::connect(&url).unwrap();
    let db = Kiseri::new(PostgresDialect::new(driver));
    let result = db.select_from("pg_catalog.pg_namespace").select_all().execute().await;
    assert!(matches!(result, Err(Error::Driver(_))), "{result:?}");
}

#[cfg(feature = "runtime-smol")]
#[test]
#[ignore = "needs DATABASE_URL"]
fn the_driver_runs_a_query_and_a_cancel_on_smol_without_tokio() {
    use kiseri::CancelStrategy;
    use kiseri_postgres::SmolRuntime;

    // A pool of one has no room for a control connection, so the cancel goes out as a request
    // over a socket of the smol runtime.
    let driver = PostgresDriver::builder(&database_url())
        .runtime(SmolRuntime::new())
        .max_size(1)
        .wait_timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    let db = Kiseri::new(PostgresDialect::new(driver));
    async_io::block_on(async {
        let rows = db
            .select_from("pg_catalog.pg_namespace")
            .select("nspname")
            .execute()
            .await
            .unwrap();
        assert!(rows.len() >= 2);

        let slow = db
            .select_from("pg_catalog.pg_namespace")
            .select("nspname")
            .and_where(
                "oid",
                ">",
                kiseri::sql::raw(kiseri::sql::AssertSqlSafe("(select count(*) - 1 from pg_sleep(30))")),
            )
            .cancel_strategy(CancelStrategy::CancelQuery);
        let started = std::time::Instant::now();
        let timed_out = async_io::Timer::after(Duration::from_millis(300));
        let outcome = finishes_before(slow.execute(), timed_out).await;
        assert!(outcome.is_none(), "the slow query must still be running when the timer fires");
        // The dropped query was cancelled and its connection replaced: the pool answers again.
        let rows = db
            .select_from("pg_catalog.pg_namespace")
            .select("nspname")
            .execute()
            .await
            .unwrap();
        assert!(rows.len() >= 2);
        assert!(started.elapsed() < Duration::from_secs(10));
    });
}

/// `Some` when `work` finishes first, `None` when `timer` does; the loser is dropped.
#[cfg(feature = "runtime-smol")]
async fn finishes_before<T>(
    work: impl std::future::Future<Output = T>,
    timer: impl std::future::Future<Output = std::time::Instant>,
) -> Option<T> {
    use std::pin::pin;
    use std::task::Poll;

    let (mut work, mut timer) = (pin!(work), pin!(timer));
    std::future::poll_fn(|cx| {
        if let Poll::Ready(output) = work.as_mut().poll(cx) {
            return Poll::Ready(Some(output));
        }
        timer.as_mut().poll(cx).map(|_| None)
    })
    .await
}

/// A connector that secures nothing and records the server name it was asked for.
#[cfg(feature = "tls")]
struct RecordingConnector(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

#[cfg(feature = "tls")]
impl<S> tokio_postgres::tls::MakeTlsConnect<S> for RecordingConnector {
    type Stream = tokio_postgres::tls::NoTlsStream;
    type TlsConnect = tokio_postgres::NoTls;
    type Error = tokio_postgres::tls::NoTlsError;

    fn make_tls_connect(&mut self, domain: &str) -> Result<tokio_postgres::NoTls, Self::Error> {
        self.0.lock().unwrap().push(domain.to_owned());
        Ok(tokio_postgres::NoTls)
    }
}

#[cfg(feature = "tls")]
#[tokio::test]
async fn the_builder_accepts_a_tls_connector() {
    // A connector from a crate such as `postgres-native-tls` has the same shape as `NoTls`:
    // `MakeTlsConnect` for any stream. Nothing connects until the first query.
    let built = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:5432/hogwarts?sslmode=require")
        .runtime(kiseri_postgres::TokioRuntime::new())
        .tls(tokio_postgres::NoTls)
        .build();
    assert!(built.is_ok());
}

#[cfg(feature = "tls")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn the_connector_is_asked_for_the_host_name_not_the_address_dialed() {
    use std::net::ToSocketAddrs;
    use std::sync::{Arc, Mutex};

    let real: tokio_postgres::Config = database_url().parse().unwrap();
    let Some(tokio_postgres::config::Host::Tcp(host)) = real.get_hosts().first() else {
        panic!("DATABASE_URL must name a TCP host");
    };
    let port = real.get_ports().first().copied().unwrap_or(5432);
    // `localhost` may resolve to `::1` first, and a test server that publishes its port on 127.0.0.1
    // only answers on the IPv4 address.
    let addresses: Vec<_> = (host.as_str(), port).to_socket_addrs().unwrap().collect();
    let address = addresses
        .iter()
        .find(|address| address.is_ipv4())
        .unwrap_or(&addresses[0])
        .ip();
    let quoted = |text: Option<&str>| text.unwrap_or_default().replace('\\', "\\\\").replace('\'', "\\'");
    let password = real.get_password().map(String::from_utf8_lossy);
    // The host name is a name the address does not answer to: only a connector told the `host` of
    // the settings can verify a certificate against it.
    let settings = format!(
        "host=hogwarts.example.com hostaddr={address} port={port} user='{}' password='{}' dbname='{}'",
        quoted(real.get_user()),
        quoted(password.as_deref()),
        quoted(real.get_dbname())
    );
    let asked = Arc::new(Mutex::new(Vec::new()));
    let driver = PostgresDriver::builder(&settings)
        .runtime(kiseri_postgres::TokioRuntime::new())
        .tls(RecordingConnector(Arc::clone(&asked)))
        .build()
        .unwrap();
    let db = Kiseri::new(PostgresDialect::new(driver));
    let rows = db
        .select_from("pg_catalog.pg_namespace")
        .select("nspname")
        .execute()
        .await
        .unwrap();
    assert!(rows.len() >= 2);
    assert_eq!(*asked.lock().unwrap(), ["hogwarts.example.com"]);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn delete_using_removes_rows_that_match_another_table() {
    let fixture = Fixture::with_seed(2, Duration::from_secs(1), kiseri_conformance::seed::POSTGRES).await;
    let db = &fixture.db;

    let deleted = db
        .delete_from("wizard")
        .using("house")
        .and_where_ref("house.id", "=", "wizard.house_id")
        .and_where("house.name", "=", "Slytherin")
        .returning("first_name")
        .execute()
        .await
        .unwrap();
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].get::<String>("first_name").unwrap(), "Draco");

    // A join after `using`, with the second condition in the callback.
    let deleted = db
        .delete_from("wizard")
        .using("spell")
        .inner_join_on("house", |join| {
            join.on_ref("house.id", "=", "spell.id")
                .on("house.name", "=", "Gryffindor")
        })
        .and_where_ref("wizard.house_id", "=", "house.id")
        .returning("wizard.first_name")
        .execute()
        .await
        .unwrap();
    assert_eq!(deleted.len(), 3);

    let left = db
        .select_from("wizard")
        .select("first_name")
        .order_by("id")
        .execute()
        .await
        .unwrap();
    let left: Vec<String> = left.iter().map(|row| row.get("first_name").unwrap()).collect();
    assert_eq!(left, ["Luna", "Cedric"]);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn lateral_joins_read_the_row_on_their_left() {
    let fixture = Fixture::with_seed(2, Duration::from_secs(1), kiseri_conformance::seed::POSTGRES).await;
    let db = &fixture.db;

    // The first wizard of each house, which a plain join cannot express.
    let rows = db
        .select_from("house")
        .inner_join_lateral(
            db.select_from("wizard")
                .select("first_name")
                .and_where_ref("wizard.house_id", "=", "house.id")
                .order_by("wizard.id")
                .limit(1)
                .as_("w"),
            |join| join.on_true(),
        )
        .select(["house.name as house", "w.first_name"])
        .order_by("house.id")
        .execute()
        .await
        .unwrap();
    let pairs: Vec<(String, String)> = rows
        .iter()
        .map(|row| (row.get("house").unwrap(), row.get("first_name").unwrap()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("Gryffindor".to_owned(), "Harry".to_owned()),
            ("Slytherin".to_owned(), "Draco".to_owned()),
            ("Hufflepuff".to_owned(), "Cedric".to_owned()),
            ("Ravenclaw".to_owned(), "Luna".to_owned()),
        ]
    );

    // A left lateral join keeps a spell with no match, with a null in its place.
    let rows = db
        .select_from("spell")
        .left_join_lateral(
            db.select_from("wizard")
                .select("first_name")
                .and_where_ref("wizard.id", "=", "spell.id")
                .and_where("wizard.house_id", "=", 1)
                .as_("w"),
            |join| join.on_true(),
        )
        .select(["spell.name", "w.first_name"])
        .order_by("spell.id")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows.len(), 3);
    let wizards: Vec<Option<String>> = rows.iter().map(|row| row.get("first_name").unwrap()).collect();
    assert_eq!(wizards, [Some("Harry".to_owned()), Some("Hermione".to_owned()), None]);

    let rows = db
        .select_from("house")
        .cross_join_lateral(
            db.select_from("wizard")
                .select("first_name")
                .and_where_ref("wizard.house_id", "=", "house.id")
                .and_where("wizard.year", "=", None::<i32>)
                .as_("w"),
        )
        .select(["house.name", "w.first_name"])
        .execute()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String>("first_name").unwrap(), "Albus");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn aggregates_take_within_group_and_a_table_wildcard() {
    let fixture = Fixture::with_seed(2, Duration::from_secs(1), kiseri_conformance::seed::POSTGRES).await;
    let db = &fixture.db;

    let row = db
        .select_from("wizard")
        .select_expr(|eb| {
            [
                eb.fn_()
                    .agg("percentile_cont", [kiseri::sql::raw("0.5")])
                    .within_group_order_by(eb.cast("year", "double precision"))
                    .as_("median"),
                eb.fn_().count_all_from("wizard").as_("wizards"),
                eb.fn_()
                    .agg("string_agg", ("first_name", kiseri::sql::raw("','")))
                    .order_by(("first_name", "desc"))
                    .filter_where("house_id", "=", 1)
                    .as_("names"),
            ]
        })
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<f64>("median").unwrap(), 5.0);
    assert_eq!(row.get::<i64>("wizards").unwrap(), 6);
    assert_eq!(row.get::<String>("names").unwrap(), "Hermione,Harry,Albus");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn intersect_all_except_all_and_parenthesized_operands_run() {
    let fixture = Fixture::with_seed(2, Duration::from_secs(1), kiseri_conformance::seed::POSTGRES).await;
    let db = &fixture.db;

    let ids = |rows: Vec<kiseri::Row>| rows.iter().map(|row| row.get::<i32>("id").unwrap()).collect::<Vec<_>>();
    let rows = db
        .select_from("wizard")
        .select("house_id as id")
        .intersect_all(
            db.select_from("wizard")
                .select("house_id as id")
                .and_where("year", "=", 5),
        )
        .order_by("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(ids(rows), [1, 1, 2]);

    let rows = db
        .select_from("wizard")
        .select("house_id as id")
        .except_all(db.select_from("house").select("id").and_where("id", "=", 1))
        .order_by("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(ids(rows), [1, 1, 2, 3, 4]);

    let rows = db
        .select_from("house")
        .select("id")
        .union(|eb: &kiseri::ExpressionBuilder| {
            eb.parens(eb.select_from("wizard").select("id").order_by(("id", "desc")).limit(2))
        })
        .order_by("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(ids(rows), [1, 2, 3, 4, 5, 6]);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn distinct_on_row_locks_and_on_constraint_run() {
    let fixture = Fixture::with_seed(2, Duration::from_secs(1), kiseri_conformance::seed::POSTGRES).await;
    let db = &fixture.db;

    let rows = db
        .select_from("wizard")
        .select(["house_id", "first_name"])
        .distinct_on(["house_id"])
        .order_by("house_id")
        .order_by("id")
        .execute()
        .await
        .unwrap();
    let names: Vec<String> = rows.iter().map(|row| row.get("first_name").unwrap()).collect();
    assert_eq!(names, ["Harry", "Draco", "Cedric", "Luna"]);

    // Every row lock, and `nowait` and `skip locked` after a strength, run inside a transaction.
    let trx = db.start_transaction().execute().await.unwrap();
    let locks: [fn(kiseri::query_builder::SelectQueryBuilder) -> kiseri::query_builder::SelectQueryBuilder; 6] = [
        |q| q.for_update(),
        |q| q.for_share(),
        |q| q.for_no_key_update(),
        |q| q.for_key_share(),
        |q| q.for_update().no_wait(),
        |q| q.for_update().skip_locked(),
    ];
    for lock in locks {
        let rows = lock(trx.select_from("house").select("id").and_where("id", "=", 1))
            .execute()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
    }
    trx.rollback().await.unwrap();

    let result = db
        .insert_into("house")
        .values([("name", "Gryffindor".into())])
        .on_conflict(|oc| oc.constraint("house_name_key").do_nothing())
        .execute_result()
        .await
        .unwrap();
    assert_eq!(result.num_inserted_or_updated_rows, Some(0));
    let row = db
        .insert_into("house")
        .values([("name", "Gryffindor".into()), ("founder", "Godric".into())])
        .on_conflict(|oc| oc.constraint("house_name_key").set("founder", "Godric"))
        .returning("founder")
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<String>("founder").unwrap(), "Godric");

    let error = db
        .insert_into("house")
        .values([("name", "Ravenclaw".into())])
        .or_ignore()
        .execute()
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            kiseri::Error::UnsupportedClause {
                dialect: "Postgres",
                ..
            }
        ),
        "{error:?}"
    );
}

#[cfg(feature = "json")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn json_helpers_read_children_as_nested_json() {
    use kiseri::sql;
    use kiseri_postgres::helpers::{json_array_from, json_build_object, json_object_from};

    let fixture = Fixture::with_seed(2, Duration::from_secs(1), kiseri_conformance::seed::POSTGRES).await;
    let db = &fixture.db;

    let row = db
        .select_from("house")
        .select_expr(|_| {
            [
                json_array_from(
                    db.select_from("wizard")
                        .select(["first_name", "year"])
                        .and_where_ref("wizard.house_id", "=", "house.id")
                        .order_by("wizard.id"),
                )
                .as_("wizards"),
                json_array_from(
                    db.select_from("wizard")
                        .select("first_name")
                        .and_where_ref("wizard.house_id", "=", "house.id")
                        .and_where("wizard.year", ">", 100),
                )
                .as_("nobody"),
                json_object_from(
                    db.select_from("wizard")
                        .select_all()
                        .and_where_ref("wizard.house_id", "=", "house.id")
                        .order_by("wizard.id")
                        .limit(1),
                )
                .as_("first_wizard"),
                json_build_object([
                    ("house", sql::ref_("house.name")),
                    ("founder", sql::ref_("house.founder")),
                ])
                .as_("card"),
            ]
        })
        .and_where("house.id", "=", 1)
        .execute_take_first_or_throw()
        .await
        .unwrap();

    let json = |column: &str| row.get::<serde_json::Value>(column).unwrap();
    assert_eq!(
        json("wizards"),
        serde_json::json!([
            {"first_name": "Harry", "year": 5},
            {"first_name": "Hermione", "year": 5},
            {"first_name": "Albus", "year": null},
        ])
    );
    assert_eq!(json("nobody"), serde_json::json!([]));
    assert_eq!(json("first_wizard")["first_name"], "Harry");
    assert_eq!(
        json("card"),
        serde_json::json!({"house": "Gryffindor", "founder": "Godric Gryffindor"})
    );
}

#[cfg(feature = "json")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_json_column_is_traversed_by_operator_chains_and_refuses_paths() {
    use kiseri::JsonOp;

    let fixture = Fixture::with_seed(2, Duration::from_secs(1), kiseri_conformance::seed::POSTGRES).await;
    let db = &fixture.db;
    let document = serde_json::json!({"owner": {"name": "Harry", "wands": ["holly", "elder"], "it's": "a \\ quote\""}});
    db.insert_into("artifact")
        .values([("doc", Value::Json(document))])
        .execute()
        .await
        .unwrap();

    let row = db
        .select_from("artifact")
        .select_expr(|eb| {
            [
                eb.ref_json("doc", JsonOp::ArrowText)
                    .key("owner")
                    .key("name")
                    .as_("name"),
                eb.ref_json("doc", JsonOp::ArrowText)
                    .key("owner")
                    .key("wands")
                    .at(1)
                    .as_("wand"),
                eb.ref_json("doc", JsonOp::ArrowText)
                    .key("owner")
                    .key("wands")
                    .at(-1)
                    .as_("last_wand"),
                eb.ref_json("doc", JsonOp::ArrowText)
                    .key("owner")
                    .key("it's")
                    .as_("quote"),
                eb.ref_json("doc", JsonOp::Arrow).key("owner").key("wands").as_("wands"),
            ]
        })
        .and_where_expr(|eb| eb.cmp(eb.ref_json("doc", JsonOp::ArrowText).key("owner").key("name"), "=", "Harry"))
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<String>("name").unwrap(), "Harry");
    assert_eq!(row.get::<String>("wand").unwrap(), "elder");
    assert_eq!(row.get::<String>("last_wand").unwrap(), "elder");
    assert_eq!(row.get::<String>("quote").unwrap(), "a \\ quote\"");
    assert_eq!(
        row.get::<serde_json::Value>("wands").unwrap(),
        serde_json::json!(["holly", "elder"])
    );

    let error = db
        .select_from("artifact")
        .select_expr(|eb| [eb.ref_json("doc", JsonOp::ArrowTextPath).key("owner").as_("owner")])
        .execute()
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::UnsupportedClause {
                dialect: "Postgres",
                ..
            }
        ),
        "{error:?}"
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn merge_into_updates_deletes_and_inserts_in_one_statement() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    let result = db
        .merge_into("spell")
        .using("wizard", "spell.wizard_id", "wizard.id")
        .when_matched_and("wizard.house_id", "=", 2)
        .then_delete()
        .when_matched()
        .then_update_set(|set| set.set_expr("name", |eb| eb.ref_("wizard.first_name")))
        .when_not_matched()
        .then_insert_values(|set| {
            set.set("name", "Lumos")
                .set_expr("wizard_id", |eb| eb.ref_("wizard.id"))
                .set("mana", 1)
                .set("power", 1)
        })
        .execute_result()
        .await
        .unwrap();
    // Draco's spell is deleted, Harry's and Hermione's are renamed, Luna and Cedric get one each.
    assert_eq!(result.num_changed_rows, 5);

    let names = db
        .select_from("spell")
        .select("name")
        .order_by("wizard_id")
        .execute()
        .await
        .unwrap()
        .iter()
        .map(|row| row.get::<String>("name").unwrap())
        .collect::<Vec<_>>();
    assert_eq!(names, ["Harry", "Hermione", "Lumos", "Lumos"]);
}

/// `merge_action()` and `when not matched by source` need Postgres 17; the test database runs 18.
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn merge_into_returns_the_action_of_each_row() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    let rows = db
        .merge_into("spell")
        .using_on("wizard", |on| {
            on.on_ref("spell.wizard_id", "=", "wizard.id")
                .on("wizard.house_id", "=", 1)
        })
        .when_matched()
        .then_update_set(|set| set.set("mana", 0))
        .when_not_matched_by_source()
        .then_delete()
        .returning_expr(|eb| [eb.fn_().call("merge_action", ()).as_("action")])
        .returning("spell.name")
        .execute()
        .await
        .unwrap();
    let mut actions = rows
        .iter()
        .map(|row| (row.get::<String>("action").unwrap(), row.get::<String>("name").unwrap()))
        .collect::<Vec<_>>();
    actions.sort();
    assert_eq!(
        actions,
        [
            ("DELETE".to_owned(), "Sectumsempra".to_owned()),
            ("UPDATE".to_owned(), "Expecto Patronum".to_owned()),
            ("UPDATE".to_owned(), "Wingardium Leviosa".to_owned()),
        ]
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_merge_the_database_refuses_returns_its_error() {
    let fixture = Fixture::new().await;
    // `power` has a check constraint; a merge that breaks it fails like any write.
    let result = fixture
        .db
        .merge_into("spell")
        .using("wizard", "spell.wizard_id", "wizard.id")
        .when_matched()
        .then_update_set(|set| set.set("power", -1))
        .execute_result()
        .await;
    assert!(matches!(result, Err(Error::Database(_))), "{result:?}");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_closure_transaction_reaches_the_database_with_its_isolation_level_and_access_mode() {
    use kiseri::{AccessMode, IsolationLevel};

    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let show = async |trx: &mut kiseri::Transaction| {
        let row = trx
            .select_no_from(|eb| {
                [
                    eb.fn_()
                        .call("current_setting", [eb.val("transaction_isolation")])
                        .as_("isolation"),
                    eb.fn_()
                        .call("current_setting", [eb.val("transaction_read_only")])
                        .as_("read_only"),
                ]
            })
            .execute_take_first_or_throw()
            .await?;
        Ok::<_, Error>((row.get::<String>("isolation")?, row.get::<String>("read_only")?))
    };

    for (level, shown) in [
        (IsolationLevel::ReadUncommitted, "read uncommitted"),
        (IsolationLevel::ReadCommitted, "read committed"),
        (IsolationLevel::RepeatableRead, "repeatable read"),
        (IsolationLevel::Serializable, "serializable"),
    ] {
        let (isolation, _) = db.transaction().set_isolation_level(level).execute(show).await.unwrap();
        assert_eq!(isolation, shown);
    }
    let (isolation, read_only) = db.transaction().execute(show).await.unwrap();
    assert_eq!((isolation.as_str(), read_only.as_str()), ("read committed", "off"));

    let (_, read_only) = db
        .transaction()
        .set_access_mode(AccessMode::ReadOnly)
        .execute(show)
        .await
        .unwrap();
    assert_eq!(read_only, "on");
    let (_, read_only) = db
        .transaction()
        .set_access_mode(AccessMode::ReadWrite)
        .execute(show)
        .await
        .unwrap();
    assert_eq!(read_only, "off");

    // A read-only transaction refuses a write, and Postgres has no `snapshot` level.
    let write = db
        .transaction()
        .set_access_mode(AccessMode::ReadOnly)
        .execute(async |trx| {
            trx.insert_into("house")
                .values([("id", 9.into()), ("name", "Beauxbatons".into())])
                .execute()
                .await
        })
        .await;
    assert!(matches!(write, Err(Error::Database(_))), "{write:?}");
    let snapshot = db
        .transaction()
        .set_isolation_level(IsolationLevel::Snapshot)
        .execute(show)
        .await;
    assert!(matches!(snapshot, Err(Error::Database(_))), "{snapshot:?}");
    assert_eq!(db.select_from("house").select("id").execute().await.unwrap().len(), 4);
}
