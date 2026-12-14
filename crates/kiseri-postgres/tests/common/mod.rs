//! Shared setup: a schema made for one test, a pool whose connections use it, and a `Kiseri` over
//! that pool. The pool itself is private to the driver, so a test that needs to know how many
//! connections it holds asks the server (`Fixture::backend_states`).

#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};
use tokio_postgres::NoTls;
use tokio_postgres::config::Host;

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

pub(crate) fn database_url() -> String {
    std::env::var("DATABASE_URL").expect("DATABASE_URL must point at the test database (see .env.example)")
}

/// A plain `tokio-postgres` client for `url`, outside the driver, whose connection runs on the
/// current tokio runtime.
pub(crate) async fn raw_client(url: &str) -> tokio_postgres::Client {
    let config: tokio_postgres::Config = url.parse().unwrap();
    let Some(Host::Tcp(host)) = config.get_hosts().first() else {
        panic!("DATABASE_URL must name a TCP host");
    };
    let port = config.get_ports().first().copied().unwrap_or(5432);
    let stream = tokio::net::TcpStream::connect((host.as_str(), port)).await.unwrap();
    let (client, connection) = config.connect_raw(stream, NoTls).await.unwrap();
    tokio::spawn(connection);
    client
}

/// A schema made for one test, a pool whose connections use it, and a `Kiseri` over that pool.
pub(crate) struct Fixture {
    pub(crate) schema: String,
    pub(crate) db: Kiseri,
    pub(crate) driver: PostgresDriver,
}

impl Fixture {
    pub(crate) async fn new() -> Self {
        Self::with_pool_size(8).await
    }

    pub(crate) async fn with_pool_size(max_size: usize) -> Self {
        Self::with_pool(max_size, Duration::from_millis(300)).await
    }

    /// A pool of `max_size` connections whose callers wait at most `wait` for a free one.
    pub(crate) async fn with_pool(max_size: usize, wait: Duration) -> Self {
        Self::with_seed(max_size, wait, &[SCHEMA_SQL]).await
    }

    /// Like `with_pool`, with the statements of `seed` run in the new schema instead of the default tables.
    pub(crate) async fn with_seed(max_size: usize, wait: Duration, seed: &[&str]) -> Self {
        let url = database_url();
        let schema = format!("kiseri_pg_{}_{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst));
        let client = raw_client(&url).await;
        client
            .batch_execute(&format!(r#"create schema "{schema}"; set search_path to "{schema}""#))
            .await
            .unwrap();
        for statement in seed {
            client.batch_execute(statement).await.unwrap();
        }

        // The schema names the pool's connections to the server, so `backend_states` finds them.
        let url = format!(
            "{url}{}options=-c%20search_path%3D{schema}&application_name={schema}",
            if url.contains('?') { '&' } else { '?' }
        );
        let driver = PostgresDriver::builder(&url)
            .runtime(TokioRuntime::new())
            .max_size(max_size)
            .wait_timeout(wait)
            .build()
            .unwrap();
        let db = Kiseri::new(PostgresDialect::new(driver.clone()));
        Self { schema, db, driver }
    }

    /// The state (`idle`, `active`, `idle in transaction`, ...) of each connection the driver of
    /// this fixture holds open, as `pg_stat_activity` shows them.
    pub(crate) async fn backend_states(&self) -> Vec<String> {
        raw_client(&database_url())
            .await
            .query(
                "select state from pg_stat_activity where application_name = $1",
                &[&self.schema],
            )
            .await
            .unwrap()
            .iter()
            .map(|row| row.get::<_, Option<String>>(0).unwrap_or_default())
            .collect()
    }

    /// A client outside the driver whose statements run in this test's schema.
    pub(crate) async fn client(&self) -> tokio_postgres::Client {
        let client = raw_client(&database_url()).await;
        client
            .batch_execute(&format!(r#"set search_path to "{}""#, self.schema))
            .await
            .unwrap();
        client
    }

    /// Runs setup SQL in this test's schema.
    pub(crate) async fn batch(&self, sql: &str) {
        let client = raw_client(&database_url()).await;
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
                let client = raw_client(&database_url()).await;
                client
                    .batch_execute(&format!(
                        r#"drop schema if exists "{schema}" cascade; drop schema if exists "{schema}_decoy" cascade"#
                    ))
                    .await
                    .unwrap();
            });
        })
        .join();
    }
}
