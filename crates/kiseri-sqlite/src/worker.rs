//! What runs on the worker thread: binding, executing, and decoding. Nothing here is async; the
//! driver sends these as commands and the results come back through the oneshot or the channel.

use std::sync::Arc;

use kiseri::driver::QueryResult;
use kiseri::{Error, Result, Row, Value};
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{Connection, Rows, params_from_iter};

use crate::channel::Sender;
use crate::error::map_error;

/// A unit of work for the thread that owns the connection.
pub(crate) type Command = Box<dyn FnOnce(&mut Connection) + Send>;

/// Converts a parameter to the value `rusqlite` binds (`rusqlite` 0.44's `ToSql` no longer takes
/// a plain value, so the conversion goes through `rusqlite::types::Value`).
///
/// SQLite has no boolean, JSON, UUID, or date storage: a boolean binds as `0` or `1`, JSON as text,
/// a UUID as a 16-byte blob, a date, time, or date-time as ISO 8601 text, and a timestamp as
/// RFC 3339 text in UTC (`2026-12-12T12:04:32Z`).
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
                "cannot bind a parameter: enable the matching `kiseri-sqlite` feature (json, uuid, or jiff)",
            ))));
        }
    })
}

pub(crate) fn to_sql_all(values: &[Value]) -> Result<Vec<SqlValue>> {
    values.iter().map(to_sql).collect()
}

/// Reads one column by its storage class. A date, JSON, or UUID column comes back as text or a
/// blob, and `FromValue` parses those.
fn from_sql(value: ValueRef<'_>, column: &str) -> Result<Value> {
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(n) => Value::I64(n),
        ValueRef::Real(f) => Value::F64(f),
        ValueRef::Text(bytes) => Value::Text(String::from_utf8(bytes.to_vec()).map_err(|_| Error::Decode {
            column: column.to_owned(),
            message: "text is not valid UTF-8".to_owned(),
        })?),
        ValueRef::Blob(bytes) => Value::Bytes(bytes.to_vec()),
    })
}

fn next_row(rows: &mut Rows<'_>, columns: &Arc<[String]>) -> Result<Option<Row>> {
    let Some(row) = rows.next().map_err(map_error)? else {
        return Ok(None);
    };
    let values = columns
        .iter()
        .enumerate()
        .map(|(index, name)| from_sql(row.get_ref(index).map_err(map_error)?, name))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(Row::new(Arc::clone(columns), values)))
}

/// What a statement that returns no rows reports: the rows it changed and the connection's last
/// inserted row id, as Kysely's SQLite driver does for a statement that is not a reader.
fn write_result(connection: &Connection, changes: usize) -> QueryResult {
    QueryResult {
        rows: Vec::new(),
        num_affected_rows: Some(changes as u64),
        insert_id: Some(connection.last_insert_rowid()),
    }
}

/// Runs one statement and collects its rows.
pub(crate) fn run_query(connection: &Connection, sql: &str, parameters: Vec<SqlValue>) -> Result<QueryResult> {
    let mut statement = connection.prepare_cached(sql).map_err(map_error)?;
    if statement.column_count() == 0 {
        let changes = statement.execute(params_from_iter(parameters)).map_err(map_error)?;
        return Ok(write_result(connection, changes));
    }
    let columns: Arc<[String]> = statement.column_names().map(String::from).collect();
    let mut rows = statement.query(params_from_iter(parameters)).map_err(map_error)?;
    let mut collected = Vec::new();
    while let Some(row) = next_row(&mut rows, &columns)? {
        collected.push(row);
    }
    Ok(QueryResult {
        rows: collected,
        ..QueryResult::default()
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
    let mut statement = match connection.prepare_cached(sql).map_err(map_error) {
        Ok(statement) => statement,
        Err(error) => {
            let _ = sender.send(Err(error));
            return;
        }
    };
    if statement.column_count() == 0 {
        let result = statement
            .execute(params_from_iter(parameters))
            .map(|changes| write_result(connection, changes))
            .map_err(map_error);
        let _ = sender.send(result);
        return;
    }
    let columns: Arc<[String]> = statement.column_names().map(String::from).collect();
    let mut rows = match statement.query(params_from_iter(parameters)).map_err(map_error) {
        Ok(rows) => rows,
        Err(error) => {
            let _ = sender.send(Err(error));
            return;
        }
    };
    pump_chunks(|| next_row(&mut rows, &columns), chunk_size, sender);
}

/// Pulls rows from `next` into chunks and sends each one, blocking while the channel is full. It
/// stops when the receiver is gone, so a dropped stream stops reading the table.
pub(crate) fn pump_chunks(
    mut next: impl FnMut() -> Result<Option<Row>>,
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
        match next() {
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
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread;
    use std::time::Duration;

    use futures_core::Stream;

    use super::*;
    use crate::channel::bounded;

    struct Unpark(thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    fn next_chunk(receiver: &mut crate::channel::Receiver<Result<QueryResult>>) -> Option<Result<QueryResult>> {
        let waker = Waker::from(Arc::new(Unpark(thread::current())));
        let mut cx = Context::from_waker(&waker);
        loop {
            match std::pin::Pin::new(&mut *receiver).poll_next(&mut cx) {
                Poll::Ready(item) => return item,
                Poll::Pending => thread::park(),
            }
        }
    }

    fn row(n: i64) -> Row {
        Row::new(Arc::from(vec![String::from("n")]), vec![Value::I64(n)])
    }

    #[test]
    fn the_producer_reads_only_as_far_as_the_buffer_allows() {
        const CAPACITY: usize = 2;
        const CHUNK: usize = 100;
        let (tx, mut rx) = bounded(CAPACITY);
        let read = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&read);
        let producer = thread::spawn(move || {
            pump_chunks(
                || {
                    let n = counter.fetch_add(1, Ordering::SeqCst);
                    Ok((n < 10_000).then(|| row(n as i64)))
                },
                CHUNK,
                &tx,
            );
        });
        let first = next_chunk(&mut rx).unwrap().unwrap();
        assert_eq!(first.rows.len(), CHUNK);
        thread::sleep(Duration::from_millis(200));
        // The consumer holds one chunk, the buffer holds CAPACITY, and one more is being built; the
        // extra read is the row that finds the sender full.
        let bound = (CAPACITY + 2) * CHUNK + 1;
        assert!(
            read.load(Ordering::SeqCst) <= bound,
            "read {} rows",
            read.load(Ordering::SeqCst)
        );
        let mut total = first.rows.len();
        while let Some(chunk) = next_chunk(&mut rx) {
            let chunk = chunk.unwrap();
            assert!(chunk.rows.len() <= CHUNK);
            total += chunk.rows.len();
        }
        assert_eq!(total, 10_000);
        producer.join().unwrap();
    }

    #[test]
    fn rows_before_an_error_are_sent_first() {
        let (tx, mut rx) = bounded(4);
        let mut n = 0;
        pump_chunks(
            || {
                n += 1;
                if n <= 3 { Ok(Some(row(n))) } else { Err(Error::NoResult) }
            },
            10,
            &tx,
        );
        drop(tx);
        assert_eq!(next_chunk(&mut rx).unwrap().unwrap().rows.len(), 3);
        assert!(matches!(next_chunk(&mut rx), Some(Err(Error::NoResult))));
        assert!(next_chunk(&mut rx).is_none());
    }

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
}
