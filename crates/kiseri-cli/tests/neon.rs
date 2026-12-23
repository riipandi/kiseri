//! The CLI on Neon URLs, and behind a pooler the config names: the commands that migrate refuse it
//! before they connect, which needs no server, and the module `on_neon` runs against a real database (`just test-neon`).

#![cfg(feature = "postgres")]

mod common;

use common::{CREATE_WIZARD, Project};

const POOLED: &str = "postgres://hermione:crookshanks@ep-owl-pooler.eu-central-1.aws.neon.tech/hogwarts";

/// The database is not local and the run has no terminal and no `--force`, so a command that got as
/// far as its confirmation would fail with another message.
#[test]
fn every_command_that_migrates_refuses_the_pooled_endpoint() {
    let project = Project::with_url("neon_pooled", POOLED);
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    for args in [
        &["migration:run"][..],
        &["migration:rollback"],
        &["migration:rollback", "--to", "00000001_create_wizard_table"],
        &["migration:reset"],
        &["migration:fresh"],
        &["migration:fresh", "--force"],
        &["database:reset"],
        &["database:reset", "--force"],
    ] {
        let run = project.kiseri(args).failed();
        assert_eq!(run.stdout, "", "{args:?}");
        for part in [
            "ep-owl-pooler.eu-central-1.aws.neon.tech",
            "transaction pooler",
            "the one without `-pooler` in the host",
        ] {
            assert!(run.stderr.contains(part), "{args:?}: {}", run.stderr);
        }
        for secret in ["hermione", "crookshanks"] {
            assert!(!run.stderr.contains(secret), "{args:?}: {}", run.stderr);
        }
    }
}

#[test]
fn the_direct_endpoint_is_not_taken_for_a_pooler() {
    let project = Project::with_url("neon_direct", &POOLED.replace("-pooler", ""));
    // It gets as far as the confirmation, which fails without a terminal.
    let run = project.kiseri(&["migration:reset"]).failed();
    assert!(run.stderr.contains("without --force"), "{}", run.stderr);
}

/// The key describes the project's own URL, so the direct one in the flag gets past it.
#[test]
fn the_config_key_names_a_pooler_and_does_not_apply_to_the_flag() {
    let url = "postgres://hermione:crookshanks@db.example.com:6432/hogwarts";
    let project = Project::with_url("named_pooler", url);
    let reset = |args: &[&str]| project.kiseri(args).failed().stderr;
    assert!(reset(&["migration:reset"]).contains("without --force"));

    project.write("kiseri.toml", &format!("database_url = \"{url}\"\ntransaction_pooler = true\n"));
    let refused = reset(&["migration:reset"]);
    assert!(
        refused.contains("db.example.com") && refused.contains("transaction pooler"),
        "{refused}"
    );
    assert!(!refused.contains("crookshanks"), "{refused}");
    let direct = url.replace("6432", "5432");
    assert!(reset(&["--database-url", &direct, "migration:reset"]).contains("without --force"));
}

// The module name is the filter the recipes use to run or skip these tests.
mod on_neon {
    use std::process::{Command, Stdio};

    use super::common::Project;

    /// Runs the binary with the URL in its environment, so no file and no message holds it.
    fn kiseri(project: &Project, variable: &str, args: &[&str]) -> (bool, String, String) {
        let url = std::env::var(variable).unwrap_or_else(|_| panic!("{variable} must name a Neon endpoint"));
        let output = Command::new(env!("CARGO_BIN_EXE_kiseri"))
            .args(args)
            .current_dir(&project.dir)
            .env("DATABASE_URL", url)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    /// Reads only: the migration table it names does not exist, and `migration:status` makes none.
    #[test]
    #[ignore = "needs NEON_POOLED_URL and NEON_DIRECT_URL (just test-neon)"]
    fn both_endpoints_answer_and_only_the_pooled_one_refuses_migrations() {
        let project = Project::with_url("neon_live", "");
        project.write("kiseri.toml", "[migrations]\ntable = \"kiseri_cli_neon_probe\"\n");
        project.write("migrations/00000001_create_wizard_table.sql", super::CREATE_WIZARD);
        for variable in ["NEON_POOLED_URL", "NEON_DIRECT_URL"] {
            let (ok, stdout, stderr) = kiseri(&project, variable, &["sql", "select 'Hedwig' as owl"]);
            assert!(ok && stdout.contains("Hedwig"), "{variable}: {stdout}{stderr}");
            let (ok, stdout, stderr) = kiseri(&project, variable, &["migration:status"]);
            assert!(ok && stdout.contains("pending"), "{variable}: {stdout}{stderr}");
        }
        let (ok, _, stderr) = kiseri(&project, "NEON_POOLED_URL", &["migration:run"]);
        assert!(!ok && stderr.contains("transaction pooler"), "{stderr}");
    }
}
