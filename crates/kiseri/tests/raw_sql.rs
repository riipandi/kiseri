//! Kysely's `raw-sql.test.ts`, for SQLite and Postgres: `ported 0 / skipped 10 of 10`.
//!
//! Every case builds the SQL with the `sql` template tag (`` sql`first_name between ${'A'} ...` ``)
//! and its substitutions, and the template macro is not in the crate yet. The helpers it
//! substitutes (`sql::val`, `sql::id`, `sql::ref_`, `sql::table`, `sql::lit`, `sql::join`) are
//! used by the ported cases in `where.rs`, `update.rs`, and `sql_injection.rs`. Skipped:
//!
//! - "substitutions should be interpreted as parameters by default"
//! - "sql.lit should turn substitutions from parameters into literal values" (also, `sql::lit`
//!   does not take a string)
//! - "sql.id should turn substitutions from parameters into identifiers"
//! - "sql.id should separate multiple arguments by dots"
//! - "sql.ref should turn substitutions from parameters into column references"
//! - "sql.ref should support schemas and table names"
//! - "sql.table should turn substitutions from parameters into table references"
//! - "sql.table should support schemas"
//! - "sql.join should turn substitutions from parameters into lists of things"
//! - "second argument of sql.join should specify the separator"
