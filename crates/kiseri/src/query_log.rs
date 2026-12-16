//! One `tracing` event per executed query. Compiled only with the `tracing` feature.

use std::time::Instant;

use tracing::Level;

use crate::driver::QueryResult;
use crate::{CompiledQuery, DatabaseErrorKind, Error, Result};

/// The `outcome` field: `ok`, or the kind of the error as a snake_case word.
fn outcome(error: Option<&Error>) -> &'static str {
    match error {
        None => "ok",
        Some(Error::Database(error)) => match error.kind() {
            DatabaseErrorKind::UniqueViolation => "unique_violation",
            DatabaseErrorKind::ForeignKeyViolation => "foreign_key_violation",
            DatabaseErrorKind::NotNullViolation => "not_null_violation",
            DatabaseErrorKind::CheckViolation => "check_violation",
            _ => "database_error",
        },
        Some(Error::Cancelled) => "cancelled",
        Some(Error::ConnectionBusy) => "connection_busy",
        Some(Error::TransactionAborted) => "transaction_aborted",
        Some(Error::TransactionCommitted) => "transaction_committed",
        Some(Error::Driver(_)) => "driver_error",
        Some(_) => "error",
    }
}

/// What one query run adds up to; a stream sums its chunks into one.
#[derive(Default)]
pub(crate) struct Tally {
    rows: u64,
    affected_rows: Option<u64>,
    error: Option<Error>,
    /// The consumer dropped the stream before its end.
    cancelled: bool,
}

impl Tally {
    pub(crate) fn add(&mut self, result: &Result<QueryResult>) {
        match result {
            Ok(chunk) => {
                self.rows += chunk.rows.len() as u64;
                if let Some(affected) = chunk.num_affected_rows {
                    *self.affected_rows.get_or_insert(0) += affected;
                }
            }
            Err(error) => self.error = Some(error.clone()),
        }
    }

    pub(crate) fn fail(&mut self, error: &Error) {
        self.error = Some(error.clone());
    }
}

/// Emits the event: `DEBUG` when the query succeeded, `ERROR` when it failed. The error's message
/// is left out because a database may echo parameter values in it. Parameters are included only
/// when `log_parameters` is set.
pub(crate) fn emit(query: &CompiledQuery, log_parameters: bool, started: Instant, tally: &Tally) {
    let failed = tally.error.is_some();
    let outcome = if tally.cancelled {
        "cancelled"
    } else {
        outcome(tally.error.as_ref())
    };
    let duration_ms = started.elapsed().as_secs_f64() * 1000.0;
    let parameters = log_parameters.then(|| format!("{:?}", query.parameters));
    macro_rules! event {
        ($level:expr) => {
            tracing::event!(
                target: "kiseri::query",
                $level,
                sql = query.sql.as_str(),
                duration_ms,
                rows = tally.rows,
                affected_rows = tally.affected_rows,
                query_id = %query.query_id,
                outcome,
                parameters,
            )
        };
    }
    if failed {
        event!(Level::ERROR)
    } else {
        event!(Level::DEBUG)
    }
}

/// The event of one streamed query. [`finish`](Self::finish) emits it when the driver's stream
/// ends or fails; a value dropped before that (the consumer dropped the stream) emits it with
/// outcome `cancelled` and the rows read until then, or with the error if one was already read.
pub(crate) struct StreamLog<'a> {
    query: &'a CompiledQuery,
    log_parameters: bool,
    started: Instant,
    tally: Tally,
    emitted: bool,
}

impl<'a> StreamLog<'a> {
    pub(crate) fn new(query: &'a CompiledQuery, log_parameters: bool) -> Self {
        Self {
            query,
            log_parameters,
            started: Instant::now(),
            tally: Tally::default(),
            emitted: false,
        }
    }

    pub(crate) fn add(&mut self, result: &Result<QueryResult>) {
        self.tally.add(result);
    }

    pub(crate) fn fail(&mut self, error: &Error) {
        self.tally.fail(error);
    }

    pub(crate) fn finish(mut self) {
        self.emit();
    }

    fn emit(&mut self) {
        self.emitted = true;
        emit(self.query, self.log_parameters, self.started, &self.tally);
    }
}

impl Drop for StreamLog<'_> {
    fn drop(&mut self) {
        if !self.emitted {
            // An error already read is the stream's outcome, even when the consumer dropped it
            // before taking the error.
            self.tally.cancelled = self.tally.error.is_none();
            self.emit();
        }
    }
}
