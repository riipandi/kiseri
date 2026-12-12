//! The driver against a real Postgres (`DATABASE_URL`, see `.env.example`). Each test builds its
//! own schema, points the pool at it with `search_path`, and drops only that schema.
//!
//! Ignored by default; `just test-pg` runs them with `--include-ignored`. The feature variants
//! (`json`, `uuid`, `jiff`) run when those features are on (`--all-features`).

use std::future::poll_fn;
use std::pin::Pin;
use std::sync::atomic::{AtomicU32, Ordering};

use deadpool_postgres::tokio_postgres::{self, NoTls};
use deadpool_postgres::{Manager, Pool, Runtime};
use futures_core::Stream;
use kiseri::dialect::postgres::PostgresDialect;
use kiseri::driver::{Driver, QueryResult};
use kiseri::{DatabaseErrorKind, Error, FromRow, Kiseri, Value};
use kiseri_postgres::{PostgresDriver, PostgresError};

const SCHEMA_SQL: &str = r#"
    create table house (
        id int4 primary key,
        name text not null unique
    );
    create table wizard (
        id int4 generated always as identity primary key,
        first_name text not null,
        last_name varchar(40),
        house_id int4 references house (id),
        age int2
    );
    create table spell (
        id int8 generated always as identity primary key,
        name text not null,
        wizard_id int4 references wizard (id),
        mana numeric(10, 2),
        power float4 check (power >= 0)
    );
    insert into house (id, name) values (1, 'Gryffindor'), (2, 'Slytherin'), (3, 'Hufflepuff'), (4, 'Ravenclaw');
    insert into wizard (first_name, last_name, house_id, age) values
        ('Harry', 'Potter', 1, 17), ('Hermione', 'Granger', 1, 18), ('Draco', 'Malfoy', 2, 17),
        ('Luna', 'Lovegood', 4, 16), ('Cedric', 'Diggory', 3, 18);
    insert into spell (name, wizard_id, mana, power) values
        ('Expecto Patronum', 1, 12.50, 9.5), ('Wingardium Leviosa', 2, 1.25, 1), ('Sectumsempra', 3, 30, 7.5);
"#;

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn database_url() -> String {
    std::env::var("DATABASE_URL").expect("DATABASE_URL must point at the test database (see .env.example)")
}

/// A schema made for one test, a pool whose connections use it, and a `Kiseri` over that pool.
struct Fixture {
    schema: String,
    db: Kiseri,
    driver: PostgresDriver,
}

impl Fixture {
    async fn new() -> Self {
        Self::with_pool_size(8).await
    }

    async fn with_pool_size(max_size: usize) -> Self {
        let url = database_url();
        let schema = format!("kiseri_pg_{}_{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst));
        let (client, connection) = tokio_postgres::connect(&url, NoTls).await.unwrap();
        tokio::spawn(connection);
        client
            .batch_execute(&format!(
                r#"create schema "{schema}"; set search_path to "{schema}"; {SCHEMA_SQL}"#
            ))
            .await
            .unwrap();

        let mut config: tokio_postgres::Config = url.parse().unwrap();
        config.options(format!("-c search_path={schema}"));
        let pool = Pool::builder(Manager::new(config, NoTls))
            .max_size(max_size)
            .runtime(Runtime::Tokio1)
            .wait_timeout(Some(std::time::Duration::from_millis(300)))
            .build()
            .unwrap();
        let driver = PostgresDriver::from_pool(pool);
        let db = Kiseri::new(PostgresDialect::new(driver.clone()));
        Self { schema, db, driver }
    }

    /// Runs setup SQL in this test's schema.
    async fn batch(&self, sql: &str) {
        let (client, connection) = tokio_postgres::connect(&database_url(), NoTls).await.unwrap();
        tokio::spawn(connection);
        client
            .batch_execute(&format!(r#"set search_path to "{}"; {sql}"#, self.schema))
            .await
            .unwrap();
    }
}

impl Drop for Fixture {
    /// Drops this test's schema, also when the test panicked, from a thread of its own because the
    /// test's runtime may be shutting down.
    fn drop(&mut self) {
        let schema = self.schema.clone();
        let _ = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let (client, connection) = tokio_postgres::connect(&database_url(), NoTls).await.unwrap();
                tokio::spawn(connection);
                client
                    .batch_execute(&format!(r#"drop schema if exists "{schema}" cascade"#))
                    .await
                    .unwrap();
            });
        })
        .join();
    }
}

fn kind_of(error: &Error) -> Option<DatabaseErrorKind> {
    match error {
        Error::Database(database) => Some(database.kind()),
        _ => None,
    }
}

#[derive(Debug, PartialEq, FromRow)]
struct Wizard {
    id: i32,
    first_name: String,
    last_name: Option<String>,
    house_id: Option<i32>,
    age: Option<i16>,
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn connect_runs_a_query_through_the_default_pool() {
    let driver = PostgresDriver::connect(&database_url()).unwrap();
    let db = Kiseri::new(PostgresDialect::new(driver));
    let rows = db
        .select_from("pg_catalog.pg_namespace")
        .select("nspname")
        .where_("nspname", "=", "pg_catalog")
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
async fn select_with_where_join_order_limit_and_offset() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    let rows = db
        .select_from("wizard")
        .select_all()
        .where_("house_id", "=", 1)
        .order_by(("first_name", "desc"))
        .execute()
        .await
        .unwrap();
    let names: Vec<String> = rows.iter().map(|row| row.get("first_name").unwrap()).collect();
    assert_eq!(names, ["Hermione", "Harry"]);

    let joined = db
        .select_from("wizard")
        .select(["wizard.first_name", "house.name as house_name"])
        .inner_join("house", "house.id", "wizard.house_id")
        .where_("house.name", "in", ["Gryffindor", "Ravenclaw"])
        .order_by("wizard.id")
        .limit(2)
        .offset(1)
        .execute()
        .await
        .unwrap();
    assert_eq!(joined.len(), 2);
    assert_eq!(joined[0].get::<String>("first_name").unwrap(), "Hermione");
    assert_eq!(joined[1].get::<String>("house_name").unwrap(), "Ravenclaw");

    let grouped = db
        .select_from("wizard")
        .select("house_id")
        .group_by("house_id")
        .having("house_id", ">", 1)
        .order_by("house_id")
        .execute()
        .await
        .unwrap();
    assert_eq!(grouped.len(), 3);

    let none = db
        .select_from("wizard")
        .select_all()
        .where_("first_name", "=", "Voldemort")
        .execute_take_first()
        .await
        .unwrap();
    assert!(none.is_none());
    let missing = db
        .select_from("wizard")
        .select_all()
        .where_("first_name", "=", "Voldemort")
        .execute_take_first_or_throw()
        .await;
    assert!(matches!(missing, Err(Error::NoResult)));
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
        .where_("age", "=", 16)
        .execute()
        .await
        .unwrap();
    assert_eq!(by_age.len(), 1);
    let by_id = db
        .select_from("wizard")
        .select("id")
        .where_("id", "=", 2)
        .execute()
        .await
        .unwrap();
    assert_eq!(by_id[0].get::<i64>("id").unwrap(), 2);
    let spell = db
        .select_from("spell")
        .select("name")
        .where_("id", "=", 3_i64)
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(spell.get::<String>("name").unwrap(), "Sectumsempra");
    let big = db
        .select_from("spell")
        .select("id")
        .where_("id", "<", i64::MAX)
        .execute()
        .await
        .unwrap();
    assert_eq!(big.len(), 3);

    // A value too large for the column's type is refused before it reaches the server.
    let too_big = db
        .select_from("wizard")
        .select("id")
        .where_("age", "=", 40_000)
        .execute()
        .await;
    assert!(matches!(too_big, Err(Error::Driver(_))));
    let too_big = db
        .select_from("wizard")
        .select("id")
        .where_("id", "=", 3_000_000_000_i64)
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
        .where_("mana", "<", 2)
        .execute()
        .await
        .unwrap();
    assert_eq!(cheap.len(), 1);
    let weak = db
        .select_from("spell")
        .select("name")
        .where_("power", "<", 2.0)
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
async fn insert_update_and_delete_report_what_they_changed() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    let rows = db
        .insert_into("wizard")
        .values([("first_name", Value::from("Neville")), ("house_id", Value::from(1))])
        .returning(["id", "first_name"])
        .execute()
        .await
        .unwrap();
    assert_eq!(rows[0].get::<String>("first_name").unwrap(), "Neville");
    let id = rows[0].get::<i32>("id").unwrap();

    let inserted = db
        .insert_into("wizard")
        .values(vec![
            vec![("first_name", Value::from("Ron")), ("age", Value::from(17))],
            vec![("first_name", Value::from("Ginny"))],
        ])
        .execute_result()
        .await
        .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(2));
    assert_eq!(inserted.insert_id, None);

    let updated = db
        .update_table("wizard")
        .set("age", 17)
        .where_("house_id", "=", 1)
        .execute_result()
        .await
        .unwrap();
    assert_eq!(updated.num_updated_rows, 3);
    let changed = db
        .update_table("wizard")
        .set("last_name", "Longbottom")
        .where_("id", "=", id)
        .returning("last_name")
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(changed.get::<String>("last_name").unwrap(), "Longbottom");

    let deleted = db
        .delete_from("wizard")
        .where_("first_name", "in", ["Ron", "Ginny"])
        .execute_result()
        .await
        .unwrap();
    assert_eq!(deleted.num_deleted_rows, 2);
    let gone = db
        .delete_from("wizard")
        .where_("id", "=", id)
        .returning("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(gone.len(), 1);
    let none = db
        .delete_from("wizard")
        .where_("id", "=", id)
        .execute_result()
        .await
        .unwrap();
    assert_eq!(none.num_deleted_rows, 0);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn execute_as_decodes_rows_into_a_derived_struct() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    let wizards: Vec<Wizard> = db
        .select_from("wizard")
        .select_all()
        .where_("house_id", "=", 4)
        .execute_as()
        .await
        .unwrap();
    assert_eq!(
        wizards,
        [Wizard {
            id: 4,
            first_name: "Luna".into(),
            last_name: Some("Lovegood".into()),
            house_id: Some(4),
            age: Some(16),
        }]
    );
    let first: Wizard = db
        .select_from("wizard")
        .select_all()
        .order_by("id")
        .execute_take_first_or_throw_as()
        .await
        .unwrap();
    assert_eq!(first.first_name, "Harry");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn constraint_violations_map_to_database_error_kinds() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;

    let unique = db
        .insert_into("house")
        .values([("id", Value::from(9)), ("name", Value::from("Gryffindor"))])
        .execute()
        .await
        .unwrap_err();
    assert_eq!(kind_of(&unique), Some(DatabaseErrorKind::UniqueViolation));
    let Error::Database(database) = &unique else {
        unreachable!()
    };
    assert_eq!(database.code(), Some("23505"));
    assert_eq!(database.constraint(), Some("house_name_key"));
    assert_eq!(database.table(), Some("house"));
    let postgres = database.as_any().downcast_ref::<PostgresError>().unwrap();
    assert_eq!(postgres.db_error().schema(), Some(fixture.schema.as_str()));

    let foreign_key = db
        .insert_into("wizard")
        .values([("first_name", Value::from("Tom")), ("house_id", Value::from(99))])
        .execute()
        .await
        .unwrap_err();
    assert_eq!(kind_of(&foreign_key), Some(DatabaseErrorKind::ForeignKeyViolation));
    let Error::Database(database) = &foreign_key else {
        unreachable!()
    };
    assert_eq!(database.code(), Some("23503"));
    assert_eq!(database.constraint(), Some("wizard_house_id_fkey"));
    assert_eq!(database.table(), Some("wizard"));

    let not_null = db
        .insert_into("wizard")
        .values([("last_name", Value::from("Riddle"))])
        .execute()
        .await
        .unwrap_err();
    assert_eq!(kind_of(&not_null), Some(DatabaseErrorKind::NotNullViolation));

    let check = db
        .insert_into("spell")
        .values([("name", Value::from("Obliviate")), ("power", Value::from(-1.0))])
        .execute()
        .await
        .unwrap_err();
    assert_eq!(kind_of(&check), Some(DatabaseErrorKind::CheckViolation));

    let missing = db
        .select_from("no_such_table")
        .select_all()
        .execute()
        .await
        .unwrap_err();
    assert_eq!(kind_of(&missing), Some(DatabaseErrorKind::Other));
    assert!(matches!(&missing, Error::Database(database) if database.code() == Some("42P01")));

    // The connection that saw an error still works.
    assert_eq!(db.select_from("house").select_all().execute().await.unwrap().len(), 4);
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

async fn next_chunk(
    stream: &mut Pin<Box<dyn Stream<Item = kiseri::Result<QueryResult>> + Send + '_>>,
) -> Option<kiseri::Result<QueryResult>> {
    poll_fn(|cx| stream.as_mut().poll_next(cx)).await
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_stream_reads_ten_thousand_rows_in_bounded_chunks() {
    let fixture = Fixture::new().await;
    fixture
        .batch("create table scroll (id int4 primary key, title text); insert into scroll select g, 'Page ' || g from generate_series(1, 10000) g")
        .await;
    let query = fixture
        .db
        .select_from("scroll")
        .select_all()
        .where_("id", ">", 0)
        .order_by("id")
        .compile()
        .unwrap();

    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    {
        let mut stream = connection.stream_query(&query, 100);
        let (mut chunks, mut total, mut expected) = (0, 0, 1_i64);
        while let Some(chunk) = next_chunk(&mut stream).await {
            let chunk = chunk.unwrap();
            assert!(chunk.rows.len() <= 100, "a chunk holds at most chunk_size rows");
            for row in &chunk.rows {
                assert_eq!(row.get::<i64>("id").unwrap(), expected);
                expected += 1;
            }
            chunks += 1;
            total += chunk.rows.len();
        }
        assert_eq!((chunks, total), (100, 10_000));
    }

    // A chunk size that does not divide the rows ends with a short chunk.
    let sizes = {
        let mut stream = connection.stream_query(&query, 3_000);
        let mut sizes = Vec::new();
        while let Some(chunk) = next_chunk(&mut stream).await {
            sizes.push(chunk.unwrap().rows.len());
        }
        sizes
    };
    assert_eq!(sizes, [3_000, 3_000, 3_000, 1_000]);

    // Dropping a stream early rolls back its transaction and leaves the connection usable.
    {
        let mut stream = connection.stream_query(&query, 10);
        let first = next_chunk(&mut stream).await.unwrap().unwrap();
        assert_eq!(first.rows.len(), 10);
    }
    let count = connection.execute_query(&query).await.unwrap();
    assert_eq!(count.rows.len(), 10_000);

    // A query that returns nothing ends the stream without a chunk; an error is the last item.
    let empty = fixture
        .db
        .select_from("scroll")
        .select_all()
        .where_("id", "<", 0)
        .compile()
        .unwrap();
    assert!(next_chunk(&mut connection.stream_query(&empty, 10)).await.is_none());
    let bad = fixture.db.select_from("no_such_table").select_all().compile().unwrap();
    let mut stream = connection.stream_query(&bad, 10);
    assert!(matches!(next_chunk(&mut stream).await, Some(Err(Error::Database(_)))));
    assert!(next_chunk(&mut stream).await.is_none());
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_write_with_returning_keeps_its_changes_when_streamed() {
    let fixture = Fixture::new().await;
    let query = fixture
        .db
        .insert_into("house")
        .values([("id", Value::from(5)), ("name", Value::from("Durmstrang"))])
        .returning("id")
        .compile()
        .unwrap();
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    let mut stream = connection.stream_query(&query, 10);
    assert_eq!(next_chunk(&mut stream).await.unwrap().unwrap().rows.len(), 1);
    assert!(next_chunk(&mut stream).await.is_none());
    drop(stream);
    drop(connection);
    assert_eq!(
        fixture
            .db
            .select_from("house")
            .select_all()
            .execute()
            .await
            .unwrap()
            .len(),
        5
    );
}

#[cfg(feature = "json")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn json_binds_to_json_and_jsonb() {
    let fixture = Fixture::new().await;
    fixture
        .batch("create table potion (id int4 primary key, a json, b jsonb)")
        .await;
    let document = serde_json::json!({"name": "Polyjuice", "steps": [1, 2, 3], "brewed": null});
    fixture
        .db
        .insert_into("potion")
        .values([
            ("id", Value::from(1)),
            ("a", Value::Json(document.clone())),
            ("b", Value::Json(document.clone())),
        ])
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
    assert_eq!(row.get::<serde_json::Value>("b").unwrap(), document);
}

#[cfg(feature = "uuid")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn uuid_binds_to_uuid() {
    let fixture = Fixture::new().await;
    fixture.batch("create table owl (id uuid primary key, name text)").await;
    let id = uuid::Uuid::parse_str("67e55044-10b1-426f-9247-bb680e5fe0c8").unwrap();
    fixture
        .db
        .insert_into("owl")
        .values([("id", Value::Uuid(id)), ("name", Value::from("Hedwig"))])
        .execute()
        .await
        .unwrap();
    let row = fixture
        .db
        .select_from("owl")
        .select_all()
        .where_("id", "=", Value::Uuid(id))
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<uuid::Uuid>("id").unwrap(), id);
}

#[cfg(feature = "jiff")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn dates_and_times_bind_to_their_native_types() {
    let fixture = Fixture::new().await;
    fixture
        .batch("create table lesson (d date, t time, dt timestamp, ts timestamptz)")
        .await;
    let date = jiff::civil::date(1991, 7, 31);
    let time = jiff::civil::time(11, 0, 30, 0);
    let datetime = jiff::civil::datetime(1991, 9, 1, 11, 0, 0, 0);
    let timestamp: jiff::Timestamp = "1992-06-24T12:30:00Z".parse().unwrap();
    fixture
        .db
        .insert_into("lesson")
        .values([
            ("d", Value::Date(date)),
            ("t", Value::Time(time)),
            ("dt", Value::DateTime(datetime)),
            ("ts", Value::Timestamp(timestamp)),
        ])
        .execute()
        .await
        .unwrap();
    let row = fixture
        .db
        .select_from("lesson")
        .select_all()
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<jiff::civil::Date>("d").unwrap(), date);
    assert_eq!(row.get::<jiff::civil::Time>("t").unwrap(), time);
    assert_eq!(row.get::<jiff::civil::DateTime>("dt").unwrap(), datetime);
    assert_eq!(row.get::<jiff::Timestamp>("ts").unwrap(), timestamp);
    // A UTC instant does not bind to a zone-less column, nor the reverse.
    let wrong = fixture
        .db
        .select_from("lesson")
        .select_all()
        .where_("dt", "=", Value::Timestamp(timestamp))
        .execute()
        .await;
    assert!(matches!(wrong, Err(Error::Driver(_))));
}
