//! A migration as a value: its identity, its checksum, and what it runs.

use std::fmt;

use sha2::{Digest, Sha256};

use super::MigrationError;
use super::sql_parser::parse_sql;
use crate::QueryCreator;
use crate::Result;
use crate::driver::BoxFuture;

/// The `up` or `down` function of a Rust migration. A migration file defines
/// `pub async fn up(db: &kiseri::QueryCreator) -> kiseri::Result<()>`; the function pointer boxes
/// its future.
///
/// Since v0.1.0.
pub type MigrationFn = for<'a> fn(&'a QueryCreator) -> BoxFuture<'a, Result<()>>;

/// The longest name the `kiseri_migration` table holds (`varchar(255)`).
const MAX_NAME_LENGTH: usize = 255;

#[derive(Clone)]
pub(crate) enum Kind {
    Sql {
        up: Vec<String>,
        down: Vec<String>,
    },
    Rust {
        up: MigrationFn,
        down: Option<MigrationFn>,
    },
    /// The file name or the SQL did not parse; the Migrator returns the error before it runs
    /// anything.
    Invalid(MigrationError),
}

/// One migration: a name and a version that fix its place in the order, a checksum of its text,
/// and what it runs.
///
/// A migration file is `<version>_<name>.sql` or `.rs`. The version is the digits before the first
/// `_`, an integer of at least 1, and migrations run in the numeric order of their versions, so
/// `00000002_…` (the sequential form) comes before `00000010_…`. A set uses sequence numbers or
/// `20261213120000_…`-style timestamps, never both. The name is
/// the file name without its extension, and it is what the `kiseri_migration` table records.
///
/// Two sources make migrations: [`read_sql_dir`](super::read_sql_dir) reads SQL files at run time,
/// and `kiseri::migrations!` embeds both kinds at compile time. [`Migration::sql`] and
/// [`Migration::rust`] build one from text and functions you hold. Like the builders, they never
/// fail: a bad file name or SQL file is kept and returned by the [`Migrator`](super::Migrator)
/// before it runs anything.
///
/// ```
/// use kiseri::migration::Migration;
///
/// let migration = Migration::sql(
///     "00000001_create_wizard_table.sql",
///     "-- +kiseri-up\n\
///      create table wizard (id integer primary key, first_name text not null);\n\
///      -- +kiseri-down\n\
///      drop table wizard;\n",
/// );
/// assert_eq!(migration.name(), "00000001_create_wizard_table");
/// assert_eq!(migration.version(), 1);
/// assert!(migration.has_down());
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct Migration {
    file: String,
    name: String,
    version: u64,
    checksum: String,
    transaction: bool,
    pub(crate) kind: Kind,
}

impl fmt::Debug for Migration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Migration")
            .field("file", &self.file)
            .field("version", &self.version)
            .field("checksum", &self.checksum)
            .field("transaction", &self.transaction)
            .finish_non_exhaustive()
    }
}

impl Migration {
    /// A SQL migration from the text of the file `file_name` (`00000001_create_wizard_table.sql`;
    /// the extension is optional). The checksum is the SHA-256 of `text`.
    ///
    /// The text follows the marker format: `-- +kiseri-up`, optionally `-- +kiseri-down`,
    /// `-- +kiseri-no-transaction` to run it outside a transaction (`create index concurrently`),
    /// and `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` around a statement that holds semicolons,
    /// such as a Postgres function. Outside such a block a statement ends at a line whose last
    /// word, before a `--` comment, ends with `;`.
    ///
    /// Since v0.1.0.
    pub fn sql(file_name: &str, text: &str) -> Self {
        let file = with_extension(file_name, "sql");
        let checksum = checksum(text);
        let parsed = parse_file_name(&file).and_then(|(name, version)| {
            parse_sql(&file, text).map(|parsed| {
                (
                    name,
                    version,
                    parsed.transaction,
                    Kind::Sql {
                        up: parsed.up,
                        down: parsed.down,
                    },
                )
            })
        });
        match parsed {
            Ok((name, version, transaction, kind)) => Self {
                file,
                name,
                version,
                checksum,
                transaction,
                kind,
            },
            Err(error) => Self::invalid(file, checksum, error),
        }
    }

    /// A Rust migration from the file `file_name` (`00000002_seed_houses.rs`; the extension is
    /// optional), the text of that file for its checksum, and its `up` function. Chain
    /// [`down`](Self::down) and [`transaction`](Self::transaction) for the rest.
    ///
    /// `kiseri::migrations!` builds these from a folder; call this directly for a migration
    /// that does not live in a file.
    ///
    /// ```
    /// use kiseri::migration::{Migration, MigrationFn};
    /// use kiseri::{QueryCreator, Result};
    ///
    /// fn up(db: &QueryCreator) -> kiseri::driver::BoxFuture<'_, Result<()>> {
    ///     Box::pin(async move {
    ///         db.schema().create_table("owl").add_column("id", "integer").execute().await
    ///     })
    /// }
    ///
    /// let migration = Migration::rust("00000002_create_owl_table.rs", "fn up(...) {}", up);
    /// assert_eq!(migration.version(), 2);
    /// assert!(!migration.has_down());
    /// ```
    ///
    /// Since v0.1.0.
    pub fn rust(file_name: &str, source: &str, up: MigrationFn) -> Self {
        let file = with_extension(file_name, "rs");
        let checksum = checksum(source);
        match parse_file_name(&file) {
            Ok((name, version)) => Self {
                file,
                name,
                version,
                checksum,
                transaction: true,
                kind: Kind::Rust { up, down: None },
            },
            Err(error) => Self::invalid(file, checksum, error),
        }
    }

    fn invalid(file: String, checksum: String, error: MigrationError) -> Self {
        // A name that does not parse still identifies the file in the error; its version is
        // never read because the Migrator stops at the error first.
        Self {
            name: file.clone(),
            file,
            version: 0,
            checksum,
            transaction: true,
            kind: Kind::Invalid(error),
        }
    }

    /// Sets the function that undoes this Rust migration. Without one the migration cannot be
    /// rolled back, and the Migrator refuses a rollback that reaches it.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn down(mut self, down: MigrationFn) -> Self {
        if let Kind::Rust { down: slot, .. } = &mut self.kind {
            *slot = Some(down);
        }
        self
    }

    /// Whether this Rust migration runs in a transaction (the default for a database that rolls
    /// back DDL). Pass `false` for a statement that cannot run inside one, such as
    /// `create index concurrently`. A SQL migration says so with `-- +kiseri-no-transaction`.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn transaction(mut self, enabled: bool) -> Self {
        if matches!(self.kind, Kind::Rust { .. }) {
            self.transaction = enabled;
        }
        self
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

    /// The version, the digits before the first `_` of the file name. `0` for a migration whose
    /// file name did not parse.
    ///
    /// Since v0.1.0.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The SHA-256 of the file text, as 64 lowercase hex digits.
    ///
    /// Since v0.1.0.
    pub fn checksum(&self) -> &str {
        &self.checksum
    }

    /// Whether the migration runs inside a transaction on a database that rolls back DDL.
    ///
    /// Since v0.1.0.
    pub fn uses_transaction(&self) -> bool {
        self.transaction
    }

    /// Whether the migration can be rolled back: it has a `-- +kiseri-down` section with statements, or a
    /// `down` function.
    ///
    /// Since v0.1.0.
    pub fn has_down(&self) -> bool {
        match &self.kind {
            Kind::Sql { down, .. } => !down.is_empty(),
            Kind::Rust { down, .. } => down.is_some(),
            Kind::Invalid(_) => false,
        }
    }

    /// Why the file name or the SQL did not parse.
    pub(crate) fn error(&self) -> Option<&MigrationError> {
        match &self.kind {
            Kind::Invalid(error) => Some(error),
            _ => None,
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

/// The SHA-256 of `text` as lowercase hex.
pub(crate) fn checksum(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Splits `00000001_create_wizard_table.sql` into its name (without the extension) and its version.
pub(crate) fn parse_file_name(file: &str) -> std::result::Result<(String, u64), MigrationError> {
    let invalid = |message: &str| MigrationError::InvalidName {
        file: file.to_owned(),
        message: message.to_owned(),
    };
    let name = file
        .strip_suffix(".sql")
        .or_else(|| file.strip_suffix(".rs"))
        .unwrap_or(file);
    let Some((digits, rest)) = name.split_once('_') else {
        return Err(invalid("expected `<version>_<name>`, with a `_` after the version"));
    };
    if rest.is_empty() {
        return Err(invalid("the name after the version is empty"));
    }
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid("the version before the first `_` must be digits"));
    }
    let version = digits
        .parse::<u64>()
        .ok()
        .filter(|version| (1..=i64::MAX as u64).contains(version))
        .ok_or_else(|| invalid("the version must be an integer of at least 1"))?;
    if name.len() > MAX_NAME_LENGTH {
        return Err(invalid("the name is longer than 255 bytes"));
    }
    Ok((name.to_owned(), version))
}

/// Puts migrations in version order and rejects two with the same version, naming both files, and a
/// set that mixes sequence numbers with timestamps.
/// A migration whose file did not parse is returned as its error first.
pub(crate) fn sort_and_check(mut migrations: Vec<Migration>) -> std::result::Result<Vec<Migration>, MigrationError> {
    if let Some(error) = migrations.iter().find_map(Migration::error) {
        return Err(error.clone());
    }
    migrations.sort_by(|a, b| a.version.cmp(&b.version).then_with(|| a.file.cmp(&b.file)));
    if let Some(pair) = migrations.windows(2).find(|pair| pair[0].version == pair[1].version) {
        return Err(MigrationError::DuplicateVersion {
            version: pair[0].version,
            first: pair[0].file.clone(),
            second: pair[1].file.clone(),
        });
    }
    let first_timestamp = migrations.iter().find(|migration| migration.version >= TIMESTAMP_FLOOR);
    let first_sequential = migrations.iter().find(|migration| migration.version < TIMESTAMP_FLOOR);
    if let (Some(timestamp), Some(sequential)) = (first_timestamp, first_sequential) {
        return Err(MigrationError::InvalidName {
            file: timestamp.file.clone(),
            message: mixed_versions_message(&sequential.file),
        });
    }
    Ok(migrations)
}

/// The first version written as a UTC `YYYYMMDDHHMMSS` timestamp (14 digits), told apart from a
/// sequence number by size.
const TIMESTAMP_FLOOR: u64 = 10_000_000_000_000;

/// The message of the error for a set that mixes the two version forms. One ordering rule per set:
/// a timestamp file made on a branch cannot then sort around the sequence.
fn mixed_versions_message(sequential_file: &str) -> String {
    format!(
        "a migration set uses sequence numbers or timestamps, not both (`{sequential_file}` is a sequence number); \
         rename one kind, or run `kiseri migration:fix` to renumber the timestamp files into the sequence"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQL: &str = "-- +kiseri-up\nselect 1;\n";

    fn names(migrations: &[Migration]) -> Vec<&str> {
        migrations.iter().map(Migration::name).collect()
    }

    #[test]
    fn file_names_parse_to_a_name_and_a_version() {
        assert_eq!(
            parse_file_name("00000001_create_wizard_table.sql").unwrap(),
            ("00000001_create_wizard_table".to_owned(), 1)
        );
        assert_eq!(
            parse_file_name("20261213120000_add_owl.rs").unwrap(),
            ("20261213120000_add_owl".to_owned(), 20261213120000)
        );
        assert_eq!(parse_file_name("7_a_b_c.sql").unwrap().1, 7);
    }

    #[test]
    fn bad_file_names_are_invalid() {
        for file in [
            "create_wizard.sql",
            "00000001.sql",
            "00000001_.sql",
            "_create.sql",
            "00000000_create.sql",
            "1a_create.sql",
            "99999999999999999999999_create.sql",
            "-1_create.sql",
        ] {
            assert!(
                matches!(parse_file_name(file), Err(MigrationError::InvalidName { .. })),
                "{file} should be invalid"
            );
        }
    }

    #[test]
    fn a_set_in_either_version_form_passes() {
        let sequential = sort_and_check(vec![
            Migration::sql("00000010_add_house.sql", SQL),
            Migration::sql("00000002_add_wizard.sql", SQL),
        ])
        .unwrap();
        assert_eq!(names(&sequential), ["00000002_add_wizard", "00000010_add_house"]);
        let stamped = sort_and_check(vec![
            Migration::sql("20261214090000_add_wand.sql", SQL),
            Migration::sql("20261213120000_add_owl.sql", SQL),
        ])
        .unwrap();
        assert_eq!(names(&stamped), ["20261213120000_add_owl", "20261214090000_add_wand"]);
    }

    #[test]
    fn a_mix_of_sequence_numbers_and_timestamps_is_rejected() {
        let error = sort_and_check(vec![
            Migration::sql("20261214090000_add_wand.sql", SQL),
            Migration::sql("20261213120000_add_owl.sql", SQL),
            Migration::sql("00000001_create_wizard.sql", SQL),
        ])
        .unwrap_err();
        let MigrationError::InvalidName { file, message } = &error else {
            panic!("expected InvalidName, got {error:?}");
        };
        assert_eq!(file, "20261213120000_add_owl.sql");
        assert!(
            message.contains("00000001_create_wizard.sql") && message.contains("migration:fix"),
            "{message}"
        );
    }

    #[test]
    fn a_six_digit_version_still_parses_and_sorts_with_eight_digit_versions() {
        let migrations = sort_and_check(vec![
            Migration::sql("00000003_add_wand.sql", SQL),
            Migration::sql("000002_add_house.sql", SQL),
            Migration::sql("00000001_create_wizard.sql", SQL),
        ])
        .unwrap();
        assert_eq!(
            names(&migrations),
            ["00000001_create_wizard", "000002_add_house", "00000003_add_wand"]
        );
    }

    #[test]
    fn a_duplicate_version_names_both_files() {
        let error = sort_and_check(vec![
            Migration::sql("00000001_create_wizard.sql", SQL),
            Migration::sql("1_create_house.sql", SQL),
        ])
        .unwrap_err();
        assert!(matches!(
            &error,
            MigrationError::DuplicateVersion { version: 1, first, second }
                if first == "00000001_create_wizard.sql" && second == "1_create_house.sql"
        ));
        assert!(error.to_string().contains("00000001_create_wizard.sql"));
        assert!(error.to_string().contains("1_create_house.sql"));
    }

    #[test]
    fn a_sql_and_a_rust_file_with_one_version_are_duplicates() {
        fn up(_: &QueryCreator) -> BoxFuture<'_, Result<()>> {
            Box::pin(async { Ok(()) })
        }
        let error = sort_and_check(vec![
            Migration::sql("00000003_a.sql", SQL),
            Migration::rust("00000003_b.rs", "", up),
        ])
        .unwrap_err();
        assert!(matches!(error, MigrationError::DuplicateVersion { version: 3, .. }));
    }

    #[test]
    fn an_invalid_migration_surfaces_its_error() {
        let error = sort_and_check(vec![
            Migration::sql("00000001_ok.sql", SQL),
            Migration::sql("00000002_broken.sql", "select 1;"),
        ])
        .unwrap_err();
        assert!(matches!(error, MigrationError::Parse { file, line: 1, .. } if file == "00000002_broken.sql"));
        let error = sort_and_check(vec![Migration::sql("wizard.sql", SQL)]).unwrap_err();
        assert!(matches!(error, MigrationError::InvalidName { file, .. } if file == "wizard.sql"));
    }

    #[test]
    fn the_checksum_is_the_sha256_of_the_text() {
        // sha256("abc"), the FIPS 180-4 test vector.
        assert_eq!(
            checksum("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let migration = Migration::sql("00000001_a.sql", SQL);
        assert_eq!(migration.checksum(), checksum(SQL));
        assert_eq!(migration.checksum().len(), 64);
    }

    #[test]
    fn an_edit_changes_the_checksum() {
        let a = Migration::sql("00000001_a.sql", "-- +kiseri-up\nselect 1;\n");
        let b = Migration::sql("00000001_a.sql", "-- +kiseri-up\nselect 2;\n");
        assert_ne!(a.checksum(), b.checksum());
    }

    #[test]
    fn the_extension_is_optional() {
        let migration = Migration::sql("00000001_a", SQL);
        assert_eq!((migration.name(), migration.file()), ("00000001_a", "00000001_a.sql"));
    }

    #[test]
    fn markers_set_the_transaction_flag_and_down() {
        let plain = Migration::sql("00000001_a.sql", SQL);
        assert!(plain.uses_transaction() && !plain.has_down());
        let concurrent = Migration::sql(
            "00000002_b.sql",
            "-- +kiseri-no-transaction\n-- +kiseri-up\nselect 1;\n-- +kiseri-down\nselect 2;\n",
        );
        assert!(!concurrent.uses_transaction() && concurrent.has_down());
    }
}
