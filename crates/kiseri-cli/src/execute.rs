use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use clap::CommandFactory;

use crate::cli::{Cli, Command, DatabaseCommand, MigrationCommand, SeedCommand};
use crate::config::TEMPLATE;
use crate::context::Context;
use crate::error::CliError;

/// Runs one command against `context`, printing its result to stdout.
///
/// Since v0.1.0.
pub async fn execute(command: &Command, context: &Context) -> Result<(), CliError> {
    match command {
        Command::Init => init(context.working_dir()),
        Command::Completions { shell } => {
            clap_complete::generate(*shell, &mut Cli::command(), "kiseri", &mut io::stdout());
            Ok(())
        }
        Command::Migration(command) => Err(CliError::NotImplemented(migration_name(command))),
        Command::Seed(command) => Err(CliError::NotImplemented(seed_name(command))),
        Command::Database(command) => Err(CliError::NotImplemented(database_name(command))),
        Command::Sql { .. } => Err(CliError::NotImplemented("sql")),
    }
}

fn migration_name(command: &MigrationCommand) -> &'static str {
    match command {
        MigrationCommand::Create { .. } => "migration:create",
        MigrationCommand::Run { .. } => "migration:run",
        MigrationCommand::Rollback { .. } => "migration:rollback",
        MigrationCommand::Reset { .. } => "migration:reset",
        MigrationCommand::Fresh { .. } => "migration:fresh",
        MigrationCommand::Status => "migration:status",
        MigrationCommand::Fix => "migration:fix",
    }
}

fn seed_name(command: &SeedCommand) -> &'static str {
    match command {
        SeedCommand::Create { .. } => "seed:create",
        SeedCommand::Run { .. } => "seed:run",
    }
}

fn database_name(command: &DatabaseCommand) -> &'static str {
    match command {
        DatabaseCommand::Create => "database:create",
        DatabaseCommand::Drop { .. } => "database:drop",
        DatabaseCommand::Reset { .. } => "database:reset",
    }
}

/// Writes `kiseri.toml` and `migrations/` into `dir`. It creates the config with `create_new`, so
/// an existing file (even one made a moment ago) is never overwritten, and touches nothing else
/// when that fails.
fn init(dir: &Path) -> Result<(), CliError> {
    let config = dir.join("kiseri.toml");
    let mut file = match OpenOptions::new().write(true).create_new(true).open(&config) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(CliError::Exists(config)),
        Err(error) => return Err(CliError::io(format!("cannot create {}", config.display()), error)),
    };
    file.write_all(TEMPLATE.as_bytes())
        .map_err(|error| CliError::io(format!("cannot write {}", config.display()), error))?;
    println!("created {}", config.display());

    let migrations = dir.join("migrations");
    let existed = migrations.is_dir();
    fs::create_dir_all(&migrations)
        .map_err(|error| CliError::io(format!("cannot create {}", migrations.display()), error))?;
    if !existed {
        println!("created {}", migrations.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kiseri-cli-init-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn init_writes_the_config_and_the_folder() {
        let dir = scratch("fresh");
        init(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("kiseri.toml")).unwrap(), TEMPLATE);
        assert!(dir.join("migrations").is_dir());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn init_refuses_to_overwrite_and_leaves_the_file_and_folders_alone() {
        let dir = scratch("again");
        fs::write(dir.join("kiseri.toml"), "# Hermione's own settings\n").unwrap();
        let error = init(&dir).unwrap_err();
        assert!(matches!(error, CliError::Exists(ref path) if path.ends_with("kiseri.toml")));
        assert_eq!(
            fs::read_to_string(dir.join("kiseri.toml")).unwrap(),
            "# Hermione's own settings\n"
        );
        assert!(!dir.join("migrations").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn init_keeps_an_existing_migrations_folder() {
        let dir = scratch("existing");
        fs::create_dir_all(dir.join("migrations")).unwrap();
        fs::write(dir.join("migrations/000001_create_wizard_table.sql"), "-- +kiseri Up\n").unwrap();
        init(&dir).unwrap();
        assert!(dir.join("migrations/000001_create_wizard_table.sql").is_file());
        fs::remove_dir_all(dir).unwrap();
    }
}
