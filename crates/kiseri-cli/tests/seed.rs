//! The `seed:` commands and `--seed`, run as the built binary against SQLite files under the temp dir.

#![cfg(feature = "sqlite")]

mod common;

use common::{CREATE_HOUSE, CREATE_WIZARD, Project};

fn migrated(name: &str) -> Project {
    let project = Project::sqlite(name);
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project
}

/// The first names in the table, in the order they were inserted.
fn wizards(project: &Project) -> Vec<String> {
    let run = project
        .kiseri(&["sql", "select first_name from wizard order by id"])
        .ok();
    let lines = run.lines();
    if lines == ["(0 rows)"] {
        return Vec::new();
    }
    lines[2..lines.len() - 1]
        .iter()
        .map(|line| (*line).to_owned())
        .collect()
}

#[test]
fn create_writes_a_named_file_and_never_overwrites_it() {
    let project = Project::sqlite("seed_create");
    let created = project.kiseri(&["seed:create", "sort_houses"]).ok();
    assert!(created.stdout.contains("seeds/sort_houses.sql"), "{}", created.stdout);
    assert_eq!(project.list("seeds"), ["sort_houses.sql"]);
    project.write("seeds/sort_houses.sql", "insert into house (name) values ('Ravenclaw');\n");

    let again = project.kiseri(&["seed:create", "sort_houses"]).failed();
    assert!(again.stderr.contains("already exists"), "{}", again.stderr);
    assert_eq!(
        project.read("seeds/sort_houses.sql"),
        "insert into house (name) values ('Ravenclaw');\n"
    );
    for bad in ["Sort Houses", "sort-houses", "../escape", ""] {
        project.kiseri(&["seed:create", bad]).failed();
    }
    assert_eq!(project.list("seeds"), ["sort_houses.sql"]);
}

#[test]
fn create_with_rust_writes_a_rust_seed_and_never_overwrites_it() {
    let project = Project::sqlite("seed_create_rust");
    let created = project.kiseri(&["seed:create", "sort_houses", "--rust"]).ok();
    assert!(created.stdout.contains("seeds/sort_houses.rs"), "{}", created.stdout);
    assert_eq!(project.list("seeds"), ["sort_houses.rs"]);
    assert!(
        project
            .read("seeds/sort_houses.rs")
            .contains("pub async fn seed(db: &QueryCreator) -> Result<()> {")
    );

    project.write("seeds/sort_houses.rs", "// mine\n");
    let again = project.kiseri(&["seed:create", "sort_houses", "--rust"]).failed();
    assert!(again.stderr.contains("already exists"), "{}", again.stderr);
    assert_eq!(project.read("seeds/sort_houses.rs"), "// mine\n");
    project.kiseri(&["seed:create", "Sort Houses", "--rust"]).failed();
}

#[test]
fn create_uses_the_configured_folder() {
    let project = Project::sqlite("seed_create_dir");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[seeds]\ndir = \"data/seeds\"\n",
    );
    project.kiseri(&["seed:create", "sort_houses"]).ok();
    assert_eq!(project.list("data/seeds"), ["sort_houses.sql"]);
}

#[test]
fn seeds_run_in_name_order_each_in_its_own_transaction() {
    let project = migrated("seed_order");
    project.write("seeds/c_last.sql", "insert into wizard (first_name) values ('Neville');\n");
    project.write("seeds/a_first.sql", "insert into wizard (first_name) values ('Harry');\n-- the sixth year\ninsert into wizard (first_name)\nvalues ('Ron');\n");
    project.write("seeds/b_second.sql", "insert into wizard (first_name) values ('Hermione');\n");
    project.write("seeds/README.md", "not a seed\n");

    let run = project.kiseri(&["seed:run"]).ok();
    let seeded: Vec<&str> = run
        .lines()
        .iter()
        .map(|line| line.split_whitespace().nth(1).unwrap())
        .collect();
    assert_eq!(seeded, ["a_first", "b_second", "c_last"]);
    assert_eq!(wizards(&project), ["Harry", "Ron", "Hermione", "Neville"]);
}

#[test]
fn a_failing_seed_is_rolled_back_and_stops_the_run() {
    let project = migrated("seed_fails");
    project.write("seeds/a_ok.sql", "insert into wizard (first_name) values ('Harry');\n");
    project.write(
        "seeds/b_bad.sql",
        "insert into wizard (first_name) values ('Draco');\ninsert into wizard (first_name, nope) values ('Crabbe', 1);\n",
    );
    project.write("seeds/c_later.sql", "insert into wizard (first_name) values ('Neville');\n");

    let run = project.kiseri(&["seed:run"]).failed();
    assert!(run.stdout.contains("seeded  a_ok"), "{}", run.stdout);
    assert!(
        !run.stdout.contains("b_bad") && !run.stdout.contains("c_later"),
        "{}",
        run.stdout
    );
    assert!(run.stderr.contains("failed  b_bad  (rolled back)"), "{}", run.stderr);
    assert!(run.stderr.contains("error: "), "{}", run.stderr);
    assert!(run.stderr.contains("nope"), "{}", run.stderr);
    assert_eq!(wizards(&project), ["Harry"]);
}

#[test]
fn only_runs_the_seed_it_names() {
    let project = migrated("seed_only");
    project.write("seeds/a_first.sql", "insert into wizard (first_name) values ('Harry');\n");
    project.write("seeds/b_second.sql", "insert into wizard (first_name) values ('Hermione');\n");

    let run = project.kiseri(&["seed:run", "--only", "b_second"]).ok();
    assert_eq!(run.lines().len(), 1, "{}", run.stdout);
    assert_eq!(wizards(&project), ["Hermione"]);
    let missing = project.kiseri(&["seed:run", "--only", "quidditch"]).failed();
    assert!(missing.stderr.contains("no seed named `quidditch`"), "{}", missing.stderr);
}

#[test]
fn a_rust_seed_without_a_runner_names_the_key_and_runs_nothing() {
    let project = migrated("seed_rust");
    project.write("seeds/a_first.sql", "insert into wizard (first_name) values ('Harry');\n");
    project.write("seeds/b_second.rs", "pub async fn seed() {}\n");

    for args in [&["seed:run"][..], &["seed:run", "--only", "a_first"]] {
        let run = project.kiseri(args).failed();
        assert!(run.stderr.contains("`runner` under `[migrations]`"), "{}", run.stderr);
        assert!(run.stderr.contains("holds Rust seeds"), "{}", run.stderr);
    }
    assert!(wizards(&project).is_empty());
}

#[test]
fn sql_only_seeds_stay_with_the_binary_whatever_the_migrations_hold() {
    let project = migrated("seed_sql_only");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nrunner = \"sh -c 'exit 9' --\"\n",
    );
    project.write("migrations/00000003_add_owl.rs", "pub async fn up() {}\n");
    project.write("seeds/a_first.sql", "insert into wizard (first_name) values ('Harry');\n");
    project.kiseri(&["seed:run"]).ok();
    assert_eq!(wizards(&project), ["Harry"]);
}

#[test]
fn a_seed_that_does_not_parse_runs_nothing() {
    let project = migrated("seed_parse");
    project.write("seeds/a_first.sql", "insert into wizard (first_name) values ('Harry');\n");
    project.write("seeds/b_broken.sql", "insert into wizard (first_name) values ('Ron')\n");
    let run = project.kiseri(&["seed:run"]).failed();
    assert!(run.stderr.contains("b_broken.sql:1: unfinished statement"), "{}", run.stderr);
    assert!(wizards(&project).is_empty());
}

#[test]
fn a_statement_block_keeps_a_trigger_body_in_one_statement() {
    let project = migrated("seed_block");
    project.write(
        "seeds/a_trigger.sql",
        "-- +kiseri-statement-begin\n\
         create trigger shout after insert on wizard begin\n\
         \x20 insert into house (name) values ('house of ' || new.first_name);\n\
         end;\n\
         -- +kiseri-statement-end\n\
         insert into wizard (first_name) values ('Luna');\n",
    );
    project.kiseri(&["seed:run"]).ok();
    let houses = project.kiseri(&["sql", "select name from house"]).ok();
    assert_eq!(houses.lines()[2], "house of Luna");
}

#[test]
fn a_missing_seeds_folder_is_an_error_that_names_it() {
    let project = migrated("seed_no_folder");
    let run = project.kiseri(&["seed:run"]).failed();
    assert!(run.stderr.contains("cannot read the seeds folder"), "{}", run.stderr);
}

#[test]
fn run_and_fresh_seed_after_the_migrations() {
    let project = Project::sqlite("seed_flag");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("seeds/a_first.sql", "insert into wizard (first_name) values ('Harry');\n");

    let run = project.kiseri(&["migration:run", "--seed"]).ok();
    let lines = run.lines();
    assert!(lines[0].starts_with("migrated  00000001_create_wizard_table"), "{lines:?}");
    assert!(lines[1].starts_with("seeded  a_first"), "{lines:?}");
    assert_eq!(wizards(&project), ["Harry"]);

    // fresh drops the table, so the row is gone until the seed puts it back.
    let fresh = project.kiseri(&["migration:fresh", "--seed"]).ok();
    assert!(
        fresh.stdout.contains("migrated  00000001_create_wizard_table"),
        "{}",
        fresh.stdout
    );
    assert!(fresh.stdout.contains("seeded  a_first"), "{}", fresh.stdout);
    assert_eq!(wizards(&project), ["Harry"]);
    let plain = project.kiseri(&["migration:fresh"]).ok();
    assert!(!plain.stdout.contains("seeded"), "{}", plain.stdout);
    assert!(wizards(&project).is_empty());
}

#[test]
fn a_bad_seed_stops_run_seed_and_fresh_seed_before_anything_changes() {
    let project = Project::sqlite("seed_flag_bad");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("seeds/b_broken.sql", "insert into wizard (first_name) values ('Ron')\n");
    let run = project.kiseri(&["migration:run", "--seed"]).failed();
    assert!(run.stderr.contains("b_broken.sql:1: unfinished statement"), "{}", run.stderr);
    assert!(!project.exists("hogwarts.db"));

    project.kiseri(&["migration:run"]).ok();
    let fresh = project.kiseri(&["migration:fresh", "--seed"]).failed();
    assert!(fresh.stderr.contains("b_broken.sql:1"), "{}", fresh.stderr);
    assert_eq!(project.tables().len(), 2, "fresh must not drop anything");
}

#[test]
fn a_rust_seed_without_a_runner_stops_the_seed_flags_before_anything_changes() {
    let project = Project::sqlite("seed_flag_rust");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("seeds/b_rust.rs", "pub async fn seed() {}\n");
    let run = project.kiseri(&["migration:run", "--seed"]).failed();
    assert!(run.stderr.contains("`runner` under `[migrations]`"), "{}", run.stderr);
    assert!(!project.exists("hogwarts.db"));

    project.kiseri(&["migration:run"]).ok();
    let fresh = project.kiseri(&["migration:fresh", "--seed"]).failed();
    assert!(fresh.stderr.contains("`runner` under `[migrations]`"), "{}", fresh.stderr);
    assert_eq!(project.tables().len(), 2, "fresh must not drop anything");
}
