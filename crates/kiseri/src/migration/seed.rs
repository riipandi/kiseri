//! A seed as a value: a name and what it runs, in a transaction of its own where the database has them.

use std::fmt;

use super::MigrationError;
use super::migrator::run_sql;
use super::sql_parser::split_statements;
use crate::driver::BoxFuture;
use crate::{Kiseri, QueryCreator, Result};

/// The function of a Rust seed. A seed file defines
/// `pub async fn seed(db: &kiseri::QueryCreator) -> kiseri::Result<()>`; the function pointer
/// boxes its future, as [`MigrationFn`](super::MigrationFn) does for a migration.
///
/// Since v0.1.0.
pub type SeedFn = for<'a> fn(&'a QueryCreator) -> BoxFuture<'a, Result<()>>;

#[derive(Clone)]
enum Kind {
    Sql(Vec<String>),
    Rust(SeedFn),
    /// The SQL did not parse; `validate` and `run` return the error.
    Invalid(MigrationError),
}

/// One seed: initial or sample rows, written as a SQL file or as Rust code, and run in a
/// transaction of its own (without one on ClickHouse, which has none).
///
/// A seed has a name, the file name without its extension, and no version: seeds of one folder
/// run in file name order, and nothing records that a seed ran, so a seed is written to be safe
/// to run again. `kiseri::seeds!` embeds a folder of `.sql` and `.rs` files at compile time;
/// [`Seed::sql`] and [`Seed::rust`] build one from text and a function you hold. Like a
/// [`Migration`](super::Migration), a seed never fails to build: a SQL seed that does not parse
/// keeps its error, and [`validate`](Self::validate) and [`run`](Self::run) return it.
///
/// ```no_run
/// use kiseri::migration::Seed;
/// use kiseri::{Kiseri, Result};
///
/// async fn sort_houses(db: &Kiseri) -> Result<()> {
///     let seed = Seed::sql(
///         "sort_houses.sql",
///         "insert into house (name) values ('Gryffindor');\n\
///          insert into house (name) values ('Ravenclaw');\n",
///     );
///     seed.validate()?;
///     seed.run(db).await
/// }
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct Seed {
    file: String,
    name: String,
    kind: Kind,
}

impl fmt::Debug for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seed").field("file", &self.file).finish_non_exhaustive()
    }
}

impl Seed {
    /// A SQL seed from the text of the file `file_name` (`sort_houses.sql`; the extension is
    /// optional). The text is a script with none of the `-- +kiseri-up` markers: a statement ends
    /// at a line whose last word ends with `;`, and `-- +kiseri-statement-begin` and
    /// `-- +kiseri-statement-end` wrap a statement that holds semicolons. The rules are those of
    /// [`split_statements`](super::split_statements).
    ///
    /// Since v0.1.0.
    pub fn sql(file_name: &str, text: &str) -> Self {
        let file = with_extension(file_name, "sql");
        let kind = match split_statements(text) {
            Ok(statements) => Kind::Sql(statements),
            Err(MigrationError::Parse { line, message, .. }) => Kind::Invalid(MigrationError::Parse {
                file: file.clone(),
                line,
                message,
            }),
            Err(error) => Kind::Invalid(error),
        };
        Self::new(file, kind)
    }

    /// A Rust seed from the file `file_name` (`sort_wizards.rs`; the extension is optional) and
    /// its function. `kiseri::seeds!` builds these from a folder; call this directly for a seed
    /// that does not live in a file.
    ///
    /// ```
    /// use kiseri::driver::BoxFuture;
    /// use kiseri::migration::Seed;
    /// use kiseri::{QueryCreator, Result, Value};
    ///
    /// fn seed(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    ///     Box::pin(async move {
    ///         db.insert_into("house")
    ///             .values([("name", Value::from("Hufflepuff"))])
    ///             .execute_result()
    ///             .await
    ///             .map(drop)
    ///     })
    /// }
    ///
    /// let seed = Seed::rust("sort_houses.rs", seed);
    /// assert_eq!(seed.name(), "sort_houses");
    /// ```
    ///
    /// Since v0.1.0.
    pub fn rust(file_name: &str, run: SeedFn) -> Self {
        Self::new(with_extension(file_name, "rs"), Kind::Rust(run))
    }

    fn new(file: String, kind: Kind) -> Self {
        let name = file
            .strip_suffix(".sql")
            .or_else(|| file.strip_suffix(".rs"))
            .unwrap_or(&file)
            .to_owned();
        Self { file, name, kind }
    }

    /// The name: the file name without its extension.
    ///
    /// Since v0.1.0.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file name, with its extension.
    ///
    /// Since v0.1.0.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Whether the seed can run: a SQL seed that did not parse returns its error, with the file
    /// name and line. Nothing touches a database, so a caller that runs several seeds checks all
    /// of them first and changes nothing when one is bad.
    ///
    /// Since v0.1.0.
    pub fn validate(&self) -> Result<()> {
        match &self.kind {
            Kind::Invalid(error) => Err(error.clone().into()),
            _ => Ok(()),
        }
    }

    /// Runs the seed in one transaction: a SQL seed runs its statements in order, a Rust seed
    /// runs its function, and the transaction commits when they all succeed. The first failure
    /// rolls the seed back and is returned as it is.
    ///
    /// On a database without transactions
    /// ([`supports_transactions`](crate::dialect::DialectAdapter::supports_transactions) is false:
    /// ClickHouse) the seed runs without one, on one connection: a failure still stops it and is
    /// returned, and the rows written before it stay.
    ///
    /// Since v0.1.0.
    pub async fn run(&self, db: &Kiseri) -> Result<()> {
        if let Kind::Invalid(error) = &self.kind {
            return Err(error.clone().into());
        }
        if db.context.adapter.supports_transactions() {
            db.transaction().execute(async |trx| self.run_on(trx).await).await
        } else {
            db.connection(async |conn| self.run_on(conn).await).await
        }
    }

    async fn run_on(&self, db: &QueryCreator) -> Result<()> {
        match &self.kind {
            Kind::Invalid(error) => Err(error.clone().into()),
            Kind::Sql(statements) => run_sql(db, statements).await,
            Kind::Rust(seed) => seed(db).await,
        }
    }
}

fn with_extension(file_name: &str, extension: &str) -> String {
    if file_name.ends_with(&format!(".{extension}")) {
        file_name.to_owned()
    } else {
        format!("{file_name}.{extension}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_file_name_without_its_extension() {
        assert_eq!(Seed::sql("sort_houses.sql", "").name(), "sort_houses");
        assert_eq!(Seed::sql("sort_houses", "").file(), "sort_houses.sql");
        fn nothing(_: &QueryCreator) -> BoxFuture<'_, Result<()>> {
            Box::pin(async { Ok(()) })
        }
        assert_eq!(Seed::rust("sort_wizards", nothing).file(), "sort_wizards.rs");
    }

    #[test]
    fn sql_that_does_not_parse_keeps_its_error_with_the_file_and_line() {
        let seed = Seed::sql("a_houses.sql", "select 1;\nselect 2\n");
        let error = seed.validate().unwrap_err().to_string();
        assert!(error.contains("a_houses.sql:2: unfinished statement"), "{error}");
        assert!(Seed::sql("a_houses.sql", "select 1;\n").validate().is_ok());
        let marker = Seed::sql("a_houses.sql", "-- +kiseri-up\nselect 1;\n");
        assert!(marker.validate().is_err());
    }
}
