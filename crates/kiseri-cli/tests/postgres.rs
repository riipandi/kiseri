//! The `migration:` commands against Postgres, each test in a database of its own. Run with
//! `just test-pg`, which sets `DATABASE_URL`.

#![cfg(feature = "postgres")]

mod common;

use common::{CREATE_HOUSE, CREATE_SPELL, CREATE_WIZARD, Project, ScratchDatabase};

fn project(name: &str) -> (Project, ScratchDatabase) {
    let database = ScratchDatabase::create(name);
    (Project::with_url(name, &database.url), database)
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn run_and_status_record_each_migration() {
    let (project, database) = project("pg_run");
    project.write("migrations/000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/000002_create_house_table.sql", CREATE_HOUSE);

    let run = project.kiseri(&["migration:run"]).ok();
    assert!(run.stdout.contains("migrated  000001_create_wizard_table"), "{}", run.stdout);
    assert!(run.stdout.contains("migrated  000002_create_house_table"), "{}", run.stdout);
    assert_eq!(database.tables(), ["house", "kiseri_migration", "wizard"]);
    assert_eq!(project.kiseri(&["migration:run"]).ok().lines(), ["nothing to migrate"]);

    project.write("migrations/000003_create_spell_table.sql", CREATE_SPELL);
    let status = project.kiseri(&["migration:status"]).ok();
    let columns = |line: &str| line.split_whitespace().take(3).map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(columns(status.lines()[1]), ["000001_create_wizard_table", "applied", "1"]);
    assert_eq!(columns(status.lines()[3]), ["000003_create_spell_table", "pending", "-"]);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn the_rollback_forms_and_reset_undo_migrations() {
    let (project, database) = project("pg_rollback");
    for (file, sql) in [
        ("000001_create_wizard_table.sql", CREATE_WIZARD),
        ("000002_create_house_table.sql", CREATE_HOUSE),
        ("000003_create_spell_table.sql", CREATE_SPELL),
    ] {
        project.write(&format!("migrations/{file}"), sql);
        project.kiseri(&["migration:run"]).ok();
    }

    let batch = project.kiseri(&["migration:rollback"]).ok();
    assert!(
        batch.stdout.contains("rolled back  000003_create_spell_table"),
        "{}",
        batch.stdout
    );
    assert_eq!(database.tables(), ["house", "kiseri_migration", "wizard"]);

    project.kiseri(&["migration:run"]).ok();
    let to = project
        .kiseri(&["migration:rollback", "--to", "000001_create_wizard_table"])
        .ok();
    assert_eq!(to.lines().len(), 2, "{:?}", to.lines());
    assert_eq!(database.tables(), ["kiseri_migration", "wizard"]);

    project.kiseri(&["migration:run"]).ok();
    let step = project.kiseri(&["migration:rollback", "--step", "1"]).ok();
    assert_eq!(step.lines().len(), 1, "{:?}", step.lines());

    // The database is on localhost, so reset needs no confirmation.
    project.kiseri(&["migration:reset"]).ok();
    assert_eq!(database.tables(), ["kiseri_migration"]);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn out_of_order_and_changed_files_fail_until_allowed() {
    let (project, database) = project("pg_checks");
    project.write("migrations/000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/000001_create_wizard_table.sql", CREATE_WIZARD);

    let run = project.kiseri(&["migration:run"]).failed();
    assert!(run.stderr.contains("000001_create_wizard_table"), "{}", run.stderr);
    project.kiseri(&["migration:run", "--allow-unordered"]).ok();
    assert_eq!(database.tables(), ["house", "kiseri_migration", "wizard"]);

    project.write(
        "migrations/000002_create_house_table.sql",
        &format!("{CREATE_HOUSE}-- reviewed\n"),
    );
    assert!(project.kiseri(&["migration:run"]).failed().stderr.contains("checksum"));
    project.kiseri(&["migration:run", "--ignore-checksum"]).ok();
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn fix_flags_a_renamed_migration_that_already_ran() {
    let (project, _database) = project("pg_fix");
    project.write("migrations/000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/20261213120000_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();

    let run = project.kiseri(&["migration:fix"]).ok();
    assert!(run.stdout.contains("000002_create_house_table.sql"), "{}", run.stdout);
    assert!(
        run.stderr.contains("20261213120000_create_house_table already ran"),
        "{}",
        run.stderr
    );
}
