//! `migration:fix`: timestamp-versioned files renumbered into the sequence.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use kiseri::migration::Migrator;

use super::files::{self, MigrationFile};
use crate::context::Context;
use crate::error::CliError;
use crate::url::Target;

pub(crate) async fn fix(context: &Context) -> Result<(), CliError> {
    let dir = context.migrations_dir();
    let renames = plan(dir)?;
    if renames.is_empty() {
        let _ = writeln!(io::stdout(), "nothing to fix: no migration has a timestamp version");
        return Ok(());
    }
    // Read the migration table first: afterwards the folder no longer holds the old names.
    let recorded = recorded_names(context).await;
    for rename in &renames {
        fs::rename(dir.join(&rename.from), dir.join(&rename.to))
            .map_err(|error| CliError::io(format!("cannot rename {}", rename.from), error))?;
        let _ = writeln!(io::stdout(), "renamed  {}  ->  {}", rename.from, rename.to);
    }
    match recorded {
        Ok(names) => {
            for rename in renames.iter().filter(|rename| names.contains(&rename.old_name)) {
                eprintln!(
                    "warning: {} already ran under its old name; rename its row in {} (name and version) to {}, or the next run reports it missing",
                    rename.old_name,
                    context.migration_table(),
                    rename.new_name
                );
            }
        }
        Err(reason) => eprintln!(
            "warning: could not check the migration table, so renamed migrations that already ran are not flagged: {reason}"
        ),
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct Rename {
    from: String,
    to: String,
    old_name: String,
    new_name: String,
}

/// Every timestamp file mapped to the next free sequence numbers, in timestamp order. Fails
/// before anything is renamed when a target file exists.
fn plan(dir: &Path) -> Result<Vec<Rename>, CliError> {
    let files = files::list(dir)?;
    let next = files::next_sequence(&files);
    let stamped: Vec<&MigrationFile> = files.iter().filter(|file| file.is_timestamp()).collect();
    let renames: Vec<Rename> = (next..)
        .zip(stamped)
        .map(|(version, file)| {
            let to = format!("{version:08}_{}", file.rest);
            Rename {
                from: file.file.clone(),
                old_name: file.name().to_owned(),
                new_name: to
                    .strip_suffix(".sql")
                    .or_else(|| to.strip_suffix(".rs"))
                    .unwrap_or(&to)
                    .to_owned(),
                to,
            }
        })
        .collect();
    match renames.iter().find(|rename| dir.join(&rename.to).exists()) {
        Some(rename) => Err(CliError::Exists(dir.join(&rename.to))),
        None => Ok(renames),
    }
}

/// The names the migration table records, or why they could not be read. It reads only, never
/// creates a SQLite file, and never fails the command: the rename is the command's work.
async fn recorded_names(context: &Context) -> Result<Vec<String>, String> {
    match context.target() {
        Ok(Target::SqliteMemory | Target::TursoMemory | Target::DuckdbMemory) => return Ok(Vec::new()),
        Ok(Target::SqliteFile(path) | Target::TursoFile(path) | Target::DuckdbFile(path)) if !path.exists() => {
            return Ok(Vec::new());
        }
        Err(_) => return Ok(Vec::new()),
        Ok(_) => {}
    }
    let db = context.connect().await.map_err(|error| error.to_string())?;
    // With no migrations to compare, every recorded row comes back as a missing file.
    let rows = Migrator::new(&db, [])
        .table(context.migration_table())
        .status()
        .await
        .map_err(|error| error.to_string())?;
    Ok(rows.into_iter().map(|row| row.name).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kiseri-cli-fix-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for file in files {
            fs::write(dir.join(file), "-- +kiseri-up\n").unwrap();
        }
        dir
    }

    #[test]
    fn timestamps_follow_the_highest_sequence_in_timestamp_order() {
        let dir = folder(
            "order",
            &[
                "00000001_create_wizard_table.sql",
                "00000002_create_house_table.sql",
                "20261214090000_add_wand.sql",
                "20261213120000_add_owl.rs",
                "notes.txt",
            ],
        );
        let renames = plan(&dir).unwrap();
        let pairs: Vec<(&str, &str)> = renames.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
        assert_eq!(
            pairs,
            [
                ("20261213120000_add_owl.rs", "00000003_add_owl.rs"),
                ("20261214090000_add_wand.sql", "00000004_add_wand.sql"),
            ]
        );
        assert_eq!(renames[0].old_name, "20261213120000_add_owl");
        assert_eq!(renames[0].new_name, "00000003_add_owl");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_of_timestamps_starts_the_sequence_at_one() {
        let dir = folder("start", &["20261213120000_add_owl.sql"]);
        assert_eq!(plan(&dir).unwrap()[0].to, "00000001_add_owl.sql");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nothing_to_fix_without_timestamps() {
        let dir = folder("none", &["00000001_create_wizard_table.sql"]);
        assert!(plan(&dir).unwrap().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
