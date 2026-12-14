//! What a driver supplies to run the suite.

use std::any::Any;
use std::future::Future;

use kiseri::Kiseri;

/// The intended differences between drivers. A case asserts the behavior its field names, so a driver
/// that differs says how here instead of skipping a case.
#[derive(Debug, Clone, Copy)]
pub struct Profile {
    /// An `insert` reports the new row's id in `InsertResult::insert_id`. SQLite does (the last
    /// inserted rowid); Postgres reports none, as Kysely's `PostgresDriver` does.
    pub reports_insert_id: bool,
    /// JSON, UUID, and date values are stored in their own column types and come back as their own
    /// `Value` variants (Postgres). Without it they are encoded (SQLite: JSON and dates as text, a UUID
    /// as a 16-byte blob) and come back as text or bytes, which `FromValue` parses.
    pub native_value_types: bool,
    /// `DatabaseError::code` of a unique constraint violation (SQLite's extended result code,
    /// Postgres's SQLSTATE).
    pub unique_violation_code: &'static str,
    /// `DatabaseError::code` of a primary key violation.
    pub primary_key_violation_code: &'static str,
    /// `DatabaseError::code` of a statement naming a table that does not exist.
    pub missing_table_code: &'static str,
}

/// A database made for one case: a `Kiseri` over the seed, and the driver's [`Profile`].
pub struct Fixture {
    /// Runs the case's queries.
    pub db: Kiseri,
    /// What this driver does differently.
    pub profile: Profile,
    // Dropped after `db`, so a guard can remove the database once the connections are gone.
    _guard: Box<dyn Any>,
}

impl Fixture {
    /// A fixture whose `guard` is kept until the case ends (a schema to drop, a file to remove).
    pub fn new(db: Kiseri, profile: Profile, guard: impl Any) -> Self {
        Self {
            db,
            profile,
            _guard: Box::new(guard),
        }
    }
}

/// A driver under test: a fresh seeded database per case, and a way to run a future.
pub trait Harness {
    /// This driver's intended differences.
    fn profile() -> Profile;

    /// Runs a future to completion on the driver's runtime.
    fn block_on<T>(future: impl Future<Output = T>) -> T;

    /// A fresh database holding the [`seed`](crate::seed) for this driver's dialect.
    fn seeded() -> impl Future<Output = Fixture>;
}
