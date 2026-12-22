//! The SQL Server dialect for `kiseri`.
//!
//! [`MssqlDialect`] compiles T-SQL for SQL Server 2022 and 2025. `MssqlDialect::compile_only()`
//! has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_mssql::MssqlDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(MssqlDialect::compile_only());
//! let query = db
//!     .select_from("wizard")
//!     .select_all()
//!     .and_where("last_name", "=", "Granger")
//!     .order_by("first_name")
//!     .limit(5)
//!     .compile()?;
//! assert_eq!(
//!     query.sql,
//!     "select * from [wizard] where [last_name] = @P1 order by [first_name] offset 0 rows fetch next @P2 rows only"
//! );
//! # Ok(())
//! # }
//! ```
//!
//! The compiler keeps one API across databases where T-SQL spells a form differently: `limit` and
//! `offset` become `offset .. rows fetch next .. rows only` (with `order by (select null)` when the
//! query has no `order by`), and `returning` becomes `output inserted.<column>` (`deleted.` in a
//! delete). It refuses what SQL Server has no syntax for, such as `on conflict`, row locks, and
//! `create table if not exists`, when the query compiles.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod dialect;

pub use dialect::{MssqlAdapter, MssqlDialect, MssqlIntrospector, MssqlQueryCompiler};
