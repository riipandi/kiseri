//! Kysely's `group-by.test.ts`, for SQLite and Postgres: `ported 0 / skipped 6 of 6`.
//!
//! Every case selects a raw `max(first_name)` aliased as `max_first_name`, an aliased expression
//! in `select`, which the builder does not have yet; swapping it for plain columns would test a
//! different query. `group_by` itself is covered by the builder tests inside the crate. Skipped:
//!
//! - "group by one column"
//! - "group by selection"
//! - "group by two columns"
//! - "group by a reference"
//! - "group by a raw expression" (also a raw group key)
//! - "group by a sub query" (also a subquery group key)
