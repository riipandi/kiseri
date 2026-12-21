//! What runs on the worker thread: executing and decoding. Nothing here is async; the driver sends
//! these as commands and the results come back through the oneshot or the channel.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use duckdb::Connection;
use duckdb::types::Value as DuckValue;
use kiseri::driver::QueryResult;
use kiseri::{Error, Result};

use crate::error::map_error;
use crate::value::row_from;

/// A unit of work for the thread that owns the connection.
pub(crate) type Command = Box<dyn FnOnce(&mut Connection) + Send>;

/// Where the connection's transaction stands, kept by the worker because the `duckdb` crate cannot
/// say (its `is_autocommit` is always `true`). On DuckDB 2.0 every error inside a transaction
/// aborts it, a parse or a catalog error included, and a `commit` of an aborted transaction rolls
/// back and still reports success: the driver has to know, to return `TransactionAborted`.
#[derive(Default)]
pub(crate) struct TransactionState(AtomicU8);

const NONE: u8 = 0;
const OPEN: u8 = 1;
const ABORTED: u8 = 2;

impl TransactionState {
    pub(crate) fn began(&self) {
        self.0.store(OPEN, Ordering::SeqCst);
    }

    pub(crate) fn ended(&self) {
        self.0.store(NONE, Ordering::SeqCst);
    }

    pub(crate) fn is_aborted(&self) -> bool {
        self.0.load(Ordering::SeqCst) == ABORTED
    }

    pub(crate) fn is_active(&self) -> bool {
        self.0.load(Ordering::SeqCst) != NONE
    }

    /// A statement DuckDB ran failed. A row that could not be decoded failed after the statement
    /// ran, so it leaves the transaction alone.
    pub(crate) fn failed(&self, error: &Error) {
        if !matches!(error, Error::Decode { .. }) {
            let _ = self
                .0
                .compare_exchange(OPEN, ABORTED, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
}

/// One statement to run: its text, its bound parameters, and whether its result may be the
/// `Count` of a write.
pub(crate) struct Request {
    pub(crate) sql: String,
    pub(crate) parameters: Vec<DuckValue>,
    pub(crate) may_write: bool,
}

/// The column DuckDB gives the result of an `insert`, `update`, `delete`, and DDL statement: one
/// `BIGINT` named `Count`, with the number of rows changed as its only row (none for DDL).
const WRITE_COLUMN: &str = "Count";

/// Runs one statement and sends its rows to `send` in chunks of at most `chunk_size`, or its count
/// as one result with no rows. `send` returns `false` when nobody listens any more, which stops
/// the read. A failure is sent as the last item.
///
/// `Statement::query` would read the whole result before the first row; the streaming execution
/// (`stream_arrow`) reads DuckDB's chunks as they are asked for, and `raw_query` then reads rows
/// from that same open result, so a large result never sits in memory whole.
pub(crate) fn run(
    connection: &Connection,
    request: Request,
    transaction: &TransactionState,
    chunk_size: usize,
    send: &mut dyn FnMut(Result<QueryResult>) -> bool,
) {
    let fail = |error: Error, send: &mut dyn FnMut(Result<QueryResult>) -> bool| {
        transaction.failed(&error);
        send(Err(error));
    };
    let mut statement = match connection.prepare(&request.sql) {
        Ok(statement) => statement,
        Err(error) => return fail(map_error(error), send),
    };
    match statement.stream_arrow(duckdb::params_from_iter(request.parameters)) {
        Ok(stream) => drop(stream),
        Err(error) => return fail(map_error(error), send),
    }
    let schema = statement.schema();
    let columns: Arc<[String]> = schema.fields().iter().map(|field| field.name().clone()).collect();
    if request.may_write && columns.len() == 1 && columns[0] == WRITE_COLUMN {
        let mut rows = statement.raw_query();
        let changed = match rows.next() {
            Ok(Some(row)) => row.get::<_, i64>(0).map(|n| n.max(0) as u64),
            Ok(None) => Ok(0),
            Err(error) => Err(error),
        };
        return match changed {
            Ok(changed) => {
                send(Ok(QueryResult {
                    rows: Vec::new(),
                    num_affected_rows: Some(changed),
                    insert_id: None,
                }));
            }
            Err(error) => fail(map_error(error), send),
        };
    }
    let zones = column_zones(&schema);
    let mut rows = statement.raw_query();
    pump_chunks(
        || match rows.next() {
            Ok(Some(row)) => row_from(row, &columns, &zones).map(Some),
            Ok(None) => Ok(None),
            Err(error) => Err(map_error(error)),
        },
        chunk_size,
        transaction,
        send,
    );
}

/// Which columns are `TIMESTAMPTZ`: DuckDB's value for it carries no zone, only the column's type.
#[cfg(feature = "jiff")]
fn column_zones(schema: &duckdb::arrow::datatypes::Schema) -> Vec<bool> {
    use duckdb::arrow::datatypes::DataType;
    schema
        .fields()
        .iter()
        .map(|field| matches!(field.data_type(), DataType::Timestamp(_, Some(_))))
        .collect()
}

#[cfg(not(feature = "jiff"))]
fn column_zones(_: &duckdb::arrow::datatypes::Schema) -> Vec<bool> {
    Vec::new()
}

/// Pulls rows from `next` into chunks and sends each one. It stops when `send` says nobody is
/// listening, so a dropped stream stops reading the result.
fn pump_chunks(
    mut next: impl FnMut() -> Result<Option<kiseri::Row>>,
    chunk_size: usize,
    transaction: &TransactionState,
    send: &mut dyn FnMut(Result<QueryResult>) -> bool,
) {
    let chunk_size = chunk_size.max(1);
    let mut chunk = Vec::new();
    let send_chunk = |chunk: &mut Vec<kiseri::Row>, send: &mut dyn FnMut(Result<QueryResult>) -> bool| {
        let rows = std::mem::take(chunk);
        send(Ok(QueryResult {
            rows,
            ..QueryResult::default()
        }))
    };
    loop {
        match next() {
            Ok(Some(row)) => {
                chunk.push(row);
                if chunk.len() >= chunk_size && !send_chunk(&mut chunk, send) {
                    return;
                }
            }
            Ok(None) => {
                if !chunk.is_empty() {
                    send_chunk(&mut chunk, send);
                }
                return;
            }
            Err(error) => {
                transaction.failed(&error);
                if chunk.is_empty() || send_chunk(&mut chunk, send) {
                    send(Err(error));
                }
                return;
            }
        }
    }
}

/// Runs a statement that takes no parameters and returns no rows the caller reads.
pub(crate) fn run_control(connection: &Connection, sql: &'static str, transaction: &TransactionState) -> Result<()> {
    let mut outcome = Ok(());
    run(
        connection,
        Request {
            sql: sql.to_owned(),
            parameters: Vec::new(),
            may_write: true,
        },
        transaction,
        1,
        &mut |item| {
            if let Err(error) = item {
                outcome = Err(error);
            }
            true
        },
    );
    outcome
}

/// Runs one statement and collects its rows.
pub(crate) fn run_query(
    connection: &Connection,
    request: Request,
    transaction: &TransactionState,
) -> Result<QueryResult> {
    let mut result = QueryResult::default();
    let mut failure = None;
    run(connection, request, transaction, usize::MAX, &mut |item| match item {
        Ok(chunk) => {
            result.rows.extend(chunk.rows);
            if chunk.num_affected_rows.is_some() {
                result.num_affected_rows = chunk.num_affected_rows;
            }
            true
        }
        Err(error) => {
            failure = Some(error);
            false
        }
    });
    failure.map_or(Ok(result), Err)
}
