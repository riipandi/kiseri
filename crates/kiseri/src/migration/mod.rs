//! Migrations: SQL and Rust files that change a database one version at a time.
//!
//! A [`Migration`] is a value with a name, a version, a checksum, and what it runs. A folder of
//! SQL files becomes migrations with [`read_sql_dir`] at run time.
//!
//! Since v0.1.0.

mod error;
#[allow(clippy::module_inception)]
mod migration;
mod source;
mod sql_parser;

pub use error::MigrationError;
pub use migration::{Migration, MigrationFn};
pub use source::read_sql_dir;
