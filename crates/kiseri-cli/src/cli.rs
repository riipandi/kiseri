use std::fmt;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;

use crate::url::mask_url;

/// The flags every command takes, so a user's own clap CLI can flatten them beside their commands
/// and hand them to [`Context::resolve`](crate::Context::resolve).
///
/// Since v0.1.0.
#[derive(Clone, Default, Args)]
pub struct GlobalArgs {
    /// Use this config file instead of the nearest `kiseri.toml` above the working directory
    #[arg(short = 'c', long, value_name = "FILE", global = true)]
    pub config: Option<PathBuf>,

    /// Run as if started in this directory
    #[arg(short = 'D', long, value_name = "DIR", global = true)]
    pub dir: Option<PathBuf>,

    /// Load this env file instead of the `.env` beside the config; its values win over the process environment
    #[arg(long, value_name = "FILE", global = true)]
    pub env_file: Option<PathBuf>,

    /// Connect to this database instead of `database_url` or `DATABASE_URL`
    #[arg(long, value_name = "URL", global = true)]
    pub database_url: Option<String>,
}

impl fmt::Debug for GlobalArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlobalArgs")
            .field("config", &self.config)
            .field("dir", &self.dir)
            .field("env_file", &self.env_file)
            .field("database_url", &self.database_url.as_deref().map(mask_url))
            .finish()
    }
}

/// The `kiseri` command line: the global flags and one [`Command`].
///
/// Since v0.1.0.
#[derive(Debug, Parser)]
#[command(name = "kiseri", version, about = "Migrations, seeds, and one-off queries for Kiseri", long_about = None)]
pub struct Cli {
    /// The global flags.
    #[command(flatten)]
    pub global: GlobalArgs,

    /// The command to run.
    #[command(subcommand)]
    pub command: Command,
}

/// Every command of the `kiseri` binary. The groups are separate enums so a user's own CLI can
/// `#[command(flatten)]` the ones it wants.
///
/// Since v0.1.0.
// The enum's doc comment is rustdoc only: clap would copy it into the about text of a CLI that
// flattens the enum.
#[derive(Debug, Subcommand)]
#[command(about = None, long_about = None)]
pub enum Command {
    /// Write a commented `kiseri.toml` and an empty `migrations/` folder here.
    ///
    /// Since v0.1.0.
    #[command(about = "Write kiseri.toml and create the migrations folder", long_about = None)]
    Init,

    /// The `migration:` commands.
    ///
    /// Since v0.1.0.
    #[command(flatten)]
    Migration(MigrationCommand),

    /// The `seed:` commands.
    ///
    /// Since v0.1.0.
    #[command(flatten)]
    Seed(SeedCommand),

    /// The `database:` commands.
    ///
    /// Since v0.1.0.
    #[command(flatten)]
    Database(DatabaseCommand),

    /// The `schema:` commands.
    ///
    /// Since v0.1.0.
    #[command(flatten)]
    Schema(SchemaCommand),

    /// Run one statement and print its rows or its affected row count.
    ///
    /// Since v0.1.0.
    #[command(about = "Run one SQL statement", long_about = None)]
    Sql {
        /// The statement to run
        query: String,
        /// Print the rows as one JSON array of objects
        #[arg(long)]
        json: bool,
    },

    /// Print a shell completion script to stdout.
    ///
    /// Since v0.1.0.
    #[command(about = "Print a shell completion script", long_about = None)]
    Completions {
        /// The shell to generate for
        shell: Shell,
    },
}

/// The `migration:` commands.
///
/// Since v0.1.0.
// The enum's doc comment is rustdoc only: clap would copy it into the about text of a CLI that
// flattens the enum.
#[derive(Debug, Subcommand)]
#[command(about = None, long_about = None)]
pub enum MigrationCommand {
    /// Write a new migration file.
    ///
    /// Since v0.1.0.
    #[command(name = "migration:create", about = "Write a new migration file", long_about = None)]
    Create {
        /// Snake case name, such as `create_wizard_table`
        name: String,
        /// Version the file with a UTC timestamp instead of the next sequence number
        #[arg(long)]
        timestamp: bool,
        /// Write a Rust migration instead of a SQL one
        #[arg(long)]
        rust: bool,
    },

    /// Apply every pending migration.
    ///
    /// Since v0.1.0.
    #[command(name = "migration:run", about = "Apply every pending migration", long_about = None)]
    Run {
        /// Run the seeds afterwards
        #[arg(long)]
        seed: bool,
        /// Accept a pending migration that sorts before an applied one
        #[arg(long)]
        allow_unordered: bool,
        /// Do not compare the checksums of applied migrations
        #[arg(long)]
        ignore_checksum: bool,
    },

    /// Roll back the last batch, the last N migrations, or everything after one.
    ///
    /// Since v0.1.0.
    #[command(name = "migration:rollback", about = "Roll back the last batch of migrations", long_about = None)]
    Rollback {
        /// Roll back this many migrations instead of the last batch
        #[arg(long, value_name = "N", conflicts_with = "to")]
        step: Option<usize>,
        /// Roll back until this applied migration is the last one applied; a migration that is not applied is an error
        #[arg(long, value_name = "NAME")]
        to: Option<String>,
        /// Do not compare the checksums of applied migrations
        #[arg(long)]
        ignore_checksum: bool,
        /// Skip the confirmation for a database that is not local
        #[arg(long)]
        force: bool,
    },

    /// Roll back every migration.
    ///
    /// Since v0.1.0.
    #[command(name = "migration:reset", about = "Roll back every migration", long_about = None)]
    Reset {
        /// Skip the confirmation for a database that is not local
        #[arg(long)]
        force: bool,
        /// Do not compare the checksums of applied migrations
        #[arg(long)]
        ignore_checksum: bool,
    },

    /// Drop every table, then apply every migration.
    ///
    /// Since v0.1.0.
    #[command(name = "migration:fresh", about = "Drop every table, then run every migration", long_about = None)]
    Fresh {
        /// Run the seeds afterwards
        #[arg(long)]
        seed: bool,
        /// Skip the confirmation for a database that is not local
        #[arg(long)]
        force: bool,
    },

    /// List every migration with its state.
    ///
    /// Since v0.1.0.
    #[command(name = "migration:status", about = "List every migration with its state", long_about = None)]
    Status,

    /// Renumber timestamp-versioned files after the highest sequential version.
    ///
    /// Since v0.1.0.
    #[command(name = "migration:fix", about = "Renumber timestamp migrations into the sequence", long_about = None)]
    Fix,
}

/// The `seed:` commands.
///
/// Since v0.1.0.
// The enum's doc comment is rustdoc only: clap would copy it into the about text of a CLI that
// flattens the enum.
#[derive(Debug, Subcommand)]
#[command(about = None, long_about = None)]
pub enum SeedCommand {
    /// Write a new seed file.
    ///
    /// Since v0.1.0.
    #[command(name = "seed:create", about = "Write a new seed file", long_about = None)]
    Create {
        /// Snake case name of the seed
        name: String,
        /// Write a Rust seed instead of a SQL one
        #[arg(long)]
        rust: bool,
    },

    /// Run the seeds in name order.
    ///
    /// Since v0.1.0.
    #[command(name = "seed:run", about = "Run the seeds in name order", long_about = None)]
    Run {
        /// Run only the seed of this name
        #[arg(long, value_name = "NAME")]
        only: Option<String>,
    },
}

/// The `database:` commands.
///
/// Since v0.1.0.
// The enum's doc comment is rustdoc only: clap would copy it into the about text of a CLI that
// flattens the enum.
#[derive(Debug, Subcommand)]
#[command(about = None, long_about = None)]
pub enum DatabaseCommand {
    /// Create the database the URL names.
    ///
    /// Since v0.1.0.
    #[command(name = "database:create", about = "Create the database", long_about = None)]
    Create,

    /// Drop the database the URL names.
    ///
    /// Since v0.1.0.
    #[command(name = "database:drop", about = "Drop the database", long_about = None)]
    Drop {
        /// Skip the confirmation for a database that is not local
        #[arg(long)]
        force: bool,
    },

    /// Drop the database, create it again, and run every migration.
    ///
    /// Since v0.1.0.
    #[command(name = "database:reset", about = "Drop, create, and migrate the database", long_about = None)]
    Reset {
        /// Skip the confirmation for a database that is not local
        #[arg(long)]
        force: bool,
    },
}

/// The `schema:` commands.
///
/// Since v0.1.0.
// The enum's doc comment is rustdoc only: clap would copy it into the about text of a CLI that
// flattens the enum.
#[derive(Debug, Subcommand)]
#[command(about = None, long_about = None)]
pub enum SchemaCommand {
    /// Write a `#[derive(Table)]` struct for every table and view of the database.
    ///
    /// Since v0.1.0.
    #[command(name = "schema:generate", about = "Write Table structs from the database", long_about = None)]
    Generate {
        /// Write the file here instead of `[schema] output`, relative to the working directory
        #[arg(long, value_name = "FILE", conflicts_with = "stdout")]
        output: Option<PathBuf>,
        /// Print the file instead of writing it
        #[arg(long)]
        stdout: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("kiseri").chain(args.iter().copied())).unwrap()
    }

    #[test]
    fn the_command_tree_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn every_command_parses_under_its_colon_name() {
        for args in [
            &["init"][..],
            &["migration:create", "create_wizard_table", "--timestamp", "--rust"],
            &["migration:run", "--seed", "--allow-unordered", "--ignore-checksum"],
            &["migration:rollback", "--step", "2", "--ignore-checksum"],
            &["migration:rollback", "--to", "00000001_create_wizard_table"],
            &["migration:rollback", "--force"],
            &["migration:reset", "--force", "--ignore-checksum"],
            &["migration:fresh", "--seed", "--force"],
            &["migration:status"],
            &["migration:fix"],
            &["seed:create", "sort_houses"],
            &["seed:create", "sort_houses", "--rust"],
            &["seed:run", "--only", "sort_houses"],
            &["schema:generate"],
            &["schema:generate", "--output", "src/hogwarts.rs"],
            &["schema:generate", "--stdout"],
            &["database:create"],
            &["database:drop", "--force"],
            &["database:reset", "--force"],
            &["sql", "select 1", "--json"],
            &["completions", "zsh"],
        ] {
            Cli::try_parse_from(std::iter::once("kiseri").chain(args.iter().copied()))
                .unwrap_or_else(|e| panic!("{args:?}: {e}"));
        }
    }

    #[test]
    fn global_flags_work_before_and_after_the_command() {
        let cli = parse(&[
            "-D",
            "hogwarts",
            "--env-file",
            ".env.local",
            "migration:status",
            "-c",
            "kiseri.toml",
            "--database-url",
            "sqlite::memory:",
        ]);
        assert_eq!(cli.global.dir, Some(PathBuf::from("hogwarts")));
        assert_eq!(cli.global.env_file, Some(PathBuf::from(".env.local")));
        assert_eq!(cli.global.config, Some(PathBuf::from("kiseri.toml")));
        assert_eq!(cli.global.database_url.as_deref(), Some("sqlite::memory:"));
    }

    #[test]
    fn dir_has_a_long_form_and_the_old_short_flag_is_gone() {
        assert_eq!(
            parse(&["--dir=hogwarts", "migration:status"]).global.dir,
            Some(PathBuf::from("hogwarts"))
        );
        assert_eq!(
            parse(&["-Dhogwarts", "migration:status"]).global.dir,
            Some(PathBuf::from("hogwarts"))
        );
        assert!(Cli::try_parse_from(["kiseri", "-C", "hogwarts", "migration:status"]).is_err());
    }

    #[test]
    fn schema_generate_output_and_stdout_conflict() {
        assert!(Cli::try_parse_from(["kiseri", "schema:generate", "--output", "x.rs", "--stdout"]).is_err());
    }

    #[test]
    fn rollback_step_and_to_conflict() {
        assert!(Cli::try_parse_from(["kiseri", "migration:rollback", "--step", "1", "--to", "x"]).is_err());
    }

    #[test]
    fn debug_masks_the_password() {
        let cli = parse(&[
            "--database-url",
            "postgres://harry:horcrux@localhost/hogwarts",
            "migration:status",
        ]);
        let shown = format!("{cli:?}");
        assert!(!shown.contains("horcrux"));
        assert!(shown.contains("***"));
    }
}
