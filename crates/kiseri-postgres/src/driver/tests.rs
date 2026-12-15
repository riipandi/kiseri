//! A cleanup task on a stalled connection ends at its deadline and closes the connection. Needs
//! `DATABASE_URL`; run by `just test-pg`.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kiseri::driver::{Driver, TransactionSettings};
use tokio_postgres::config::Host;

use super::{CLEANUP_DEADLINE, Manager, Pool};
use crate::pool::with_timeout;
use crate::runtime::Runtime;

/// A TCP proxy to the real server that can go silent: after `stall`, the connections open at that
/// moment swallow what the client sends and send nothing back, and neither side sees a reset.
struct Proxy {
    port: u16,
    open: Arc<Mutex<Vec<Arc<AtomicBool>>>>,
}

impl Proxy {
    fn start(upstream: (String, u16)) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let open: Arc<Mutex<Vec<Arc<AtomicBool>>>> = Arc::default();
        let registry = Arc::clone(&open);
        std::thread::spawn(move || {
            for client in listener.incoming().flatten() {
                let Ok(server) = TcpStream::connect((upstream.0.as_str(), upstream.1)) else {
                    continue;
                };
                let stalled = Arc::new(AtomicBool::new(false));
                registry.lock().unwrap().push(Arc::clone(&stalled));
                forward(&client, &server, Arc::clone(&stalled));
                forward(&server, &client, stalled);
            }
        });
        Self { port, open }
    }

    fn stall(&self) {
        for stalled in self.open.lock().unwrap().iter() {
            stalled.store(true, Ordering::SeqCst);
        }
    }
}

/// Copies `from` to `to` on a thread until either side closes. A stalled connection reads and
/// drops the client's bytes (so the client's writes still succeed) and the server's reply never
/// arrives.
fn forward(from: &TcpStream, to: &TcpStream, stalled: Arc<AtomicBool>) {
    let (mut from, mut to) = (from.try_clone().unwrap(), to.try_clone().unwrap());
    std::thread::spawn(move || {
        let mut buffer = [0; 8192];
        while let Ok(read) = from.read(&mut buffer) {
            if read == 0 {
                break;
            }
            if stalled.load(Ordering::SeqCst) {
                continue;
            }
            if to.write_all(&buffer[..read]).is_err() {
                break;
            }
        }
        let _ = to.shutdown(Shutdown::Both);
        let _ = from.shutdown(Shutdown::Both);
    });
}

async fn wait_until(runtime: &dyn Runtime, what: &str, mut done: impl FnMut() -> bool) -> Duration {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < CLEANUP_DEADLINE * 10, "{what}");
        runtime.sleep(Duration::from_millis(20)).await;
    }
    started.elapsed()
}

async fn stalled_cleanup_discards_the_client(runtime: Arc<dyn Runtime>) {
    let real: tokio_postgres::Config = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must point at the test database (see .env.example)")
        .parse()
        .unwrap();
    let Some(Host::Tcp(host)) = real.get_hosts().first() else {
        panic!("DATABASE_URL must name a TCP host");
    };
    let proxy = Proxy::start((host.clone(), real.get_ports().first().copied().unwrap_or(5432)));
    let mut config = tokio_postgres::Config::new();
    config.host("127.0.0.1").port(proxy.port);
    config.user(real.get_user().unwrap());
    if let Some(password) = real.get_password() {
        config.password(password);
    }
    if let Some(database) = real.get_dbname() {
        config.dbname(database);
    }
    let manager = Manager::new(config, Arc::clone(&runtime))
        .connect_timeout(Some(Duration::from_secs(5)))
        .wait_timeout(Some(Duration::from_secs(5)));
    let pool = Pool::builder(manager).max_size(1).build().unwrap();
    let driver = super::PostgresDriver::with_pool(pool.clone());

    // A transaction left open: dropping the connection hands it to a rollback task.
    let mut connection = driver.acquire_connection().await.unwrap();
    connection
        .begin_transaction(TransactionSettings::default())
        .await
        .unwrap();
    proxy.stall();
    drop(connection);

    // The rollback goes into the silence, so the task keeps the client until the deadline.
    assert_eq!(pool.status().size, 1, "the stalled client must not go back before the deadline");
    let waited = wait_until(&*runtime, "the stalled client was never discarded", || pool.status().size == 0).await;
    assert!(
        waited >= CLEANUP_DEADLINE - Duration::from_millis(100),
        "discarded early: {waited:?}"
    );
    assert!(waited < CLEANUP_DEADLINE + Duration::from_secs(2), "discarded late: {waited:?}");

    // The pool of one opens a fresh connection that answers; the stalled one would hang here.
    let fresh = Manager::checkout(&pool).await.unwrap();
    let row = fresh.query_one("select 'Hogwarts'", &[]).await.unwrap();
    assert_eq!(row.get::<_, &str>(0), "Hogwarts");
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_stalled_cleanup_is_discarded_on_tokio() {
    stalled_cleanup_discards_the_client(Arc::new(crate::TokioRuntime::new())).await;
}

#[cfg(feature = "runtime-smol")]
#[test]
#[ignore = "needs DATABASE_URL"]
fn a_stalled_cleanup_is_discarded_on_smol() {
    async_io::block_on(stalled_cleanup_discards_the_client(Arc::new(crate::SmolRuntime::new())));
}

/// A pool of one behind a stalling proxy, whose manager checks a connection idle for 100 ms and
/// gives a check one second.
struct Checked {
    proxy: Proxy,
    pool: Pool,
}

fn checked_pool(runtime: &Arc<dyn Runtime>, health_check_after: Option<Duration>) -> Checked {
    let real: tokio_postgres::Config = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must point at the test database (see .env.example)")
        .parse()
        .unwrap();
    let Some(Host::Tcp(host)) = real.get_hosts().first() else {
        panic!("DATABASE_URL must name a TCP host");
    };
    let proxy = Proxy::start((host.clone(), real.get_ports().first().copied().unwrap_or(5432)));
    let mut config = tokio_postgres::Config::new();
    config.host("127.0.0.1").port(proxy.port);
    config.user(real.get_user().unwrap());
    if let Some(password) = real.get_password() {
        config.password(password);
    }
    if let Some(database) = real.get_dbname() {
        config.dbname(database);
    }
    let manager = Manager::new(config, Arc::clone(runtime))
        .connect_timeout(Some(Duration::from_secs(1)))
        .wait_timeout(Some(Duration::from_secs(5)))
        .health_check_after(health_check_after);
    Checked {
        proxy,
        pool: Pool::builder(manager).max_size(1).build().unwrap(),
    }
}

async fn ask(client: &super::Client) -> String {
    client
        .query_one("select 'Hogwarts'", &[])
        .await
        .unwrap()
        .get::<_, String>(0)
}

async fn an_idle_dead_link_is_replaced_before_it_is_handed_out(runtime: Arc<dyn Runtime>) {
    let Checked { proxy, pool } = checked_pool(&runtime, Some(Duration::from_millis(100)));
    assert_eq!(ask(&Manager::checkout(&pool).await.unwrap()).await, "Hogwarts");

    // The link goes silent with no reset while the connection sits idle in the pool.
    proxy.stall();
    runtime.sleep(Duration::from_millis(250)).await;

    let started = Instant::now();
    let fresh = Manager::checkout(&pool).await.unwrap();
    assert_eq!(ask(&fresh).await, "Hogwarts");
    let took = started.elapsed();
    assert!(
        took >= Duration::from_millis(900),
        "the check ran out of time too early: {took:?}"
    );
    assert!(took < Duration::from_secs(4), "a fresh connection took {took:?}");
}

async fn without_a_health_check_a_dead_link_is_handed_out(runtime: Arc<dyn Runtime>) {
    let Checked { proxy, pool } = checked_pool(&runtime, None);
    assert_eq!(ask(&Manager::checkout(&pool).await.unwrap()).await, "Hogwarts");

    proxy.stall();
    runtime.sleep(Duration::from_millis(250)).await;

    // The stalled connection is handed out at once, and its first query waits for ever.
    let started = Instant::now();
    let stale = Manager::checkout(&pool).await.unwrap();
    assert!(started.elapsed() < Duration::from_millis(500));
    let answer = with_timeout(&*runtime, Some(Duration::from_secs(1)), ask(&stale)).await;
    assert!(answer.is_none(), "a stalled connection answered");
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn an_idle_dead_link_is_replaced_on_tokio() {
    an_idle_dead_link_is_replaced_before_it_is_handed_out(Arc::new(crate::TokioRuntime::new())).await;
}

#[cfg(feature = "runtime-smol")]
#[test]
#[ignore = "needs DATABASE_URL"]
fn an_idle_dead_link_is_replaced_on_smol() {
    async_io::block_on(an_idle_dead_link_is_replaced_before_it_is_handed_out(Arc::new(
        crate::SmolRuntime::new(),
    )));
}

#[cfg(feature = "runtime-tokio")]
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn no_health_check_hands_out_a_dead_link_on_tokio() {
    without_a_health_check_a_dead_link_is_handed_out(Arc::new(crate::TokioRuntime::new())).await;
}

#[cfg(feature = "runtime-smol")]
#[test]
#[ignore = "needs DATABASE_URL"]
fn no_health_check_hands_out_a_dead_link_on_smol() {
    async_io::block_on(without_a_health_check_a_dead_link_is_handed_out(Arc::new(
        crate::SmolRuntime::new(),
    )));
}
