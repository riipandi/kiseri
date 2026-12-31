//! What runs on the worker thread: binding, executing, and decoding. The driver sends these as
//! commands and the results come back through the oneshot or the channel.
//!
//! `turso`'s futures are runtime-neutral: they take the waker of whoever polls them and need no
//! reactor, so the worker polls them with a parked-thread waker. A statement that does no I/O
//! never returns `Pending`, which is why each connection has its own thread: only a thread of its
//! own can be interrupted from outside.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kiseri::driver::QueryResult;
use kiseri::{Error, Result, Row, Value};
use turso::params::Params;
use turso::{Connection, Value as SqlValue};

use crate::channel::Sender;
use crate::error::{map_error, multiple_statements};
use crate::scan::has_second_statement;

/// A unit of work for the thread that owns the connection.
pub(crate) type Command = Box<dyn FnOnce(&mut Connection) + Send>;

/// The flag is what counts as a wake. The thread's park token alone does not: code inside the future may
/// park the same thread and take the token.
struct Unpark {
    thread: Thread,
    woken: AtomicBool,
}

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.woken.store(true, Ordering::Release);
        self.thread.unpark();
    }
}

/// Runs a future to completion on the current thread, parking while it waits.
pub(crate) fn block_on<T>(future: impl Future<Output = T>) -> T {
    let unpark = Arc::new(Unpark {
        thread: thread::current(),
        woken: AtomicBool::new(false),
    });
    let waker = Waker::from(Arc::clone(&unpark));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => {
                while !unpark.woken.swap(false, Ordering::Acquire) {
                    thread::park();
                }
            }
        }
    }
}

/// Converts a parameter to the value `turso` binds.
///
/// Turso has no boolean, JSON, UUID, or date storage, as SQLite has none: a boolean binds as `0` or
/// `1`, JSON as text, a UUID as a 16-byte blob, a date, time, or date-time as ISO 8601 text, and a
/// timestamp as RFC 3339 text in UTC (`2026-12-12T12:04:32Z`).
pub(crate) fn to_sql(value: &Value) -> Result<SqlValue> {
    Ok(match value {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
        Value::I64(n) => SqlValue::Integer(*n),
        Value::F64(f) => SqlValue::Real(*f),
        Value::Text(s) => SqlValue::Text(s.clone()),
        Value::Bytes(b) => SqlValue::Blob(b.clone()),
        #[cfg(feature = "json")]
        Value::Json(json) => SqlValue::Text(json.to_string()),
        #[cfg(feature = "uuid")]
        Value::Uuid(uuid) => SqlValue::Blob(uuid.as_bytes().to_vec()),
        #[cfg(feature = "jiff")]
        Value::Date(date) => SqlValue::Text(date.to_string()),
        #[cfg(feature = "jiff")]
        Value::Time(time) => SqlValue::Text(time.to_string()),
        #[cfg(feature = "jiff")]
        Value::DateTime(datetime) => SqlValue::Text(datetime.to_string()),
        #[cfg(feature = "jiff")]
        Value::Timestamp(timestamp) => SqlValue::Text(timestamp.to_string()),
        // Another crate can switch on a `kiseri` feature that this crate's own feature did not
        // forward; that value has no binding here, so it fails instead of binding wrongly. The
        // message leaves the value out: it is a parameter, and a parameter may be a secret.
        #[allow(unreachable_patterns)]
        _ => {
            return Err(Error::Driver(Arc::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "cannot bind a parameter: enable the matching `kiseri-turso` feature (json, uuid, or jiff)",
            ))));
        }
    })
}

pub(crate) fn to_sql_all(values: &[Value]) -> Result<Vec<SqlValue>> {
    values.iter().map(to_sql).collect()
}

/// Reads one column by its storage class. A date, JSON, or UUID column comes back as text or a
/// blob, and `FromValue` parses those. Turso keeps text valid UTF-8, so there is no decode error.
fn from_sql(value: SqlValue) -> Value {
    match value {
        SqlValue::Null => Value::Null,
        SqlValue::Integer(n) => Value::I64(n),
        SqlValue::Real(f) => Value::F64(f),
        SqlValue::Text(s) => Value::Text(s),
        SqlValue::Blob(b) => Value::Bytes(b),
    }
}

async fn next_row(rows: &mut turso::Rows, columns: &Arc<[String]>) -> Result<Option<Row>> {
    let Some(row) = rows.next().await.map_err(map_error)? else {
        return Ok(None);
    };
    let values = (0..columns.len())
        .map(|index| row.get_value(index).map(from_sql).map_err(map_error))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(Row::new(Arc::clone(columns), values)))
}

/// What a statement that returns no rows reports: the rows it changed and the connection's last
/// inserted row id, as Kysely's SQLite driver does for a statement that is not a reader.
fn write_result(connection: &Connection, changes: u64) -> QueryResult {
    QueryResult {
        rows: Vec::new(),
        num_affected_rows: Some(changes),
        insert_id: Some(connection.last_insert_rowid()),
    }
}

fn reject_second_statement(sql: &str) -> Result<()> {
    if has_second_statement(sql) {
        return Err(multiple_statements());
    }
    Ok(())
}

/// Runs one statement and collects its rows.
pub(crate) fn run_query(connection: &Connection, sql: &str, parameters: Vec<SqlValue>) -> Result<QueryResult> {
    reject_second_statement(sql)?;
    block_on(async {
        let mut statement = connection.prepare(sql).await.map_err(map_error)?;
        if statement.column_count() == 0 {
            let changes = statement
                .execute(Params::Positional(parameters))
                .await
                .map_err(map_error)?;
            return Ok(write_result(connection, changes));
        }
        let columns: Arc<[String]> = statement.column_names().into();
        let mut rows = statement
            .query(Params::Positional(parameters))
            .await
            .map_err(map_error)?;
        let mut collected = Vec::new();
        while let Some(row) = next_row(&mut rows, &columns).await? {
            collected.push(row);
        }
        Ok(QueryResult {
            rows: collected,
            ..QueryResult::default()
        })
    })
}

/// Runs one statement and sends its rows to `sender` in chunks of at most `chunk_size`. A statement
/// that returns no rows sends one result with its counts.
pub(crate) fn run_stream(
    connection: &Connection,
    sql: &str,
    parameters: Vec<SqlValue>,
    chunk_size: usize,
    sender: &Sender<Result<QueryResult>>,
) {
    if let Err(error) = reject_second_statement(sql) {
        let _ = sender.send(Err(error));
        return;
    }
    block_on(async {
        let mut statement = match connection.prepare(sql).await.map_err(map_error) {
            Ok(statement) => statement,
            Err(error) => {
                let _ = sender.send(Err(error));
                return;
            }
        };
        if statement.column_count() == 0 {
            let result = statement
                .execute(Params::Positional(parameters))
                .await
                .map(|changes| write_result(connection, changes))
                .map_err(map_error);
            let _ = sender.send(result);
            return;
        }
        let columns: Arc<[String]> = statement.column_names().into();
        let mut rows = match statement.query(Params::Positional(parameters)).await.map_err(map_error) {
            Ok(rows) => rows,
            Err(error) => {
                let _ = sender.send(Err(error));
                return;
            }
        };
        pump_chunks(&mut rows, &columns, chunk_size, sender).await;
    });
}

/// Pulls rows into chunks and sends each one, blocking while the channel is full. It stops when the
/// receiver is gone, so a dropped stream stops reading the table.
async fn pump_chunks(
    rows: &mut turso::Rows,
    columns: &Arc<[String]>,
    chunk_size: usize,
    sender: &Sender<Result<QueryResult>>,
) {
    let chunk_size = chunk_size.max(1);
    let mut chunk = Vec::new();
    let send_chunk = |chunk: &mut Vec<Row>| {
        let rows = std::mem::take(chunk);
        sender
            .send(Ok(QueryResult {
                rows,
                ..QueryResult::default()
            }))
            .is_ok()
    };
    loop {
        match next_row(rows, columns).await {
            Ok(Some(row)) => {
                chunk.push(row);
                if chunk.len() >= chunk_size && !send_chunk(&mut chunk) {
                    return;
                }
            }
            Ok(None) => {
                if !chunk.is_empty() {
                    send_chunk(&mut chunk);
                }
                return;
            }
            Err(error) => {
                if chunk.is_empty() || send_chunk(&mut chunk) {
                    let _ = sender.send(Err(error));
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_core_variants() {
        assert_eq!(to_sql(&Value::Bool(true)).unwrap(), SqlValue::Integer(1));
        assert_eq!(to_sql(&Value::Bool(false)).unwrap(), SqlValue::Integer(0));
        assert_eq!(to_sql(&Value::Null).unwrap(), SqlValue::Null);
        assert_eq!(to_sql(&Value::Bytes(vec![1, 2])).unwrap(), SqlValue::Blob(vec![1, 2]));
    }

    #[cfg(feature = "json")]
    #[test]
    fn binds_json_as_text() {
        let json = serde_json::json!({ "wand": "holly" });
        assert_eq!(
            to_sql(&Value::Json(json)).unwrap(),
            SqlValue::Text(r#"{"wand":"holly"}"#.into())
        );
    }

    #[cfg(feature = "uuid")]
    #[test]
    fn binds_uuid_as_sixteen_bytes() {
        let uuid = uuid::Uuid::from_u128(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10);
        let SqlValue::Blob(bytes) = to_sql(&Value::Uuid(uuid)).unwrap() else {
            panic!("expected a blob");
        };
        assert_eq!(bytes, (1..=16).collect::<Vec<u8>>());
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn binds_dates_as_iso_text_and_timestamps_in_utc() {
        use jiff::civil::{date, time};
        let text = |value: Value| match to_sql(&value).unwrap() {
            SqlValue::Text(text) => text,
            other => panic!("expected text, got {other:?}"),
        };
        assert_eq!(text(Value::Date(date(1991, 7, 31))), "1991-07-31");
        assert_eq!(text(Value::Time(time(9, 30, 5, 0))), "09:30:05");
        assert_eq!(text(Value::DateTime(date(1991, 7, 31).at(9, 30, 5, 0))), "1991-07-31T09:30:05");
        let timestamp = "1991-07-31T09:30:05+02:00".parse::<jiff::Timestamp>().unwrap();
        assert_eq!(text(Value::Timestamp(timestamp)), "1991-07-31T07:30:05Z");
    }

    /// Leaves a wake behind, then parks the thread for a reason of its own, as a contended lock inside the
    /// engine may do.
    struct ParksWhilePolled(bool);

    impl Future for ParksWhilePolled {
        type Output = &'static str;

        fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            if std::mem::replace(&mut self.0, true) {
                return Poll::Ready("Mischief managed");
            }
            cx.waker().wake_by_ref();
            thread::park();
            Poll::Pending
        }
    }

    #[test]
    fn a_wake_is_kept_when_the_future_parks_the_thread_itself() {
        let (answer, answered) = std::sync::mpsc::channel();
        thread::spawn(move || answer.send(block_on(ParksWhilePolled(false))));
        let answer = answered.recv_timeout(std::time::Duration::from_secs(10));
        assert_eq!(answer, Ok("Mischief managed"));
    }
}
