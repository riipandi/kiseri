//! A migrator over a dialect with no driver.

use kiseri::{Error, Kiseri, Migrator};
use kiseri_sqlite::SqliteDialect;

#[test]
fn a_migrator_and_its_operations_cross_threads() {
    fn send<T: Send>(_: &T) {}
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Migrator>();
    let migrator = Migrator::new(&Kiseri::new(SqliteDialect::compile_only()), []);
    send(&migrator.migrate_to_latest());
    send(&migrator.rollback_batch());
    send(&migrator.status());
}

#[test]
fn a_compile_only_dialect_cannot_run_migrations() {
    let migrator = Migrator::new(&Kiseri::new(SqliteDialect::compile_only()), []);
    let outcome = poll_ready(migrator.migrate_to_latest());
    assert!(matches!(outcome, Err(Error::NoDriver)));
}

/// Polls a future that never waits on anything, as the no-driver dialect's does.
fn poll_ready<T>(future: impl std::future::Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("the future waited"),
    }
}
