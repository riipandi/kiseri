//! An application that flattens the exported command enums keeps its own help text.

use clap::{CommandFactory, Parser, Subcommand};
use kiseri_cli::{DatabaseCommand, MigrationCommand, SchemaCommand, SeedCommand};

/// Hogwarts, the school's own tool.
#[derive(Parser)]
#[command(name = "hogwarts", about = "Manage the school's records")]
struct App {
    #[command(subcommand)]
    command: AppCommand,
}

#[derive(Subcommand)]
enum AppCommand {
    #[command(flatten)]
    Migration(MigrationCommand),
    #[command(flatten)]
    Seed(SeedCommand),
    #[command(flatten)]
    Database(DatabaseCommand),
    #[command(flatten)]
    Schema(SchemaCommand),
    /// List the students.
    Students,
}

#[test]
fn the_app_keeps_its_about_text_beside_the_kiseri_commands() {
    let command = App::command();
    assert_eq!(
        command.get_about().map(ToString::to_string).as_deref(),
        Some("Manage the school's records")
    );
    assert!(command.get_long_about().is_none(), "{:?}", command.get_long_about());
    let help = command.clone().render_long_help().to_string();
    assert!(help.contains("Manage the school's records"), "{help}");
    assert!(!help.contains("Since v") && !help.contains("commands."), "{help}");
    for name in [
        "migration:run",
        "seed:run",
        "database:drop",
        "schema:generate",
        "students",
    ] {
        assert!(command.find_subcommand(name).is_some(), "{name}");
    }
}

#[test]
fn an_app_without_its_own_about_gets_none_from_the_enums() {
    #[derive(Parser)]
    struct Bare {
        #[command(subcommand)]
        command: AppCommand,
    }
    let command = Bare::command();
    assert!(command.get_about().is_none() && command.get_long_about().is_none());
}

/// An app that takes one group as its subcommands: the group's doc comment must not become the
/// app's long help, which `--help` prefers over `about`.
#[test]
fn a_group_used_as_the_subcommand_leaves_the_app_about_alone() {
    macro_rules! app {
        ($group:ty) => {{
            #[derive(Parser)]
            #[command(about = "Manage the school's records")]
            struct Mine {
                #[command(subcommand)]
                command: $group,
            }
            Mine::command()
        }};
    }
    for command in [
        app!(MigrationCommand),
        app!(SeedCommand),
        app!(DatabaseCommand),
        app!(SchemaCommand),
    ] {
        assert_eq!(
            command.get_about().map(ToString::to_string).as_deref(),
            Some("Manage the school's records")
        );
        assert!(command.get_long_about().is_none(), "{:?}", command.get_long_about());
        assert!(!command.clone().render_long_help().to_string().contains("Since v"));
    }
}
