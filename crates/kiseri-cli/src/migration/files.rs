//! The migration files of a folder, by version, for the commands that write or rename them.

use std::fs;
use std::path::Path;

use crate::error::CliError;

/// The smallest 14-digit version (`YYYYMMDDHHMMSS`): from here a version counts as a timestamp,
/// below it as a sequence number.
const TIMESTAMP_FLOOR: u64 = 10_000_000_000_000;

/// One `<version>_<name>.sql` or `.rs` file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MigrationFile {
    pub(crate) version: u64,
    /// The file name as it is on disk.
    pub(crate) file: String,
    /// The file name after the version and its `_`, extension included.
    pub(crate) rest: String,
}

impl MigrationFile {
    pub(crate) fn is_timestamp(&self) -> bool {
        self.version >= TIMESTAMP_FLOOR
    }

    /// The file name without its extension, as the migration table records it.
    pub(crate) fn name(&self) -> &str {
        self.file
            .strip_suffix(".sql")
            .or_else(|| self.file.strip_suffix(".rs"))
            .unwrap_or(&self.file)
    }
}

/// The migration files of `dir`, in version order. A file whose name has no numeric version is
/// left out; the migrator reports it when it runs.
pub(crate) fn list(dir: &Path) -> Result<Vec<MigrationFile>, CliError> {
    let read = |error| CliError::io(format!("cannot read {}", dir.display()), error);
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).map_err(read)? {
        let entry = entry.map_err(read)?;
        if !entry.path().is_file() {
            continue;
        }
        let Some(file) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !(file.ends_with(".sql") || file.ends_with(".rs")) {
            continue;
        }
        let Some((digits, rest)) = file.split_once('_') else {
            continue;
        };
        let Some(version) = digits
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| digits.parse::<u64>().ok())
            .flatten()
        else {
            continue;
        };
        let rest = rest.to_owned();
        files.push(MigrationFile { version, file, rest });
    }
    files.sort_by(|a, b| a.version.cmp(&b.version).then_with(|| a.file.cmp(&b.file)));
    Ok(files)
}

/// The next sequence number: one above the highest sequential version on disk, and `1` for an
/// empty folder. Timestamp versions do not count, and gaps are not filled.
pub(crate) fn next_sequence(files: &[MigrationFile]) -> u64 {
    files
        .iter()
        .filter(|file| !file.is_timestamp())
        .map(|file| file.version)
        .max()
        .map_or(1, |version| version + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(version: u64, rest: &str) -> MigrationFile {
        MigrationFile {
            version,
            file: format!("{version:08}_{rest}"),
            rest: rest.to_owned(),
        }
    }

    #[test]
    fn the_next_sequence_ignores_timestamps_and_keeps_gaps() {
        assert_eq!(next_sequence(&[]), 1);
        assert_eq!(next_sequence(&[file(1, "a.sql"), file(4, "b.sql")]), 5);
        assert_eq!(next_sequence(&[file(2, "a.sql"), file(20_261_213_120_000, "b.sql")]), 3);
        assert_eq!(next_sequence(&[file(20_261_213_120_000, "b.sql")]), 1);
    }

    #[test]
    fn a_name_loses_its_extension() {
        assert_eq!(file(2, "add_owl.rs").name(), "00000002_add_owl");
        assert_eq!(file(2, "add_owl.sql").name(), "00000002_add_owl");
    }
}
