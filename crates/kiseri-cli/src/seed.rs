//! The `seed:` commands. A seed is a `.sql` file of statements that run in one transaction; the
//! files run in name order and nothing records that they ran, so a seed is written to be safe to
//! run again.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;

use kiseri::migration::{MigrationError, split_statements};
use kiseri::operation_node::RootNode;

use crate::cli::SeedCommand;
use crate::context::Context;
use crate::error::CliError;
use crate::migration::create::{validate_name, write_new};
use crate::session::{Session, user_sql};

const TEMPLATE: &str = "-- Statements run in one transaction, in file name order, every time `kiseri seed:run` runs.\n-- Write them to be safe to run again.\n";

/// One seed file read and split: its name (the file name without `.sql`) and its statements.
pub(crate) struct Seed {
    name: String,
    statements: Vec<RootNode>,
}

pub(crate) async fn execute(command: &SeedCommand, context: &Context) -> Result<(), CliError> {
    match command {
        SeedCommand::Create { name } => create(context, name),
        SeedCommand::Run { only } => {
            let seeds = load(context.seeds_dir(), only.as_deref())?;
            apply(&context.open()?, &seeds).await
        }
    }
}

fn create(context: &Context, name: &str) -> Result<(), CliError> {
    validate_name(name, "seed", "sort_houses")?;
    let dir = context.seeds_dir();
    fs::create_dir_all(dir).map_err(|error| CliError::io(format!("cannot create {}", dir.display()), error))?;
    let path = dir.join(format!("{name}.sql"));
    write_new(&path, TEMPLATE)?;
    let _ = writeln!(io::stdout(), "created {}", path.display());
    Ok(())
}

/// Reads every seed of `dir` in name order, or only the one named `only`, and splits each into
/// statements. Nothing touches the database, so a seed that does not parse stops the command
/// before the first one runs. A Rust file is an error, even when `only` names another seed.
pub(crate) fn load(dir: &Path, only: Option<&str>) -> Result<Vec<Seed>, CliError> {
    let read = |error| CliError::io(format!("cannot read the seeds folder {}", dir.display()), error);
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).map_err(read)? {
        let path = entry.map_err(read)?.path();
        let Some(file) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if file.starts_with('.') || !path.is_file() {
            continue;
        }
        if file.ends_with(".rs") {
            return Err(CliError::Invalid(format!(
                "{}: Rust seeds are not supported; write the seed as a .sql file",
                path.display()
            )));
        }
        if let Some(name) = file.strip_suffix(".sql") {
            files.push((name.to_owned(), path.clone()));
        }
    }
    files.sort();
    if let Some(wanted) = only {
        let wanted = wanted.strip_suffix(".sql").unwrap_or(wanted);
        files.retain(|(name, _)| name == wanted);
        if files.is_empty() {
            return Err(CliError::Invalid(format!("no seed named `{wanted}` in {}", dir.display())));
        }
    }
    files
        .into_iter()
        .map(|(name, path)| {
            let text = fs::read_to_string(&path)
                .map_err(|error| CliError::io(format!("cannot read {}", path.display()), error))?;
            let statements = split_statements(&text).map_err(|error| match error {
                MigrationError::Parse { line, message, .. } => {
                    CliError::Invalid(format!("{}:{line}: {message}", path.display()))
                }
                other => CliError::Database(other.into()),
            })?;
            Ok(Seed {
                name,
                statements: statements.iter().map(|statement| user_sql(statement)).collect(),
            })
        })
        .collect()
}

/// Runs each seed in its own transaction, in order, and stops at the first failure with that seed
/// rolled back; the seeds before it stay.
pub(crate) async fn apply(session: &Session, seeds: &[Seed]) -> Result<(), CliError> {
    if seeds.is_empty() {
        let _ = writeln!(io::stdout(), "no seeds to run");
        return Ok(());
    }
    for seed in seeds {
        let started = Instant::now();
        if let Err(error) = session.run_in_transaction(&seed.statements).await {
            let _ = writeln!(io::stderr(), "failed  {}  (rolled back)", seed.name);
            return Err(error);
        }
        let _ = writeln!(io::stdout(), "seeded  {}  ({} ms)", seed.name, started.elapsed().as_millis());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kiseri-cli-seed-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(seeds: &[Seed]) -> Vec<&str> {
        seeds.iter().map(|seed| seed.name.as_str()).collect()
    }

    #[test]
    fn seeds_load_in_name_order_and_other_files_are_left_alone() {
        let dir = folder("order");
        for file in [
            "b_houses.sql",
            "a_wizards.sql",
            "10_owls.sql",
            "README.md",
            ".hidden.sql",
        ] {
            fs::write(dir.join(file), "select 1;\n").unwrap();
        }
        fs::create_dir(dir.join("nested.sql")).unwrap();
        assert_eq!(names(&load(&dir, None).unwrap()), ["10_owls", "a_wizards", "b_houses"]);
        assert_eq!(names(&load(&dir, Some("a_wizards")).unwrap()), ["a_wizards"]);
        assert_eq!(names(&load(&dir, Some("a_wizards.sql")).unwrap()), ["a_wizards"]);
        let missing = load(&dir, Some("quidditch")).err().unwrap();
        assert!(missing.to_string().contains("no seed named `quidditch`"), "{missing}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_rust_file_is_an_error_that_names_the_limit() {
        let dir = folder("rust");
        fs::write(dir.join("a_houses.sql"), "select 1;\n").unwrap();
        fs::write(dir.join("b_wizards.rs"), "fn seed() {}\n").unwrap();
        for only in [None, Some("a_houses")] {
            let error = load(&dir, only).err().unwrap().to_string();
            assert!(
                error.contains("b_wizards.rs") && error.contains("Rust seeds are not supported"),
                "{error}"
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_seed_that_does_not_parse_names_its_file_and_line() {
        let dir = folder("parse");
        fs::write(dir.join("a_houses.sql"), "select 1;\nselect 2\n").unwrap();
        let error = load(&dir, None).err().unwrap().to_string();
        assert!(error.contains("a_houses.sql:2: unfinished statement"), "{error}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_folder_is_an_error_that_names_it() {
        let dir = std::env::temp_dir().join("kiseri-cli-seed-missing-folder");
        let error = load(&dir, None).err().unwrap().to_string();
        assert!(error.contains("cannot read the seeds folder"), "{error}");
    }
}
