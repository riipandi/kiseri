//! Runs compiled queries on a connection: leasing one for a query, pinning one for a transaction
//! or a `connection` block, and streaming chunks.
//!
//! The rule for everything here: a future or stream that is dropped mid-query hands its connection
//! to `DatabaseConnection::abort_query`, and a connection that is dropped otherwise frees itself,
//! because `Drop` cannot await.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use futures_core::Stream;

use crate::driver::{BoxFuture, CancelStrategy, DatabaseConnection, Driver, QueryResult, TransactionSettings};
use crate::query_builder::QueryContext;
use crate::{CompiledQuery, Error, Result, Row};

/// Locks `mutex`, ignoring poison: no critical section here leaves its state half changed, and a
/// panic elsewhere must not turn into a second panic in a destructor.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a pinned connection is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Active,
    Committed,
    /// Rolled back on request, or abandoned.
    RolledBack,
    /// The database ended it, or a query was dropped mid-flight and took the connection.
    Aborted,
    /// A `connection` block ended.
    Released,
}

impl Status {
    fn error(self) -> Option<Error> {
        match self {
            Self::Active => None,
            Self::Committed => Some(Error::TransactionCommitted),
            Self::RolledBack | Self::Aborted => Some(Error::TransactionAborted),
            Self::Released => Some(Error::Driver(Arc::new(std::io::Error::other("the connection block has ended")))),
        }
    }
}

fn gone() -> Error {
    Error::Driver(Arc::new(std::io::Error::other("the connection was already given back")))
}

enum Slot {
    Free(Box<dyn DatabaseConnection>),
    Taken,
    Gone,
}

struct PinnedState {
    slot: Slot,
    status: Status,
    waiters: Vec<Waker>,
}

/// One connection held for several queries: a transaction or a `connection` block. Queries on it
/// run one at a time, in the order they ask, as Kysely's `SingleConnectionProvider` runs them.
pub(crate) struct Pinned {
    driver: Arc<dyn Driver>,
    state: Mutex<PinnedState>,
}

impl Pinned {
    /// Takes a connection from the driver and, with `transaction` settings, begins a transaction on
    /// it.
    pub(crate) async fn open(driver: &Arc<dyn Driver>, transaction: Option<TransactionSettings>) -> Result<Arc<Self>> {
        let mut connection = driver.acquire_connection().await?;
        if let Some(settings) = transaction
            && let Err(error) = connection.begin_transaction(settings).await
        {
            let _ = driver.release_connection(connection).await;
            return Err(error);
        }
        Ok(Arc::new(Self {
            driver: Arc::clone(driver),
            state: Mutex::new(PinnedState {
                slot: Slot::Free(connection),
                status: Status::Active,
                waiters: Vec::new(),
            }),
        }))
    }

    pub(crate) fn status(&self) -> Status {
        lock(&self.state).status
    }

    /// Waits for the connection to be free and takes it; fails once the transaction has ended.
    async fn take(&self) -> Result<Box<dyn DatabaseConnection>> {
        poll_fn(|cx| {
            let mut state = lock(&self.state);
            if let Some(error) = state.status.error() {
                return Poll::Ready(Err(error));
            }
            match std::mem::replace(&mut state.slot, Slot::Taken) {
                Slot::Free(connection) => Poll::Ready(Ok(connection)),
                Slot::Taken => {
                    if !state.waiters.iter().any(|waiter| waiter.will_wake(cx.waker())) {
                        state.waiters.push(cx.waker().clone());
                    }
                    Poll::Pending
                }
                Slot::Gone => {
                    state.slot = Slot::Gone;
                    Poll::Ready(Err(Error::TransactionAborted))
                }
            }
        })
        .await
    }

    /// Hands the connection back for the next query; a connection that comes back after the
    /// transaction ended is dropped, which makes its driver roll back.
    fn put_back(&self, connection: Box<dyn DatabaseConnection>) {
        let mut state = lock(&self.state);
        if state.status != Status::Active {
            drop(state);
            return;
        }
        state.slot = Slot::Free(connection);
        let waiters = std::mem::take(&mut state.waiters);
        drop(state);
        waiters.into_iter().for_each(Waker::wake);
    }

    /// Ends the transaction with `status` (the first end wins) and drops a connection that is
    /// idle in the slot. One that a query holds is dropped when it comes back.
    pub(crate) fn end(&self, status: Status) {
        let mut state = lock(&self.state);
        if state.status == Status::Active {
            state.status = status;
        }
        let idle = std::mem::replace(&mut state.slot, Slot::Gone);
        let waiters = std::mem::take(&mut state.waiters);
        drop(state);
        drop(idle);
        waiters.into_iter().for_each(Waker::wake);
    }

    /// Commits, then gives the connection back to the driver. A database that rolled back instead
    /// ends the transaction as aborted. Any other failure leaves the transaction active, so the
    /// caller can roll it back.
    pub(crate) async fn commit(self: &Arc<Self>, strategy: CancelStrategy) -> Result<()> {
        let mut lease = Lease::pinned(self, strategy).await?;
        let result = lease.commit().await;
        match &result {
            Ok(()) => lease.end = Some(Status::Committed),
            Err(Error::TransactionAborted) => lease.end = Some(Status::Aborted),
            Err(_) => {}
        }
        let released = lease.finish().await;
        result.and(released)
    }

    /// Rolls back, then gives the connection back to the driver, even when the rollback fails.
    pub(crate) async fn rollback(self: &Arc<Self>, strategy: CancelStrategy) -> Result<()> {
        let mut lease = Lease::pinned(self, strategy).await?;
        let result = lease.rollback().await;
        lease.end = Some(Status::RolledBack);
        let released = lease.finish().await;
        result.and(released)
    }

    /// Begins a transaction on the pinned connection and keeps the connection pinned, so a later
    /// `commit_in_place` or `rollback_in_place` ends the transaction and the pin lives on.
    pub(crate) async fn begin_in_place(self: &Arc<Self>, strategy: CancelStrategy) -> Result<()> {
        let mut lease = Lease::pinned(self, strategy).await?;
        let result = lease.begin().await;
        let released = lease.finish().await;
        result.and(released)
    }

    /// Commits the transaction `begin_in_place` began. Whatever the outcome the pin lives on:
    /// after a failed commit the caller rolls back.
    pub(crate) async fn commit_in_place(self: &Arc<Self>, strategy: CancelStrategy) -> Result<()> {
        let mut lease = Lease::pinned(self, strategy).await?;
        let result = lease.commit().await;
        let released = lease.finish().await;
        result.and(released)
    }

    /// Rolls back the transaction `begin_in_place` began and keeps the pin.
    pub(crate) async fn rollback_in_place(self: &Arc<Self>, strategy: CancelStrategy) -> Result<()> {
        let mut lease = Lease::pinned(self, strategy).await?;
        let result = lease.rollback().await;
        let released = lease.finish().await;
        result.and(released)
    }

    /// Ends the pin and kills the session of an idle connection. For a holder that was dropped
    /// while it owned session state (an advisory lock) that must not return to a pool.
    pub(crate) fn kill_session(&self) {
        let idle = {
            let mut state = lock(&self.state);
            match std::mem::replace(&mut state.slot, Slot::Taken) {
                Slot::Free(connection) => Some(connection),
                other => {
                    state.slot = other;
                    None
                }
            }
        };
        self.end(Status::Aborted);
        if let Some(connection) = idle {
            connection.abort_query(CancelStrategy::KillSession);
        }
    }

    /// Ends a `connection` block: gives an idle connection back to the driver. A connection that
    /// a stream still holds is dropped when the stream is.
    pub(crate) async fn close(self: &Arc<Self>) {
        let idle = {
            let mut state = lock(&self.state);
            match std::mem::replace(&mut state.slot, Slot::Taken) {
                Slot::Free(connection) => Some(connection),
                other => {
                    state.slot = other;
                    None
                }
            }
        };
        self.end(Status::Released);
        if let Some(connection) = idle {
            let _ = self.driver.release_connection(connection).await;
        }
    }
}

/// Ends the pinned transaction when the value that owns it goes away without ending it.
pub(crate) struct PinnedGuard(pub(crate) Arc<Pinned>);

impl Drop for PinnedGuard {
    fn drop(&mut self) {
        self.0.end(Status::RolledBack);
    }
}

enum Holder {
    Driver(Arc<dyn Driver>),
    Pinned(Arc<Pinned>),
}

/// A connection on loan for one query, or one stream, or one transaction command.
pub(crate) struct Lease {
    connection: Option<Box<dyn DatabaseConnection>>,
    holder: Holder,
    strategy: CancelStrategy,
    /// A call on the connection is awaiting. A lease that is dropped in this state aborts the
    /// query.
    in_flight: bool,
    /// How the transaction ends when the lease is finished.
    end: Option<Status>,
}

impl Lease {
    /// Takes the pinned connection if the context has one, else a connection from the driver.
    pub(crate) async fn acquire(context: &QueryContext) -> Result<Self> {
        match &context.pinned {
            Some(pinned) => Self::pinned(pinned, context.cancel_strategy).await,
            None => Ok(Self {
                connection: Some(context.driver.acquire_connection().await?),
                holder: Holder::Driver(Arc::clone(&context.driver)),
                strategy: context.cancel_strategy,
                in_flight: false,
                end: None,
            }),
        }
    }

    async fn pinned(pinned: &Arc<Pinned>, strategy: CancelStrategy) -> Result<Self> {
        Ok(Self {
            connection: Some(pinned.take().await?),
            holder: Holder::Pinned(Arc::clone(pinned)),
            strategy,
            in_flight: false,
            end: None,
        })
    }

    pub(crate) async fn execute(&mut self, query: &CompiledQuery) -> Result<QueryResult> {
        let Some(connection) = self.connection.as_mut() else {
            return Err(gone());
        };
        self.in_flight = true;
        let result = match connection.before_query(self.strategy).await {
            Ok(()) => connection.execute_query(query).await,
            Err(error) => Err(error),
        };
        self.in_flight = false;
        self.note(result.is_err());
        result
    }

    async fn begin(&mut self) -> Result<()> {
        let Some(connection) = self.connection.as_mut() else {
            return Err(gone());
        };
        self.in_flight = true;
        let result = connection.begin_transaction(TransactionSettings::default()).await;
        self.in_flight = false;
        result
    }

    async fn commit(&mut self) -> Result<()> {
        let Some(connection) = self.connection.as_mut() else {
            return Err(gone());
        };
        self.in_flight = true;
        let result = connection.commit_transaction().await;
        self.in_flight = false;
        result
    }

    async fn rollback(&mut self) -> Result<()> {
        let Some(connection) = self.connection.as_mut() else {
            return Err(gone());
        };
        self.in_flight = true;
        let result = connection.rollback_transaction().await;
        self.in_flight = false;
        result
    }

    /// After a failed query on a pinned connection: if the database ended the transaction by
    /// itself, the transaction is aborted.
    fn note(&mut self, failed: bool) {
        if failed
            && matches!(self.holder, Holder::Pinned(_))
            && self
                .connection
                .as_ref()
                .is_some_and(|connection| connection.transaction_ended())
        {
            self.end = Some(Status::Aborted);
        }
    }

    /// Gives the connection back: to the driver, or to the pinned slot for the next query. A
    /// transaction that ended releases its connection to the driver.
    pub(crate) async fn finish(&mut self) -> Result<()> {
        let Some(connection) = self.connection.take() else {
            return Ok(());
        };
        match (&self.holder, self.end) {
            (Holder::Driver(driver), _) => driver.release_connection(connection).await,
            (Holder::Pinned(pinned), None) => {
                pinned.put_back(connection);
                Ok(())
            }
            (Holder::Pinned(pinned), Some(status)) => {
                pinned.end(status);
                pinned.driver.release_connection(connection).await
            }
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        if let (Holder::Pinned(pinned), Some(status)) = (&self.holder, self.end) {
            pinned.end(status);
        }
        if self.in_flight {
            // A transaction whose query was dropped cannot be trusted: the connection goes with
            // the query.
            if let Holder::Pinned(pinned) = &self.holder {
                pinned.end(Status::Aborted);
            }
            connection.abort_query(self.strategy);
        } else if let (Holder::Pinned(pinned), None) = (&self.holder, self.end) {
            pinned.put_back(connection);
        }
    }
}

impl QueryContext {
    /// Runs the query on a connection: the pinned one, or one from the driver (acquire, execute,
    /// release). The connection goes back even when the query fails; the query's error wins over a
    /// release error.
    pub(crate) async fn execute(&self, query: &CompiledQuery) -> Result<QueryResult> {
        let mut lease = Lease::acquire(self).await?;
        #[cfg(feature = "tracing")]
        let started = std::time::Instant::now();
        let result = lease.execute(query).await;
        #[cfg(feature = "tracing")]
        {
            let mut tally = crate::query_log::Tally::default();
            tally.add(&result);
            crate::query_log::emit(query, self.log_parameters, started, &tally);
        }
        let released = lease.finish().await;
        let result = result?;
        released?;
        Ok(result)
    }

    /// Runs the query as [`execute`](Self::execute) does, then lets the plugins rewrite the
    /// result. What the library runs for itself calls `execute`, which skips them.
    pub(crate) async fn run(&self, query: &CompiledQuery) -> Result<QueryResult> {
        let result = self.execute(query).await?;
        Ok(self.transform_result(query.query_id, result))
    }

    /// Streams the query's chunks. The stream holds its connection until it ends or is dropped,
    /// and a stream dropped before its end aborts the query.
    pub(crate) fn stream(&self, query: Result<CompiledQuery>, chunk_size: usize) -> Chunks {
        let slot = Arc::new(Mutex::new(None));
        let future = drive(self.clone(), query, chunk_size, Arc::clone(&slot));
        Chunks {
            future: Some(Box::pin(future)),
            slot,
        }
    }
}

type Handoff = Arc<Mutex<Option<Result<QueryResult>>>>;

/// Puts an item where the stream's `poll_next` looks, then returns control to it once.
async fn hand_over(slot: &Handoff, item: Result<QueryResult>) {
    *lock(slot) = Some(item);
    let mut yielded = false;
    poll_fn(|cx| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// The body of a stream. It owns the lease and the driver's chunk stream, which borrows the
/// lease's connection, so the two live in one future, and `Chunks` polls the future and takes the
/// items it hands over.
///
/// With `tracing` one event is emitted when the driver's stream ends or fails, or, with outcome
/// `cancelled`, when the future is dropped before that (a stream dropped before its first poll
/// leased no connection and emits none). Its duration includes the time the consumer takes
/// between chunks.
async fn drive(context: QueryContext, query: Result<CompiledQuery>, chunk_size: usize, slot: Handoff) {
    let query = match query {
        Ok(query) => query,
        Err(error) => return hand_over(&slot, Err(error)).await,
    };
    let mut lease = match Lease::acquire(&context).await {
        Ok(lease) => lease,
        Err(error) => return hand_over(&slot, Err(error)).await,
    };
    #[cfg(feature = "tracing")]
    let mut log = crate::query_log::StreamLog::new(&query, context.log_parameters);
    let failed = {
        let Some(connection) = lease.connection.as_mut() else {
            return;
        };
        lease.in_flight = true;
        if let Err(error) = connection.before_query(lease.strategy).await {
            lease.in_flight = false;
            #[cfg(feature = "tracing")]
            {
                log.fail(&error);
                log.finish();
            }
            return hand_over(&slot, Err(error)).await;
        }
        let mut stream = connection.stream_query(&query, chunk_size);
        let mut failed = false;
        while let Some(item) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            failed = item.is_err();
            #[cfg(feature = "tracing")]
            log.add(&item);
            let item = item.map(|chunk| context.transform_result(query.query_id, chunk));
            hand_over(&slot, item).await;
            if failed {
                break;
            }
        }
        failed
    };
    lease.in_flight = false;
    #[cfg(feature = "tracing")]
    log.finish();
    lease.note(failed);
    let _ = lease.finish().await;
}

/// The chunks of a streamed query, as the driver yields them.
pub(crate) struct Chunks {
    future: Option<BoxFuture<'static, ()>>,
    slot: Handoff,
}

impl Stream for Chunks {
    type Item = Result<QueryResult>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        let Some(future) = this.future.as_mut() else {
            return Poll::Ready(lock(&this.slot).take());
        };
        let finished = future.as_mut().poll(cx).is_ready();
        let item = lock(&this.slot).take();
        if finished {
            this.future = None;
        }
        match item {
            Some(item) => Poll::Ready(Some(item)),
            None if finished => Poll::Ready(None),
            None => Poll::Pending,
        }
    }
}

/// The rows of a streamed query, one at a time, converted by `convert`. An error ends the stream.
/// After a row that `convert` rejects, the next poll discards what is left of the result, so the
/// query finishes and gives its connection back before the stream yields `None`.
pub(crate) struct RowStream<T> {
    chunks: Chunks,
    buffer: VecDeque<Row>,
    convert: fn(Row) -> Result<T>,
    draining: bool,
    ended: bool,
}

impl<T> RowStream<T> {
    pub(crate) fn new(chunks: Chunks, convert: fn(Row) -> Result<T>) -> Self {
        Self {
            chunks,
            buffer: VecDeque::new(),
            convert,
            draining: false,
            ended: false,
        }
    }
}

impl<T> Stream for RowStream<T> {
    type Item = Result<T>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        loop {
            if let Some(row) = this.buffer.pop_front() {
                let item = (this.convert)(row);
                if item.is_err() {
                    this.draining = true;
                    this.buffer.clear();
                }
                return Poll::Ready(Some(item));
            }
            if this.ended {
                return Poll::Ready(None);
            }
            match Pin::new(&mut this.chunks).poll_next(cx) {
                Poll::Ready(Some(Ok(chunk))) => {
                    if !this.draining {
                        this.buffer.extend(chunk.rows);
                    }
                }
                // Not marked ended: polled again, the body finishes and releases the connection,
                // and that poll yields `None`. While draining, the consumer already has an
                // error, so this one is dropped.
                Poll::Ready(Some(Err(error))) => {
                    if !this.draining {
                        return Poll::Ready(Some(Err(error)));
                    }
                }
                Poll::Ready(None) => this.ended = true,
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}
