//! The `migration:` commands, run as the built binary against SQLite files under the temp dir.

#![cfg(feature = "sqlite")]

mod common;

use common::{CREATE_HOUSE, CREATE_SPELL, CREATE_WIZARD, Project};

/// Three migrations on disk, applied one run each, so each is its own batch.
fn three_batches(name: &str) -> Project {
    let project = Project::sqlite(name);
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000003_create_spell_table.sql", CREATE_SPELL);
    project.kiseri(&["migration:run"]).ok();
    project
}

fn assert_tables(project: &Project, expected: &[&str]) {
    let mut tables = project.tables();
    tables.sort();
    assert_eq!(tables, expected);
}

#[test]
fn create_numbers_the_files_and_picks_the_template_from_the_name() {
    let project = Project::sqlite("create");
    let created = project.kiseri(&["migration:create", "create_wizard_table"]).ok();
    assert!(
        created.stdout.contains("00000001_create_wizard_table.sql"),
        "{}",
        created.stdout
    );
    project.kiseri(&["migration:create", "create_house_table"]).ok();
    project.kiseri(&["migration:create", "add_house_id_to_wizard"]).ok();
    project.kiseri(&["migration:create", "sort_houses", "--rust"]).ok();
    project.kiseri(&["migration:create", "sort_prefects"]).ok();

    assert_eq!(
        project.list("migrations"),
        [
            "00000001_create_wizard_table.sql",
            "00000002_create_house_table.sql",
            "00000003_add_house_id_to_wizard.sql",
            "00000004_sort_houses.rs",
            "00000005_sort_prefects.sql",
        ]
    );
    let wizard = project.read("migrations/00000001_create_wizard_table.sql");
    assert!(wizard.starts_with("-- +kiseri-up\ncreate table wizard ("), "{wizard}");
    assert!(wizard.ends_with("-- +kiseri-down\ndrop table wizard;\n"), "{wizard}");
    assert!(
        project
            .read("migrations/00000003_add_house_id_to_wizard.sql")
            .contains("add column house_id")
    );
    assert!(
        project
            .read("migrations/00000004_sort_houses.rs")
            .contains("pub async fn up(db: &QueryCreator)")
    );
}

#[test]
fn create_with_timestamp_versions_by_the_clock() {
    let project = Project::sqlite("timestamp");
    project.kiseri(&["migration:create", "add_owl", "--timestamp"]).ok();
    let files = project.list("migrations");
    let stamped = files.iter().find(|file| file.ends_with("_add_owl.sql")).unwrap();
    let version = stamped.split('_').next().unwrap();
    assert_eq!(version.len(), 14, "{stamped}");
    assert!(
        version.starts_with("20") && version.bytes().all(|b| b.is_ascii_digit()),
        "{stamped}"
    );
}

#[test]
fn create_never_mixes_timestamps_with_sequence_numbers() {
    let project = Project::sqlite("no-mix");
    project.kiseri(&["migration:create", "create_wizard_table"]).ok();
    let run = project.kiseri(&["migration:create", "add_owl", "--timestamp"]).failed();
    assert!(run.stderr.contains("holds sequence-numbered migrations"), "{}", run.stderr);
    project.write("kiseri.toml", "[migrations]\nnaming = \"timestamp\"\n");
    project.kiseri(&["migration:create", "add_owl"]).failed();
    assert_eq!(project.list("migrations"), ["00000001_create_wizard_table.sql"]);

    let other = Project::sqlite("no-mix-stamped");
    other.kiseri(&["migration:create", "add_owl", "--timestamp"]).ok();
    let run = other.kiseri(&["migration:create", "create_wizard_table"]).failed();
    assert!(
        run.stderr.contains("holds timestamp migrations") && run.stderr.contains("migration:fix"),
        "{}",
        run.stderr
    );
    assert_eq!(other.list("migrations").len(), 1);
}

#[test]
fn create_follows_the_naming_setting_and_makes_the_folder() {
    let project = Project::sqlite("naming");
    project.write("kiseri.toml", "[migrations]\ndir = \"db/migrations\"\nnaming = \"timestamp\"\n");
    project.kiseri(&["migration:create", "create_wizard_table"]).ok();
    let files = project.list("db/migrations");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].split('_').next().unwrap().len(), 14, "{files:?}");
}

#[test]
fn create_rejects_a_name_that_is_not_snake_case() {
    let project = Project::sqlite("bad-name");
    for name in ["CreateWizard", "add-owl", "../escape", ""] {
        let run = project.kiseri(&["migration:create", name]).failed();
        assert!(run.stderr.contains("snake case"), "{name}: {}", run.stderr);
    }
    assert!(project.list("migrations").is_empty());
}

#[test]
fn run_applies_every_pending_migration_in_one_batch() {
    let project = Project::sqlite("run");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);

    let run = project.kiseri(&["migration:run"]).ok();
    let lines = run.lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("migrated  00000001_create_wizard_table  ("), "{lines:?}");
    assert!(lines[0].ends_with(" ms)"), "{lines:?}");
    assert!(lines[1].starts_with("migrated  00000002_create_house_table  ("), "{lines:?}");
    assert_tables(&project, &["house", "kiseri_migration", "wizard"]);

    let again = project.kiseri(&["migration:run"]).ok();
    assert_eq!(again.lines(), ["nothing to migrate"]);
}

#[test]
fn run_stops_at_a_failing_migration_and_keeps_the_ones_before_it() {
    let project = Project::sqlite("failing");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write(
        "migrations/00000002_create_house_table.sql",
        "-- +kiseri-up\ncreate table house (id integer primary key);\ninsert into azkaban values (1);\n",
    );
    let run = project.kiseri(&["migration:run"]).failed();
    assert!(run.stdout.contains("migrated  00000001_create_wizard_table"), "{}", run.stdout);
    assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
    assert!(run.stderr.contains("00000002_create_house_table"), "{}", run.stderr);
    assert_tables(&project, &["kiseri_migration", "wizard"]);
}

#[test]
fn a_bad_migration_file_fails_before_the_database_opens() {
    let project = Project::sqlite("bad-file");
    project.write("migrations/wizard.sql", "-- +kiseri-up\nselect 1;\n");
    let run = project.kiseri(&["migration:run"]).failed();
    assert!(run.stderr.contains("wizard.sql"), "{}", run.stderr);
    assert!(!project.exists("hogwarts.db"));
}

#[test]
fn an_old_style_marker_fails_naming_its_replacement() {
    let project = Project::sqlite("old-marker");
    project.write(
        "migrations/00000001_create_wizard_table.sql",
        "-- +kiseri Up\ncreate table wizard (id integer primary key);\n",
    );
    let run = project.kiseri(&["migration:run"]).failed();
    assert!(
        run.stderr.contains("use `-- +kiseri-up` instead of `-- +kiseri Up`"),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("00000001_create_wizard_table.sql"), "{}", run.stderr);
    assert!(!project.exists("hogwarts.db"));
}

#[test]
fn status_lists_every_migration_with_its_state_batch_and_time() {
    let project = Project::sqlite("status");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000003_create_spell_table.sql", CREATE_SPELL);

    let status = project.kiseri(&["migration:status"]).ok();
    let lines = status.lines();
    assert_eq!(lines.len(), 4, "{lines:?}");
    let columns = |line: &str| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(columns(lines[0]), ["name", "state", "batch", "applied", "at"]);
    assert_eq!(&columns(lines[1])[..3], ["00000001_create_wizard_table", "applied", "1"]);
    assert_eq!(&columns(lines[2])[..3], ["00000002_create_house_table", "applied", "1"]);
    assert_eq!(columns(lines[3]), ["00000003_create_spell_table", "pending", "-", "-"]);
    // The database's own timestamp, such as `2026-12-14 03:04:05`.
    assert!(columns(lines[1]).len() == 5 && columns(lines[1])[3].contains('-'), "{lines:?}");
}

#[test]
fn status_reads_only_and_a_fresh_database_shows_everything_pending() {
    let project = Project::sqlite("status-fresh");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    let status = project.kiseri(&["migration:status"]).ok();
    assert!(status.stdout.contains("pending"), "{}", status.stdout);
    assert_tables(&project, &[]);
}

#[test]
fn rollback_undoes_the_last_batch() {
    let project = three_batches("rollback-batch");
    let run = project.kiseri(&["migration:rollback"]).ok();
    assert_eq!(run.lines().len(), 1);
    assert!(
        run.lines()[0].starts_with("rolled back  00000003_create_spell_table  ("),
        "{:?}",
        run.lines()
    );
    assert_tables(&project, &["house", "kiseri_migration", "wizard"]);

    // The rolled-back migration is pending again, so it shares a batch with the next new one.
    project.write(
        "migrations/00000004_add_owl_table.sql",
        "-- +kiseri-up\ncreate table owl (id integer);\n-- +kiseri-down\ndrop table owl;\n",
    );
    project.kiseri(&["migration:run"]).ok();
    let both = project.kiseri(&["migration:rollback"]).ok();
    assert_eq!(both.lines().len(), 2, "{:?}", both.lines());
    assert!(
        both.lines()[0].contains("00000004_add_owl_table") && both.lines()[1].contains("00000003_create_spell_table")
    );
}

#[test]
fn rollback_step_undoes_that_many_migrations() {
    let project = three_batches("rollback-step");
    let run = project.kiseri(&["migration:rollback", "--step", "2"]).ok();
    assert!(run.lines()[0].contains("00000003_create_spell_table"), "{:?}", run.lines());
    assert!(run.lines()[1].contains("00000002_create_house_table"), "{:?}", run.lines());
    assert_tables(&project, &["kiseri_migration", "wizard"]);
}

#[test]
fn rollback_to_keeps_the_named_migration() {
    let project = three_batches("rollback-to");
    let run = project
        .kiseri(&["migration:rollback", "--to", "00000001_create_wizard_table"])
        .ok();
    assert_eq!(run.lines().len(), 2, "{:?}", run.lines());
    assert_tables(&project, &["kiseri_migration", "wizard"]);

    let unknown = project
        .kiseri(&["migration:rollback", "--to", "00000009_azkaban"])
        .failed();
    assert!(unknown.stderr.contains("00000009_azkaban"), "{}", unknown.stderr);

    // 00000002 and 00000003 are pending now: a rollback never applies them.
    let pending = project
        .kiseri(&["migration:rollback", "--to", "00000003_create_spell_table"])
        .failed();
    assert!(
        pending.stderr.contains("00000003_create_spell_table") && pending.stderr.contains("not applied"),
        "{}",
        pending.stderr
    );
    assert!(pending.stdout.is_empty(), "{}", pending.stdout);
    assert_tables(&project, &["kiseri_migration", "wizard"]);
}

#[test]
fn rollback_with_nothing_applied_says_so() {
    let project = Project::sqlite("rollback-empty");
    let run = project.kiseri(&["migration:rollback"]).ok();
    assert_eq!(run.lines(), ["nothing to roll back"]);
}

#[test]
fn reset_rolls_back_every_migration_of_a_local_database_without_asking() {
    let project = three_batches("reset");
    let run = project.kiseri(&["migration:reset"]).ok();
    assert_eq!(run.lines().len(), 3, "{:?}", run.lines());
    assert!(run.lines()[0].contains("00000003") && run.lines()[2].contains("00000001"));
    assert_tables(&project, &["kiseri_migration"]);
}

#[test]
fn a_migration_below_an_applied_one_fails_until_unordered_is_allowed() {
    let project = Project::sqlite("unordered");
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);

    let run = project.kiseri(&["migration:run"]).failed();
    assert!(run.stderr.contains("00000001_create_wizard_table"), "{}", run.stderr);
    assert_tables(&project, &["house", "kiseri_migration"]);

    let allowed = project.kiseri(&["migration:run", "--allow-unordered"]).ok();
    assert!(
        allowed.stdout.contains("migrated  00000001_create_wizard_table"),
        "{}",
        allowed.stdout
    );
    assert_tables(&project, &["house", "kiseri_migration", "wizard"]);
}

#[test]
fn the_config_can_allow_unordered_migrations() {
    let project = Project::sqlite("unordered-config");
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nallow_unordered = true\n",
    );
    project.kiseri(&["migration:run"]).ok();
    assert_tables(&project, &["house", "kiseri_migration", "wizard"]);
}

#[test]
fn a_changed_applied_file_fails_until_checksums_are_ignored() {
    let project = Project::sqlite("checksum");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    project.write(
        "migrations/00000001_create_wizard_table.sql",
        &format!("{CREATE_WIZARD}-- reviewed by Minerva McGonagall\n"),
    );
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);

    let status = project.kiseri(&["migration:status"]).ok();
    assert!(status.stdout.contains("changed"), "{}", status.stdout);
    let run = project.kiseri(&["migration:run"]).failed();
    assert!(run.stderr.contains("checksum"), "{}", run.stderr);
    assert_tables(&project, &["kiseri_migration", "wizard"]);

    let forced = project.kiseri(&["migration:run", "--ignore-checksum"]).ok();
    assert!(
        forced.stdout.contains("migrated  00000002_create_house_table"),
        "{}",
        forced.stdout
    );
}

#[test]
fn rollback_and_reset_fail_on_a_changed_file_until_checksums_are_ignored() {
    let project = three_batches("checksum-down");
    project.write(
        "migrations/00000003_create_spell_table.sql",
        &format!("{CREATE_SPELL}-- reviewed by Minerva McGonagall\n"),
    );
    for args in [&["migration:rollback"][..], &["migration:reset"]] {
        let run = project.kiseri(args).failed();
        assert!(run.stderr.contains("checksum"), "{args:?}: {}", run.stderr);
    }
    assert_tables(&project, &["house", "kiseri_migration", "spell", "wizard"]);

    let rollback = project.kiseri(&["migration:rollback", "--ignore-checksum"]).ok();
    assert!(
        rollback.stdout.contains("rolled back  00000003_create_spell_table"),
        "{}",
        rollback.stdout
    );
    assert_tables(&project, &["house", "kiseri_migration", "wizard"]);

    project.write(
        "migrations/00000001_create_wizard_table.sql",
        &format!("{CREATE_WIZARD}-- reviewed by Albus Dumbledore\n"),
    );
    project.kiseri(&["migration:reset"]).failed();
    project.kiseri(&["migration:reset", "--ignore-checksum"]).ok();
    assert_tables(&project, &["kiseri_migration"]);
}

#[test]
fn the_migration_table_name_comes_from_the_config() {
    let project = Project::sqlite("table");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\ntable = \"hogwarts_ledger\"\n",
    );
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    assert_tables(&project, &["hogwarts_ledger", "wizard"]);
}

#[test]
fn fix_renumbers_timestamp_files_after_the_highest_sequence() {
    let project = Project::sqlite("fix");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/20261214090000_create_spell_table.sql", CREATE_SPELL);
    project.write("migrations/20261213120000_create_house_table.sql", CREATE_HOUSE);
    let refused = project.kiseri(&["migration:run"]).failed();
    assert!(refused.stderr.contains("not both"), "{}", refused.stderr);

    let run = project.kiseri(&["migration:fix"]).ok();
    assert_eq!(
        run.lines(),
        [
            "renamed  20261213120000_create_house_table.sql  ->  00000002_create_house_table.sql",
            "renamed  20261214090000_create_spell_table.sql  ->  00000003_create_spell_table.sql",
        ]
    );
    assert_eq!(
        project.list("migrations"),
        [
            "00000001_create_wizard_table.sql",
            "00000002_create_house_table.sql",
            "00000003_create_spell_table.sql"
        ]
    );
    // The refused run opened no database file, and neither did the fix.
    assert!(!project.exists("hogwarts.db"));

    project.kiseri(&["migration:run"]).ok();

    let nothing = project.kiseri(&["migration:fix"]).ok();
    assert!(nothing.stdout.contains("nothing to fix"), "{}", nothing.stdout);
}

#[test]
fn fix_warns_when_a_renamed_migration_already_ran() {
    let project = Project::sqlite("fix-warn");
    project.write("migrations/20261213120000_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);

    let run = project.kiseri(&["migration:fix"]).ok();
    assert!(run.stdout.contains("00000002_create_house_table.sql"), "{}", run.stdout);
    assert!(
        run.stderr
            .contains("warning: 20261213120000_create_house_table already ran under its old name"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("00000001_create_wizard_table"), "{}", run.stderr);
}

#[test]
fn reset_asks_a_remote_database_for_confirmation_and_stops_without_a_terminal() {
    let project = Project::with_url("guard", "sqlite:hogwarts.db");
    let url = "postgres://harry:horcrux@0.0.0.0:1/hogwarts";
    let run = project.kiseri(&["--database-url", url, "migration:reset"]).failed();
    assert!(run.stderr.contains("--force"), "{}", run.stderr);
    assert!(run.stderr.contains("0.0.0.0"), "{}", run.stderr);
    assert!(!run.stderr.contains("horcrux") && !run.stdout.contains("horcrux"));
}

#[test]
fn rollback_asks_a_remote_database_for_confirmation_and_stops_without_a_terminal() {
    let project = Project::with_url("guard-rollback", "sqlite:hogwarts.db");
    let url = "postgres://harry:horcrux@0.0.0.0:1/hogwarts";
    let run = project.kiseri(&["--database-url", url, "migration:rollback"]).failed();
    assert!(run.stderr.contains("--force"), "{}", run.stderr);
    assert!(run.stderr.contains("0.0.0.0"), "{}", run.stderr);
    assert!(!run.stderr.contains("horcrux") && !run.stdout.contains("horcrux"));
}

#[test]
fn force_passes_the_guard_and_the_command_goes_on_to_connect() {
    let project = Project::sqlite("guard-force");
    let url = "postgres://harry:horcrux@0.0.0.0:1/hogwarts";
    let run = project
        .kiseri(&["--database-url", url, "migration:reset", "--force"])
        .failed();
    assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
    assert!(
        !run.stderr.contains("refusing") && !run.stderr.contains("horcrux"),
        "{}",
        run.stderr
    );
    let rollback = project
        .kiseri(&["--database-url", url, "migration:rollback", "--force"])
        .failed();
    assert!(rollback.stderr.starts_with("error: "), "{}", rollback.stderr);
    assert!(
        !rollback.stderr.contains("refusing") && !rollback.stderr.contains("horcrux"),
        "{}",
        rollback.stderr
    );
}
