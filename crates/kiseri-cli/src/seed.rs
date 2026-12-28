//! The `seed:` commands. A seed is a `.sql` file of statements or, in a binary that embeds them,
//! a Rust function; each runs in a transaction of its own (ClickHouse has none), the files run in name
//! order, and nothing records that they ran, so a seed is written to be safe to run again.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;

use kiseri::Error;
use kiseri::migration::{MigrationError, Seed};

use crate::cli::SeedCommand;
use crate::context::Context;
use crate::error::CliError;
use crate::migration::Source;
use crate::migration::create::{validate_name, write_new};
use crate::session::{Engine, Session};

const TEMPLATE: &str = "-- Statements run in one transaction (ClickHouse has none), in file name order, every time `kiseri seed:run` runs.\n-- Write them to be safe to run again.\n";

const RUST_TEMPLATE: &str = "// Runs in one transaction (ClickHouse has none), in file name order, every time `kiseri seed:run` runs.\n// Write it to be safe to run again.\n\nuse kiseri::{QueryCreator, Result};\n\npub async fn seed(db: &QueryCreator) -> Result<()> {\n    let _ = db;\n    Ok(())\n}\n";

pub(crate) async fn execute(command: &SeedCommand, context: &Context, source: &Source) -> Result<(), CliError> {
    match command {
        SeedCommand::Create { name, rust } => create(context, name, *rust),
        SeedCommand::Run { only } => {
            let seeds = load(context, source, only.as_deref())?;
            apply(&context.open().await?, &seeds).await
        }
    }
}

fn create(context: &Context, name: &str, rust: bool) -> Result<(), CliError> {
    validate_name(name, "seed", "sort_houses")?;
    let dir = context.seeds_dir();
    fs::create_dir_all(dir).map_err(|error| CliError::io(format!("cannot create {}", dir.display()), error))?;
    let (extension, template) = if rust { ("rs", RUST_TEMPLATE) } else { ("sql", TEMPLATE) };
    let path = dir.join(format!("{name}.{extension}"));
    write_new(&path, template)?;
    let _ = writeln!(io::stdout(), "created {}", path.display());
    Ok(())
}

/// Reads the seeds to run, in name order, or only the one named `only`. A binary that embedded
/// its seeds (`Source::Embedded`) gets that list; otherwise the `.sql` files of the seeds folder
/// are read. Nothing touches the database, so a seed that does not parse stops the command before
/// the first one runs.
pub(crate) fn load(context: &Context, source: &Source, only: Option<&str>) -> Result<Vec<Seed>, CliError> {
    let dir = context.seeds_dir();
    let mut seeds = match source {
        Source::Folder => read_dir(dir)?,
        Source::Embedded { seeds, .. } => seeds.clone(),
    };
    seeds.sort_by(|a, b| a.file().cmp(b.file()));
    if let Some(wanted) = only {
        let wanted = wanted
            .strip_suffix(".sql")
            .or_else(|| wanted.strip_suffix(".rs"))
            .unwrap_or(wanted);
        seeds.retain(|seed| seed.name() == wanted);
        if seeds.is_empty() {
            return Err(CliError::Invalid(format!("no seed named `{wanted}` in {}", dir.display())));
        }
    }
    for seed in &seeds {
        seed.validate().map_err(|error| invalid(error, dir))?;
    }
    Ok(seeds)
}

/// Reads the `.sql` files of `dir`. A Rust file is an error, even when `--only` names another
/// seed: the `kiseri` binary cannot load code, so Rust seeds reach a command through the
/// runner's binary, which embeds them.
fn read_dir(dir: &Path) -> Result<Vec<Seed>, CliError> {
    let read = |error| CliError::io(format!("cannot read the seeds folder {}", dir.display()), error);
    refuse_symlink(dir)?;
    let mut seeds = Vec::new();
    for entry in fs::read_dir(dir).map_err(read)? {
        let path = entry.map_err(read)?.path();
        refuse_symlink(&path)?;
        let Some(file) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if file.starts_with('.') || !path.is_file() {
            continue;
        }
        if file.ends_with(".rs") {
            return Err(CliError::Invalid(format!(
                "{}: a Rust seed cannot be read at run time; embed the folder with `kiseri::seeds!` and run it through `kiseri_cli::run`",
                path.display()
            )));
        }
        if file.ends_with(".sql") {
            let text = fs::read_to_string(&path)
                .map_err(|error| CliError::io(format!("cannot read {}", path.display()), error))?;
            seeds.push(Seed::sql(file, &text));
        }
    }
    Ok(seeds)
}

fn refuse_symlink(path: &Path) -> Result<(), CliError> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(CliError::Invalid(format!(
            "`{}` is a symlink; seed folders and files must be real paths",
            path.display()
        )));
    }
    Ok(())
}

/// A seed's own error as the CLI prints it: a parse error names the file in the seeds folder and
/// the line.
fn invalid(error: Error, dir: &Path) -> CliError {
    match error {
        Error::Migration(ref inner) => match &**inner {
            MigrationError::Parse { file, line, message } => {
                CliError::Invalid(format!("{}:{line}: {message}", dir.join(file).display()))
            }
            _ => CliError::Database(error),
        },
        _ => CliError::Database(error),
    }
}

/// Runs each seed in its own transaction, in order, and stops at the first failure with that seed
/// rolled back; the seeds before it stay. ClickHouse has no transaction to roll back, and the message
/// says so.
pub(crate) async fn apply(session: &Session, seeds: &[Seed]) -> Result<(), CliError> {
    if seeds.is_empty() {
        let _ = writeln!(io::stdout(), "no seeds to run");
        return Ok(());
    }
    for seed in seeds {
        let started = Instant::now();
        if let Err(error) = seed.run(&session.db).await {
            let outcome = match session.engine {
                Engine::Clickhouse => "not rolled back: the rows it wrote stay",
                _ => "rolled back",
            };
            let _ = writeln!(io::stderr(), "failed  {}  ({outcome})", seed.name());
            return Err(CliError::Database(error));
        }
        let _ = writeln!(io::stdout(), "seeded  {}  ({} ms)", seed.name(), started.elapsed().as_millis());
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
        let mut names: Vec<_> = seeds.iter().map(Seed::name).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn the_folder_gives_its_sql_files_and_leaves_other_files_alone() {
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
        assert_eq!(names(&read_dir(&dir).unwrap()), ["10_owls", "a_wizards", "b_houses"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_rust_file_is_an_error_that_says_how_to_embed_it() {
        let dir = folder("rust");
        fs::write(dir.join("a_houses.sql"), "select 1;\n").unwrap();
        fs::write(dir.join("b_wizards.rs"), "fn seed() {}\n").unwrap();
        let error = read_dir(&dir).err().unwrap().to_string();
        assert!(error.contains("b_wizards.rs") && error.contains("kiseri::seeds!"), "{error}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_seed_that_does_not_parse_names_its_file_and_line() {
        let dir = folder("parse");
        let seed = Seed::sql("a_houses.sql", "select 1;\nselect 2\n");
        let error = invalid(seed.validate().unwrap_err(), &dir).to_string();
        assert!(
            error.contains("kiseri-cli-seed-parse") && error.contains("a_houses.sql:2: unfinished statement"),
            "{error}"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_rust_template_is_the_fixture_that_seeds_accepts() {
        let fixture = include_str!("../tests/seed_template/a_sort_houses.rs");
        assert_eq!(RUST_TEMPLATE, fixture);
        let seeds = kiseri::seeds!("tests/seed_template");
        assert_eq!(names(&seeds), ["a_sort_houses"]);
        #[cfg(feature = "sqlite")]
        {
            use kiseri::Kiseri;
            use kiseri_sqlite::{SqliteDialect, SqliteDriver};
            let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory().unwrap()));
            let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
            runtime.block_on(seeds[0].run(&db)).unwrap();
        }
    }

    #[test]
    fn a_missing_folder_is_an_error_that_names_it() {
        let dir = std::env::temp_dir().join("kiseri-cli-seed-missing-folder");
        let error = read_dir(&dir).err().unwrap().to_string();
        assert!(error.contains("cannot read the seeds folder"), "{error}");
    }
}
