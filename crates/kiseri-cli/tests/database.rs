//! `database:create`, `database:drop`, `database:reset`, and `migration:fresh` against SQLite files.

#![cfg(feature = "sqlite")]

mod common;

use common::{CREATE_HOUSE, CREATE_SPELL, CREATE_WIZARD, Project, sqlite_execute};

const REMOTE: &str = "postgres://harry:horcrux@0.0.0.0:1/hogwarts";

#[test]
fn create_makes_an_empty_database_once() {
    let project = Project::sqlite("db-create");
    let run = project.kiseri(&["database:create"]).ok();
    assert!(
        run.stdout.starts_with("created database ") && run.stdout.contains("hogwarts.db"),
        "{}",
        run.stdout
    );
    assert!(project.exists("hogwarts.db"));
    assert_eq!(project.tables(), Vec::<String>::new());

    let again = project.kiseri(&["database:create"]).failed();
    assert!(again.stderr.contains("already exists"), "{}", again.stderr);
}

#[test]
fn create_makes_the_folder_of_the_file() {
    let project = Project::with_url("db-create-dir", "sqlite:data/wizards/hogwarts.db");
    project.kiseri(&["database:create"]).ok();
    assert!(project.exists("data/wizards/hogwarts.db"));
}

#[test]
fn drop_removes_the_file_and_the_files_beside_it() {
    let project = Project::sqlite("db-drop");
    project.write("hogwarts.db", "");
    project.write("hogwarts.db-wal", "");
    project.write("hogwarts.db-shm", "");
    project.write("hogwarts.db.keep", "not a side file");

    let run = project.kiseri(&["database:drop"]).ok();
    assert!(run.stdout.starts_with("dropped database "), "{}", run.stdout);
    assert_eq!(project.list("."), ["hogwarts.db.keep", "kiseri.toml", "migrations"]);

    let again = project.kiseri(&["database:drop"]).ok();
    assert!(again.stdout.contains("nothing to drop"), "{}", again.stdout);
}

#[test]
fn drop_leaves_a_file_that_is_not_a_sqlite_database() {
    let project = Project::sqlite("db-drop-foreign");
    project.write("hogwarts.db", "the Marauder's Map");
    project.write("hogwarts.db-wal", "");

    let run = project.kiseri(&["database:drop"]).failed();
    assert!(run.stderr.contains("not a SQLite database"), "{}", run.stderr);
    assert_eq!(
        project.list("."),
        ["hogwarts.db", "hogwarts.db-wal", "kiseri.toml", "migrations"]
    );
}

#[test]
fn an_in_memory_database_cannot_be_created_or_dropped() {
    let project = Project::sqlite("db-memory");
    for command in ["database:create", "database:drop", "database:reset"] {
        let run = project.kiseri(&["--database-url", "sqlite::memory:", command]).failed();
        assert!(run.stderr.contains("sqlite::memory:"), "{command}: {}", run.stderr);
    }
}

#[test]
fn reset_drops_creates_and_migrates() {
    let project = Project::sqlite("db-reset");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    sqlite_execute(&project, "create table azkaban (id integer)");

    let run = project.kiseri(&["database:reset"]).ok();
    assert!(run.stdout.contains("dropped database"), "{}", run.stdout);
    assert!(run.stdout.contains("created database"), "{}", run.stdout);
    assert!(run.stdout.contains("migrated  00000001_create_wizard_table"), "{}", run.stdout);
    assert!(run.stdout.contains("migrated  00000002_create_house_table"), "{}", run.stdout);
    let mut tables = project.tables();
    tables.sort();
    assert_eq!(tables, ["house", "kiseri_migration", "wizard"]);
    // Both migrations share one batch now: the old batches went with the database.
    let status = project.kiseri(&["migration:status"]).ok();
    assert!(status.lines()[2].split_whitespace().nth(2) == Some("1"), "{}", status.stdout);
}

#[test]
fn fresh_drops_every_table_and_view_then_migrates() {
    let project = Project::sqlite("fresh");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    // A parent that sorts first and a child row that points at it: dropping the parent with
    // foreign keys on would fail.
    sqlite_execute(&project, "create table house (id integer primary key)");
    sqlite_execute(
        &project,
        "create table prefect (id integer primary key, house_id integer references house (id))",
    );
    sqlite_execute(&project, "insert into house values (1)");
    sqlite_execute(&project, "insert into prefect values (1, 1)");
    sqlite_execute(&project, "create view prefect_house as select house_id from prefect");
    project.write("migrations/00000002_create_spell_table.sql", CREATE_SPELL);

    let run = project.kiseri(&["migration:fresh"]).ok();
    for dropped in ["prefect_house", "prefect", "house", "wizard", "kiseri_migration"] {
        assert!(
            run.stdout.contains(&format!("dropped  {dropped}\n")),
            "{dropped}: {}",
            run.stdout
        );
    }
    assert!(run.stdout.contains("migrated  00000001_create_wizard_table"), "{}", run.stdout);
    assert!(run.stdout.contains("migrated  00000002_create_spell_table"), "{}", run.stdout);
    let mut tables = project.tables();
    tables.sort();
    assert_eq!(tables, ["kiseri_migration", "spell", "wizard"]);
    let status = project.kiseri(&["migration:status"]).ok();
    assert!(
        status.lines()[1..]
            .iter()
            .all(|line| line.split_whitespace().nth(2) == Some("1")),
        "{}",
        status.stdout
    );
}

#[test]
fn fresh_drops_a_custom_migration_table_too() {
    let project = Project::sqlite("fresh-table");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\ntable = \"hogwarts_ledger\"\n",
    );
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    let run = project.kiseri(&["migration:fresh"]).ok();
    assert!(run.stdout.contains("dropped  hogwarts_ledger"), "{}", run.stdout);
    assert_eq!(project.kiseri(&["migration:status"]).ok().lines().len(), 2);
}

#[test]
fn fresh_reads_the_migrations_before_it_drops_anything() {
    let project = Project::sqlite("fresh-bad-folder");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/wizard.sql", "-- +kiseri-up\nselect 1;\n");
    let run = project.kiseri(&["migration:fresh"]).failed();
    assert!(run.stderr.contains("wizard.sql"), "{}", run.stderr);
    let mut tables = project.tables();
    tables.sort();
    assert_eq!(tables, ["kiseri_migration", "wizard"]);
}

#[test]
fn a_failing_migration_after_fresh_leaves_what_ran() {
    let project = Project::sqlite("fresh-fails");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/00000002_bad.sql", "-- +kiseri-up\nselect * from azkaban;\n");
    let run = project.kiseri(&["migration:fresh"]).failed();
    assert!(run.stdout.contains("migrated  00000001_create_wizard_table"), "{}", run.stdout);
    assert!(run.stderr.contains("00000002_bad"), "{}", run.stderr);
}

#[test]
fn destructive_database_commands_stop_at_a_remote_database_without_force() {
    let project = Project::sqlite("db-guard");
    for command in ["database:drop", "database:reset", "migration:fresh"] {
        let run = project.kiseri(&["--database-url", REMOTE, command]).failed();
        assert!(run.stderr.contains("--force"), "{command}: {}", run.stderr);
        assert!(!run.stderr.contains("horcrux") && !run.stdout.contains("horcrux"), "{command}");
        let forced = project.kiseri(&["--database-url", REMOTE, command, "--force"]).failed();
        assert!(!forced.stderr.contains("refusing"), "{command}: {}", forced.stderr);
    }
}

#[test]
fn create_never_asks_for_confirmation() {
    let project = Project::sqlite("db-create-remote");
    let run = project.kiseri(&["--database-url", REMOTE, "database:create"]).failed();
    assert!(
        !run.stderr.contains("--force") && !run.stderr.contains("horcrux"),
        "{}",
        run.stderr
    );
}
