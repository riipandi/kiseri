//! Migrations: SQL and Rust files that change a database one version at a time.
//!
//! A [`Migration`] is a value with a name, a version, a checksum, and what it runs. A folder of
//! SQL files becomes migrations with [`read_sql_dir`] at run time, and `kiseri::migrations!`
//! embeds SQL and Rust files at compile time. A [`Migrator`] runs them against a database.
//!
//! Since v0.1.0.

mod error;
#[allow(clippy::module_inception)]
mod migration;
mod migrator;
mod results;
mod source;
mod sql_parser;

/// The table a [`Migrator`] records applied migrations in unless [`Migrator::table`] says otherwise,
/// which an introspector hides from `get_tables`.
///
/// Since v0.1.0.
pub const DEFAULT_MIGRATION_TABLE: &str = "kiseri_migration";

pub use error::MigrationError;
pub use migration::{Migration, MigrationFn};
pub use migrator::Migrator;
pub use results::{MigrationDirection, MigrationInfo, MigrationResult, MigrationState, MigrationStatus};
pub use source::read_sql_dir;
pub use sql_parser::split_statements;
