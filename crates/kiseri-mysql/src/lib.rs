//! The MySQL dialect for `kiseri`.
//!
//! [`MysqlDialect`] compiles MySQL SQL: backtick identifiers, `?` placeholders, and `\` and `'`
//! doubled in a text value that is written into the SQL (a column default). It refuses the
//! clauses MySQL cannot run (`returning`, `on conflict`, `full join`, `filter (where ..)`, a
//! `materialized` common table expression, and the rest of the list in
//! [`Clause`](kiseri::query_compiler::Clause)) when the query compiles, and not when the server
//! rejects it. `MysqlDialect::compile_only()` has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_mysql::MysqlDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(MysqlDialect::compile_only());
//! let query = db.select_from("wizard").select_all().and_where("house_id", "=", 1).compile()?;
//! assert_eq!(query.sql, "select * from `wizard` where `house_id` = ?");
//! # Ok(())
//! # }
//! ```
//!
//! MySQL has no DDL inside a transaction: each statement of a migration commits on its own, so a
//! migration that fails halfway leaves what it had already run. The migrator takes its lock with
//! `get_lock`, which belongs to the session.
//!
//! Since v0.3.0.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod dialect;
#[cfg(test)]
mod test_driver;

pub use dialect::{MysqlAdapter, MysqlDialect, MysqlIntrospector, MysqlQueryCompiler};
