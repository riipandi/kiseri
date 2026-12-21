//! The DuckDB dialect for `kiseri`: [`DuckdbDialect`] with its query compiler, adapter, and
//! introspector. `DuckdbDialect::compile_only()` has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_duckdb::DuckdbDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(DuckdbDialect::compile_only());
//! let query = db
//!     .select_from("wizard")
//!     .select_all()
//!     .and_where("last_name", "=", "Granger")
//!     .compile()?;
//! assert_eq!(query.sql, r#"select * from "wizard" where "last_name" = $1"#);
//! # Ok(())
//! # }
//! ```
//!
//! DuckDB's SQL is close to Postgres's, so the compiler writes the default text and refuses what
//! DuckDB cannot run. It has no `auto_increment`: key a table from a sequence with
//! `default_to(sql::raw("nextval('wizard_id')"))`.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod dialect;

pub use dialect::{DuckdbAdapter, DuckdbDialect, DuckdbIntrospector, DuckdbQueryCompiler};
