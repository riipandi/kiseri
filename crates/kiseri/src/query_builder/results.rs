//! Mirrors Kysely's `insert-result.ts`, `update-result.ts`, `delete-result.ts`, and `merge-result.ts`:
//! the summary a write returns when it has no `returning` clause.

/// The summary of an `insert`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InsertResult {
    /// The row id of an inserted row, for databases that report one: the last row on SQLite, the
    /// first row of the statement on MySQL.
    pub insert_id: Option<i64>,
    /// The number of rows inserted (or updated, by an upsert); `None` when the driver cannot say.
    pub num_inserted_or_updated_rows: Option<u64>,
}

/// The summary of an `update`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpdateResult {
    /// The number of rows updated; 0 when the driver cannot say.
    pub num_updated_rows: u64,
}

/// The summary of a `delete`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeleteResult {
    /// The number of rows deleted; 0 when the driver cannot say.
    pub num_deleted_rows: u64,
}

/// The summary of a `merge`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeResult {
    /// The number of rows the merge inserted, updated, or deleted; 0 when the driver cannot say.
    pub num_changed_rows: u64,
}
