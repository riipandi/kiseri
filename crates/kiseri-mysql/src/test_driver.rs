//! A driver that answers from a script and records what it was asked, for the unit tests of the
//! adapter and the introspector. No server runs.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use futures_core::Stream;
use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{BoxFuture, BoxStream, DatabaseConnection, Driver, QueryResult, TransactionSettings};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;
use kiseri::{CompiledQuery, Kiseri, Result, Row, Value};

use crate::dialect::Flavor;
use crate::{MysqlAdapter, MysqlIntrospector, MysqlQueryCompiler};

/// The statements the script saw, with their parameters, and the answers it has left.
#[derive(Default)]
pub(crate) struct Script {
    replies: Mutex<VecDeque<Vec<Row>>>,
    pub(crate) executed: Mutex<Vec<(String, Vec<Value>)>>,
}

impl Script {
    /// A script that answers each statement with the next set of rows, and with none when it has
    /// run out.
    pub(crate) fn new(replies: impl IntoIterator<Item = Vec<Row>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into_iter().collect()),
            executed: Mutex::default(),
        })
    }

    pub(crate) fn statements(&self) -> Vec<String> {
        self.executed
            .lock()
            .unwrap()
            .iter()
            .map(|(sql, _)| sql.clone())
            .collect()
    }
}

/// One row of the named columns.
pub(crate) fn row(columns: &[&str], values: Vec<Value>) -> Row {
    Row::new(Arc::from(columns.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>()), values)
}

struct ScriptDriver(Arc<Script>);

struct ScriptConnection(Arc<Script>);

impl Driver for ScriptDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async { Ok(Box::new(ScriptConnection(Arc::clone(&self.0))) as Box<dyn DatabaseConnection>) })
    }

    fn release_connection(&self, _connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}

struct NoChunks;

impl Stream for NoChunks {
    type Item = Result<QueryResult>;

    fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(None)
    }
}

impl DatabaseConnection for ScriptConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            self.0
                .executed
                .lock()
                .unwrap()
                .push((query.sql.clone(), query.parameters.clone()));
            let rows = self.0.replies.lock().unwrap().pop_front().unwrap_or_default();
            Ok(QueryResult {
                rows,
                ..QueryResult::default()
            })
        })
    }

    fn stream_query<'a>(&'a mut self, _: &'a CompiledQuery, _: usize) -> BoxStream<'a, Result<QueryResult>> {
        Box::pin(NoChunks)
    }

    fn begin_transaction(&mut self, _: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}

/// MySQL's compiler, adapter, and introspector of one flavor, over a scripted driver.
struct ScriptDialect {
    flavor: Flavor,
    script: Arc<Script>,
}

impl Dialect for ScriptDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(MysqlQueryCompiler::for_flavor(self.flavor))
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(MysqlAdapter::for_flavor(self.flavor))
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(MysqlIntrospector::for_flavor(self.flavor))
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::new(ScriptDriver(Arc::clone(&self.script)))
    }
}

pub(crate) fn kiseri(flavor: Flavor, script: &Arc<Script>) -> Kiseri {
    Kiseri::new(ScriptDialect {
        flavor,
        script: Arc::clone(script),
    })
}

/// Runs a future to completion on the current thread; the script's futures never wait.
pub(crate) fn block_on<T>(future: impl Future<Output = T>) -> T {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => thread::park(),
        }
    }
}
