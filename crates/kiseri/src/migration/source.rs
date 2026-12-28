//! Reading migrations from a folder at run time.

use std::path::Path;
use std::sync::Arc;

use super::migration::sort_and_check;
use super::{Migration, MigrationError};
use crate::Result;

/// Reads the `.sql` files of `dir` as migrations, in version order. For a binary that reads its
/// migrations at run time, such as the `kiseri` CLI.
///
/// Other files (a README, `.gitkeep`) and sub-folders are ignored. An `.rs` file is an error:
/// a Rust binary cannot load code at run time, so a folder with Rust migrations is embedded with
/// `kiseri::migrations!` instead. A file name that is not `<version>_<name>.sql`, a SQL file
/// that does not follow the marker format, and two files with one version are errors that name
/// the file. A symlink folder or file is an error.
///
/// ```no_run
/// use kiseri::migration::read_sql_dir;
///
/// let migrations = read_sql_dir("migrations")?;
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
pub fn read_sql_dir(dir: impl AsRef<Path>) -> Result<Vec<Migration>> {
    let dir = dir.as_ref();
    let io = |path: &Path, source: std::io::Error| MigrationError::Io {
        path: path.display().to_string(),
        source: Arc::new(source),
    };
    refuse_symlink(dir)?;
    let mut migrations = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|error| io(dir, error))? {
        let path = entry.map_err(|error| io(dir, error))?.path();
        refuse_symlink(&path)?;
        if !path.is_file() {
            continue;
        }
        let Some(file) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if file.ends_with(".rs") {
            return Err(MigrationError::InvalidName {
                file: file.to_owned(),
                message: String::from(
                    "a Rust migration cannot be read at run time; embed the folder with `kiseri::migrations!`",
                ),
            }
            .into());
        }
        if !file.ends_with(".sql") {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|error| io(&path, error))?;
        migrations.push(Migration::sql(file, &text));
    }
    Ok(sort_and_check(migrations)?)
}

fn refuse_symlink(path: &Path) -> Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(MigrationError::Symlink {
            path: path.display().to_string(),
        }
        .into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::Error;

    /// A folder under the system temp dir, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("kiseri-read-sql-dir-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str, text: &str) {
            fs::write(self.0.join(name), text).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const SQL: &str = "-- +kiseri-up\nselect 1;\n";

    fn migration_error(result: Result<Vec<Migration>>) -> MigrationError {
        match result {
            Err(Error::Migration(error)) => (*error).clone(),
            other => panic!("expected a migration error, got {other:?}"),
        }
    }

    #[test]
    fn reads_sql_files_in_version_order_and_skips_the_rest() {
        let dir = Scratch::new("order");
        dir.file("00000010_add_owl.sql", SQL);
        dir.file("00000002_add_house.sql", SQL);
        dir.file("00000001_create_wizard_table.sql", SQL);
        dir.file("README.md", "Hogwarts migrations");
        fs::create_dir(dir.0.join("archive")).unwrap();
        let migrations = read_sql_dir(&dir.0).unwrap();
        let names: Vec<_> = migrations.iter().map(Migration::name).collect();
        assert_eq!(
            names,
            ["00000001_create_wizard_table", "00000002_add_house", "00000010_add_owl"]
        );
    }

    #[test]
    fn a_duplicate_version_names_both_files() {
        let dir = Scratch::new("duplicate");
        dir.file("00000001_create_wizard.sql", SQL);
        dir.file("00000001_create_house.sql", SQL);
        let error = migration_error(read_sql_dir(&dir.0));
        assert!(matches!(&error, MigrationError::DuplicateVersion { version: 1, first, second }
            if first == "00000001_create_house.sql" && second == "00000001_create_wizard.sql"));
    }

    #[test]
    fn a_bad_file_name_is_an_error() {
        let dir = Scratch::new("bad-name");
        dir.file("create_wizard.sql", SQL);
        assert!(matches!(
            migration_error(read_sql_dir(&dir.0)),
            MigrationError::InvalidName { file, .. } if file == "create_wizard.sql"
        ));
    }

    #[test]
    fn a_file_without_up_is_a_parse_error_naming_the_file() {
        let dir = Scratch::new("no-up");
        dir.file("00000001_create_wizard.sql", "create table wizard (id integer);\n");
        assert!(matches!(
            migration_error(read_sql_dir(&dir.0)),
            MigrationError::Parse { file, .. } if file == "00000001_create_wizard.sql"
        ));
    }

    #[test]
    fn a_rust_file_points_at_the_macro() {
        let dir = Scratch::new("rust-file");
        dir.file("00000001_create_wizard.sql", SQL);
        dir.file("00000002_seed_houses.rs", "pub async fn up() {}");
        let error = migration_error(read_sql_dir(&dir.0));
        assert!(matches!(&error, MigrationError::InvalidName { file, message }
            if file == "00000002_seed_houses.rs" && message.contains("kiseri::migrations!")));
    }

    #[test]
    fn a_missing_folder_is_an_io_error() {
        let dir = Scratch::new("missing");
        let missing = dir.0.join("nowhere");
        assert!(matches!(
            migration_error(read_sql_dir(&missing)),
            MigrationError::Io { path, .. } if path.ends_with("nowhere")
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_folder_is_an_error() {
        let dir = Scratch::new("symlink-folder");
        let target = Scratch::new("symlink-folder-target");
        target.file("00000001_create_wizard_table.sql", SQL);
        let link = dir.0.join("migrations");
        std::os::unix::fs::symlink(&target.0, &link).unwrap();
        assert!(matches!(
            migration_error(read_sql_dir(&link)),
            MigrationError::Symlink { path } if path.ends_with("migrations")
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_file_is_an_error() {
        let dir = Scratch::new("symlink-file");
        dir.file("00000001_create_wizard_table.sql", SQL);
        let target = Scratch::new("symlink-file-target");
        target.file("00000002_add_house.sql", SQL);
        std::os::unix::fs::symlink(target.0.join("00000002_add_house.sql"), dir.0.join("00000002_add_house.sql"))
            .unwrap();
        assert!(matches!(
            migration_error(read_sql_dir(&dir.0)),
            MigrationError::Symlink { path } if path.ends_with("00000002_add_house.sql")
        ));
    }
}
