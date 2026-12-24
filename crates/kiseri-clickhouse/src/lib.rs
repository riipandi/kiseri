//! The ClickHouse dialect for `kiseri`.
//!
//! [`ClickhouseDialect`] compiles ClickHouse SQL for versions 26.3 and 26.8.
//! [`ClickhouseDriver`] runs it over HTTP:
//!
//! ```no_run
//! use kiseri::Kiseri;
//! use kiseri_clickhouse::{ClickhouseDialect, ClickhouseDriver};
//!
//! # async fn example() -> kiseri::Result<()> {
//! let driver = ClickhouseDriver::connect("clickhouse://harry:hedwig@localhost:8123/hogwarts")?;
//! let db = Kiseri::new(ClickhouseDialect::new(driver));
//! let rows = db.select_from("wizard").select("last_name").execute().await?;
//! # Ok(())
//! # }
//! ```
//!
//! `ClickhouseDialect::compile_only()` has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_clickhouse::ClickhouseDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(ClickhouseDialect::compile_only());
//! let query = db
//!     .select_from("wizard")
//!     .select_all()
//!     .and_where("last_name", "=", "Granger")
//!     .limit(5)
//!     .compile()?;
//! assert_eq!(
//!     query.sql,
//!     r#"select * from "wizard" where "last_name" = {p1:String} limit {p2:Int64}"#
//! );
//! # Ok(())
//! # }
//! ```
//!
//! The compiler keeps one API across databases where ClickHouse spells a form differently: an
//! `update` becomes `alter table .. update`, `union`, `intersect`, and `except` write `distinct`,
//! and `rename_to` becomes `rename table`. It refuses what ClickHouse has no syntax for, such as
//! `returning`, `on conflict`, a unique constraint, and a foreign key, when the query compiles.
//!
//! A column is not nullable unless its type says so, which is ClickHouse's own reading: write
//! `sql::raw("Nullable(String)")` for one that takes null. A primary key orders the table and is
//! not unique. An engine goes after the columns with `modify_end`:
//!
//! ```
//! use kiseri::{Kiseri, sql};
//! use kiseri_clickhouse::ClickhouseDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(ClickhouseDialect::compile_only());
//! let query = db
//!     .schema()
//!     .create_table("owl_post")
//!     .add_column("id", "bigint")
//!     .add_column("sent_at", "timestamp")
//!     .add_column("note", sql::raw("Nullable(String)"))
//!     .modify_end(sql::raw("engine = MergeTree order by (id, sent_at)"))
//!     .compile()?;
//! assert_eq!(
//!     query.sql,
//!     r#"create table "owl_post" ("id" bigint, "sent_at" DateTime64(6), "note" Nullable(String)) engine = MergeTree order by (id, sent_at)"#
//! );
//! # Ok(())
//! # }
//! ```
//!
//! The feature `driver`, on by default, adds the driver. The features `json`, `uuid`, and `jiff`
//! forward to the features of `kiseri` that add the matching [`Value`](kiseri::Value) variants:
//! arrays, maps, and tuples need `json` to be read, and dates and times need `jiff`.
//!
//! Since v0.9.0.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "driver")]
mod bind;
#[cfg(feature = "driver")]
mod builder;
#[cfg(feature = "driver")]
mod config;
#[cfg(feature = "driver")]
mod decode;
mod dialect;
#[cfg(feature = "driver")]
mod driver;
#[cfg(feature = "driver")]
mod error;

#[cfg(feature = "driver")]
pub use builder::ClickhouseDriverBuilder;
pub use dialect::{ClickhouseAdapter, ClickhouseDialect, ClickhouseIntrospector, ClickhouseQueryCompiler};
#[cfg(feature = "driver")]
pub use driver::ClickhouseDriver;
#[cfg(feature = "driver")]
pub use error::ClickhouseError;
