---
status: resolved
created: 2026-12-14T20:50:00+07:00
updated: 2026-12-14T21:30:00+07:00
summary: "A Postgres stream of a statement that returns no rows (an update or delete without returning) yields no chunk, so the rows it changed are not reported; SQLite yields one chunk with the count."
count: 1
---

# Postgres streams drop the counts of a statement without rows

Found while writing the streams cases of plan-00005 (phase 4). `DatabaseConnection::stream_query` yields `QueryResult` chunks. For a statement that returns no rows, the SQLite driver yields one chunk with `num_affected_rows` (`write_result`, `crates/kiseri-sqlite/src/worker.rs:88`, reached from the stream at `:132`); the Postgres driver yields nothing. `Kiseri::stream` and `stream_as` map chunks to rows and drop the counts, so only a caller of the driver trait sees the difference.

## A write without `returning` streams no chunk on Postgres

- status: resolved (2026-12-14; the owner picked option A, Postgres streams the count as SQLite does)
  area: kiseri-postgres (`advance`, `crates/kiseri-postgres/src/driver.rs:500`; `read_rows`, `:569`)
  summary: both paths end the stream when a read returns no rows (`rows.is_empty()` at `:540` and `:593`), and every chunk is built as `QueryResult { rows, ..QueryResult::default() }`, so `num_affected_rows` is always `None` on a stream. The statement itself runs and commits (the case checks the changed rows afterwards). The shared case `a_statement_without_rows_streams_its_counts` asserts the SQLite chunk and, for Postgres, that the stream is empty (`Profile::stream_reports_counts`).
  plan: read `rows_affected()` of the portal's row stream after the last read, and when the statement counts as a write (`counts_as_write`, `driver.rs:401`) and no rows came back, yield one `QueryResult` holding the count before the commit step; the same in the `Rows` path used inside a caller's transaction. It needs the prepared statement or the root node kept in `State`, about thirty lines across two paths, so it is not a fix inside the test phase. Kysely's `streamQuery` yields only `{ rows }`, so Postgres matches Kysely here and SQLite is the one that differs (K69).
  trigger: a caller of the driver trait that needs the count of a streamed write, or the Turso and libSQL drivers, which must pick one behavior; then `Profile::stream_reports_counts` goes away.
  fix: a write that returns no rows streams one `QueryResult` with `num_affected_rows` from `RowStream::rows_affected` (tokio-postgres 0.7.19, set by `CommandComplete`), in `read_rows` (the caller's transaction) and `advance` (the portal); `State` carries `count_write`, set from `counts_as_write` until the first chunk. `Profile::stream_reports_counts` is removed and K69 now says every driver streams the count, which Kysely's `streamQuery` does not.
