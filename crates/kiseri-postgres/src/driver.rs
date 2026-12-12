//! The driver, its connections, and the portal stream.

use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use deadpool_postgres::tokio_postgres::{
    CancelToken, Config, Error as PgError, NoTls, Portal, Row as PgRow, RowStream, Statement,
};
use deadpool_postgres::{Client, Manager, Pool, Runtime, Transaction};
use futures_core::Stream;
use kiseri::driver::{BoxFuture, BoxStream, DatabaseConnection, Driver, QueryResult};
use kiseri::operation_node::RootNode;
use kiseri::{CompiledQuery, Error, Result};

use crate::bind::Param;
use crate::decode::decode_row;
use crate::error::{map_error, map_pool_error};

/// How long `connect` waits for a free connection, for a new one to open, and for a recycled one
/// to answer, before the query fails.
const POOL_TIMEOUT: Duration = Duration::from_secs(5);

/// A PostgreSQL driver: a pool of `tokio-postgres` connections.
///
/// Pass it to [`PostgresDialect::new`](kiseri::dialect::postgres::PostgresDialect::new). It needs
/// the tokio runtime. A clone shares the pool.
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct PostgresDriver {
    pool: Pool,
}

impl PostgresDriver {
    /// Builds a pool for `url` (`postgres://user:password@host:port/database`, or the key-value
    /// form `tokio-postgres` accepts) without TLS. The pool opens connections on first use, so a
    /// wrong host or password fails the first query, not this call. A query waits at most five
    /// seconds for a free connection ([`Error::ConnectionBusy`]).
    ///
    /// The connection is not encrypted, so every query and result crosses the network in the
    /// clear; use this for a local or otherwise trusted network. For TLS or other pool settings build a [`deadpool_postgres::Pool`] and pass it to
    /// [`from_pool`](Self::from_pool).
    ///
    /// Since v0.1.0.
    pub fn connect(url: &str) -> Result<Self> {
        let config: Config = url.parse().map_err(map_error)?;
        let pool = Pool::builder(Manager::new(config, NoTls))
            .runtime(Runtime::Tokio1)
            .wait_timeout(Some(POOL_TIMEOUT))
            .create_timeout(Some(POOL_TIMEOUT))
            .recycle_timeout(Some(POOL_TIMEOUT))
            .build()
            .map_err(|error| Error::Driver(Arc::new(error)))?;
        Ok(Self { pool })
    }

    /// Uses a pool the caller built, with their TLS connector, size, and timeouts. A pool without
    /// a wait timeout (and a runtime, which timeouts need) makes a query wait for a free
    /// connection without limit.
    ///
    /// Since v0.1.0.
    pub fn from_pool(pool: Pool) -> Self {
        Self { pool }
    }
}

impl Driver for PostgresDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async {
            let client = self.pool.get().await.map_err(map_pool_error)?;
            Ok(Box::new(PostgresConnection { client }) as Box<dyn DatabaseConnection>)
        })
    }

    /// The pooled connection goes back to the pool when its value drops, which is also what a
    /// cancelled query does.
    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(std::future::ready(Ok(())))
    }
}

struct PostgresConnection {
    client: Client,
}

impl PostgresConnection {
    /// The token that cancels the query running on this connection from another connection.
    #[allow(dead_code)]
    fn cancel_token(&self) -> CancelToken {
        self.client.cancel_token()
    }
}

impl DatabaseConnection for PostgresConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(run(&self.client, query))
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        Box::pin(ChunkStream {
            state: Some(Box::new(State::Start {
                client: &mut self.client,
                query,
                // A portal reads at most `i32::MAX` rows, and `0` would mean no limit.
                chunk_size: chunk_size.clamp(1, i32::MAX as usize),
            })),
            step: None,
        })
    }
}

fn column_names(statement: &Statement) -> Arc<[String]> {
    statement
        .columns()
        .iter()
        .map(|column| column.name().to_owned())
        .collect()
}

async fn next_row(stream: &mut Pin<&mut RowStream>) -> Option<std::result::Result<PgRow, PgError>> {
    poll_fn(|cx| stream.as_mut().poll_next(cx)).await
}

/// Postgres reports the changed-row count in the command tag; `tokio-postgres` exposes the count
/// but not the tag. A write the builders compile is known from its node; raw SQL is counted as a
/// write when it returns no columns, so a raw `select` does not report its row count as changes.
fn counts_as_write(query: &CompiledQuery, statement: &Statement) -> bool {
    match query.query {
        RootNode::Insert(_) | RootNode::Update(_) | RootNode::Delete(_) => true,
        RootNode::Select(_) => false,
        RootNode::Raw(_) => statement.columns().is_empty(),
    }
}

async fn run(client: &Client, query: &CompiledQuery) -> Result<QueryResult> {
    let statement = client.prepare(&query.sql).await.map_err(map_error)?;
    let params: Vec<Param<'_>> = query.parameters.iter().map(Param).collect();
    let columns = column_names(&statement);
    let stream = client.query_raw(&statement, &params).await.map_err(map_error)?;
    let mut stream = pin!(stream);
    let mut rows = Vec::new();
    while let Some(row) = next_row(&mut stream).await {
        rows.push(decode_row(&row.map_err(map_error)?, &columns)?);
    }
    let num_affected_rows = if counts_as_write(query, &statement) {
        stream.rows_affected()
    } else {
        None
    };
    Ok(QueryResult {
        rows,
        num_affected_rows,
        insert_id: None,
    })
}

/// Where a portal stream is. A portal exists only inside a transaction, so the stream opens one,
/// reads `chunk_size` rows at a time, and commits when the portal is exhausted (a write with
/// `returning` must keep its changes). Dropping the stream drops the transaction, which rolls it
/// back.
enum State<'a> {
    Start {
        client: &'a mut Client,
        query: &'a CompiledQuery,
        chunk_size: usize,
    },
    Reading {
        transaction: Transaction<'a>,
        portal: Portal,
        columns: Arc<[String]>,
        chunk_size: usize,
    },
    Commit(Transaction<'a>),
}

type Step<'a> = Option<(Result<QueryResult>, Option<Box<State<'a>>>)>;

struct ChunkStream<'a> {
    state: Option<Box<State<'a>>>,
    step: Option<BoxFuture<'a, Step<'a>>>,
}

impl<'a> Stream for ChunkStream<'a> {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.step.is_none() {
            let Some(state) = self.state.take() else {
                return Poll::Ready(None);
            };
            self.step = Some(Box::pin(advance(*state)));
        }
        let Some(step) = self.step.as_mut() else {
            return Poll::Ready(None);
        };
        match step.as_mut().poll(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(output) => {
                self.step = None;
                match output {
                    None => Poll::Ready(None),
                    Some((item, next)) => {
                        self.state = next;
                        Poll::Ready(Some(item))
                    }
                }
            }
        }
    }
}

/// One step of the stream: open the portal, read a chunk, or commit.
async fn advance(state: State<'_>) -> Step<'_> {
    let (transaction, portal, columns, chunk_size) = match state {
        State::Start {
            client,
            query,
            chunk_size,
        } => match open(client, query).await {
            Ok((transaction, portal, columns)) => (transaction, portal, columns, chunk_size),
            Err(error) => return Some((Err(error), None)),
        },
        State::Reading {
            transaction,
            portal,
            columns,
            chunk_size,
        } => (transaction, portal, columns, chunk_size),
        State::Commit(transaction) => return finish(transaction).await,
    };
    let rows = match read_chunk(&transaction, &portal, &columns, chunk_size).await {
        Ok(rows) => rows,
        Err(error) => return Some((Err(error), None)),
    };
    if rows.is_empty() {
        return finish(transaction).await;
    }
    // A short chunk means the portal is exhausted: skip the empty read Kysely's cursor makes.
    let next = if rows.len() < chunk_size {
        State::Commit(transaction)
    } else {
        State::Reading {
            transaction,
            portal,
            columns,
            chunk_size,
        }
    };
    let result = QueryResult {
        rows,
        ..QueryResult::default()
    };
    Some((Ok(result), Some(Box::new(next))))
}

async fn finish(transaction: Transaction<'_>) -> Step<'_> {
    match transaction.commit().await {
        Ok(()) => None,
        Err(error) => Some((Err(map_error(error)), None)),
    }
}

async fn open<'a>(client: &'a mut Client, query: &CompiledQuery) -> Result<(Transaction<'a>, Portal, Arc<[String]>)> {
    let transaction = client.transaction().await.map_err(map_error)?;
    let statement = transaction.prepare(&query.sql).await.map_err(map_error)?;
    let params: Vec<Param<'_>> = query.parameters.iter().map(Param).collect();
    let portal = transaction.bind_raw(&statement, &params).await.map_err(map_error)?;
    Ok((transaction, portal, column_names(&statement)))
}

async fn read_chunk(
    transaction: &Transaction<'_>,
    portal: &Portal,
    columns: &Arc<[String]>,
    chunk_size: usize,
) -> Result<Vec<kiseri::Row>> {
    let max_rows = i32::try_from(chunk_size).unwrap_or(i32::MAX);
    let stream = transaction
        .query_portal_raw(portal, max_rows)
        .await
        .map_err(map_error)?;
    let mut stream = pin!(stream);
    let mut rows = Vec::new();
    while let Some(row) = next_row(&mut stream).await {
        rows.push(decode_row(&row.map_err(map_error)?, columns)?);
    }
    Ok(rows)
}
