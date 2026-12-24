//! Rust migrations and seeds: a folder with `.rs` files hands the `migration:` and `seed:` commands
//! to the configured runner, here the `migrate` binary of `examples/cli-migrate-runner`, which calls
//! `kiseri_cli::run` with embedded migrations and seeds.

#![cfg(feature = "sqlite")]
#![cfg(unix)]

mod common;

use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use common::{CREATE_WIZARD, Project, run};

/// The built `migrate` binary of the `example-cli-migrate-runner` package. That package is not a
/// dependency of `kiseri-cli`, so cargo does not build it for a test run: build it here, once per run.
/// On macOS cargo replaces the binary on every build, an up-to-date one too, and the system kills a
/// process that starts during the replacement, so no build may run while another test uses the file.
/// nextest runs each test in its own process: the first one builds and leaves the path for the rest.
fn migrate_example() -> &'static PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        // `cargo test` sets no run ID and runs every test of this file in one process.
        let Ok(run_id) = std::env::var("NEXTEST_RUN_ID") else {
            return build_migrate_example();
        };
        let mut record = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(concat!(env!("CARGO_TARGET_TMPDIR"), "/migrate-runner"))
            .unwrap();
        // Closing the file releases the lock.
        record.lock().unwrap();
        let mut text = String::new();
        record.read_to_string(&mut text).unwrap();
        if let Some((id, path)) = text.split_once('\n')
            && id == run_id
        {
            return PathBuf::from(path);
        }
        let path = build_migrate_example();
        record.set_len(0).unwrap();
        record.rewind().unwrap();
        write!(record, "{run_id}\n{}", path.display()).unwrap();
        path
    })
}

/// Builds the `migrate` binary and asks cargo where it went.
fn build_migrate_example() -> PathBuf {
    let mut build = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    build.args([
        "build",
        "--quiet",
        "-p",
        "example-cli-migrate-runner",
        "--bin",
        "migrate",
        "--message-format=json",
    ]);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let output = build.output().unwrap();
    assert!(output.status.success(), "cargo build -p example-cli-migrate-runner failed");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.contains(r#""reason":"compiler-artifact""#) && line.contains(r#""name":"migrate""#))
        .find_map(|line| {
            let rest = line.split(r#""executable":""#).nth(1)?;
            Some(PathBuf::from(rest.split('"').next()?))
        })
        .expect("cargo reported no executable for the migrate runner")
}

/// A project whose migrations folder holds Rust files and whose runner is the `migrate` example.
fn rust_project(name: &str) -> Project {
    let project = Project::sqlite(name);
    project.write(
        "kiseri.toml",
        &format!(
            "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nrunner = \"{}\"\n",
            migrate_example().display()
        ),
    );
    project.write("migrations/00000001_create_wizard_table.rs", "wizard");
    project.write("migrations/00000002_create_house_table.rs", "house");
    project
}

#[test]
fn the_runner_applies_the_embedded_rust_migrations() {
    let project = rust_project("runner-run");
    let run = project.kiseri(&["migration:run"]).ok();
    assert_eq!(run.lines().len(), 2, "{:?}", run.lines());
    assert!(
        run.lines()[0].starts_with("migrated  00000001_create_wizard_table  ("),
        "{:?}",
        run.lines()
    );
    let mut tables = project.tables();
    tables.sort();
    assert_eq!(tables, ["house", "kiseri_migration", "wizard"]);

    let status = project.kiseri(&["migration:status"]).ok();
    let line = status.lines()[2].split_whitespace().take(3).collect::<Vec<_>>();
    assert_eq!(line, ["00000002_create_house_table", "applied", "1"], "{}", status.stdout);
    assert_eq!(project.kiseri(&["migration:run"]).ok().lines(), ["nothing to migrate"]);

    let rollback = project.kiseri(&["migration:rollback", "--step", "1"]).ok();
    assert!(
        rollback.stdout.contains("rolled back  00000002_create_house_table"),
        "{}",
        rollback.stdout
    );
    project.kiseri(&["migration:reset"]).ok();
    assert_eq!(project.tables(), ["kiseri_migration"]);
}

#[test]
fn the_runner_gets_the_working_directory_and_flags_of_the_config() {
    let project = rust_project("runner-flags");
    // From another directory, with -D: the runner must still find the project's config and database.
    let elsewhere = std::env::temp_dir();
    let run = run(&elsewhere, &["-D", project.dir.to_str().unwrap(), "migration:run"]).ok();
    assert!(run.stdout.contains("migrated  00000001_create_wizard_table"), "{}", run.stdout);
    let by_file = common::run(
        &elsewhere,
        &[
            "-c",
            project.dir.join("kiseri.toml").to_str().unwrap(),
            "migration:status",
        ],
    )
    .ok();
    assert!(by_file.stdout.contains("applied"), "{}", by_file.stdout);
    assert!(project.tables().contains(&"wizard".to_owned()));
}

#[test]
fn the_runner_gets_the_env_file_by_its_absolute_path() {
    let project = rust_project("runner-env-file");
    // No `database_url` in the config: the env file is the only source, and it beats the process.
    project.write(
        "kiseri.toml",
        &format!("[migrations]\nrunner = \"{}\"\n", migrate_example().display()),
    );
    project.write("staging.env", "DATABASE_URL=sqlite:hogwarts.db\n");
    let output = Command::new(env!("CARGO_BIN_EXE_kiseri"))
        .args([
            "-D",
            project.dir.to_str().unwrap(),
            "--env-file",
            "staging.env",
            "migration:run",
        ])
        .current_dir(std::env::temp_dir())
        .env("DATABASE_URL", "sqlite:process.db")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(project.tables().contains(&"wizard".to_owned()));
    assert!(!project.exists("process.db"), "the process URL won over the env file");
}

#[test]
fn the_runner_failure_is_the_exit_code_of_the_command() {
    let project = rust_project("runner-fail");
    let mut command = Command::new(env!("CARGO_BIN_EXE_kiseri"));
    command
        .args(["migration:run"])
        .current_dir(&project.dir)
        .env("KISERI_EXAMPLE_FAIL", "1")
        .env_remove("DATABASE_URL")
        .stdin(std::process::Stdio::null());
    let output = command.output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("00000003_escape_azkaban"), "{stderr}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("migrated  00000002_create_house_table"));
}

#[test]
fn a_runner_exit_code_is_passed_on() {
    let project = rust_project("runner-code");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nrunner = \"sh -c 'exit 7' --\"\n",
    );
    let run = project.kiseri(&["migration:status"]);
    assert_eq!(run.code, 7, "{}", run.stderr);
}

#[test]
fn the_runner_command_is_printed_with_its_url_masked_and_a_value_with_spaces_stays_one_word() {
    let project = rust_project("runner-print");
    project.write(".env", "WAND_CORE=Phoenix feather\n");
    project.write(
        "kiseri.toml",
        "[migrations]\nrunner = \"sh -c 'echo \\\"$1\\\" >&2; exit 7' sh ${WAND_CORE}\"\n",
    );
    let run = project.kiseri(&[
        "--database-url",
        "postgres://harry:SECRETPW@db.example.com/hogwarts",
        "migration:status",
    ]);
    assert_eq!(run.code, 7, "{}", run.stderr);
    assert!(run.stderr.contains("\nPhoenix feather\n"), "{}", run.stderr);
    assert!(
        run.stderr
            .contains("running sh -c 'echo \"$1\" >&2; exit 7' sh 'Phoenix feather' -c "),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr
            .contains("--database-url postgres://harry:***@db.example.com/hogwarts migration:status"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("SECRETPW"), "{}", run.stderr);
}

#[test]
fn rust_files_without_a_runner_fail_naming_the_key() {
    let project = Project::sqlite("no-runner");
    project.write("migrations/00000001_create_wizard_table.rs", "wizard");
    for command in [
        "migration:run",
        "migration:status",
        "migration:rollback",
        "migration:reset",
    ] {
        let run = project.kiseri(&[command]).failed();
        assert!(
            run.stderr.contains("`runner` under `[migrations]`"),
            "{command}: {}",
            run.stderr
        );
    }
    assert!(!project.exists("hogwarts.db"));
}

#[test]
fn create_and_fix_never_go_to_the_runner() {
    let project = Project::sqlite("no-delegate");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nrunner = \"sh -c 'exit 9' --\"\n",
    );
    project.write("migrations/00000001_create_wizard_table.rs", "wizard");
    project.kiseri(&["migration:create", "add_owl", "--rust"]).ok();
    project.write("migrations/20261213120000_add_wand.rs", "wand");
    let fixed = project.kiseri(&["migration:fix"]).ok();
    assert!(fixed.stdout.contains("00000003_add_wand.rs"), "{}", fixed.stdout);
}

#[test]
fn a_missing_runner_program_is_an_error() {
    let project = rust_project("runner-missing");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nrunner = \"kiseri-no-such-binary --\"\n",
    );
    let run = project.kiseri(&["migration:status"]).failed();
    assert!(
        run.stderr.contains("cannot start the runner `kiseri-no-such-binary`"),
        "{}",
        run.stderr
    );
}

#[test]
fn a_runner_that_starts_kiseri_again_stops_instead_of_looping() {
    let project = rust_project("runner-loop");
    project.write(
        "kiseri.toml",
        &format!(
            "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nrunner = \"{}\"\n",
            env!("CARGO_BIN_EXE_kiseri")
        ),
    );
    let run = project.kiseri(&["migration:status"]).failed();
    assert!(run.stderr.contains("the runner started Kiseri again"), "{}", run.stderr);
}

#[test]
fn sql_only_folders_stay_with_the_binary() {
    let project = Project::sqlite("sql-only");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[migrations]\nrunner = \"sh -c 'exit 9' --\"\n",
    );
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
}

#[test]
fn the_runner_gets_the_checksum_flag_of_rollback_and_reset() {
    let project = rust_project("runner-checksum");
    for command in ["migration:rollback", "migration:reset"] {
        project.kiseri(&["migration:run"]).ok();
        // A recorded checksum that no longer matches the embedded source.
        common::sqlite_execute(&project, "update kiseri_migration set checksum = 'edited'");
        let run = project.kiseri(&[command]).failed();
        assert!(run.stderr.contains("checksum"), "{command}: {}", run.stderr);
        project.kiseri(&[command, "--ignore-checksum"]).ok();
    }
}

/// A project like `rust_project`, whose seeds folder also holds a Rust file, so the seed commands go
/// to the runner too. The runner embeds its own seeds, so the file's text does not matter.
fn rust_seed_project(name: &str) -> Project {
    let project = rust_project(name);
    project.write("seeds/b_hermione.rs", "seed");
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
fn the_runner_runs_sql_and_rust_seeds_in_name_order() {
    let project = rust_seed_project("runner-seeds");
    project.kiseri(&["migration:run"]).ok();
    let run = project.kiseri(&["seed:run"]).ok();
    let seeded: Vec<&str> = run
        .lines()
        .iter()
        .map(|line| line.split_whitespace().nth(1).unwrap())
        .collect();
    assert_eq!(seeded, ["a_harry", "b_hermione"]);
    assert_eq!(wizards(&project), ["Harry", "Hermione"]);

    let only = project.kiseri(&["seed:run", "--only", "b_hermione"]).ok();
    assert_eq!(only.lines().len(), 1, "{}", only.stdout);
    assert_eq!(wizards(&project), ["Harry", "Hermione", "Hermione"]);
    let missing = project.kiseri(&["seed:run", "--only", "quidditch"]).failed();
    assert!(missing.stderr.contains("no seed named `quidditch`"), "{}", missing.stderr);
}

#[test]
fn a_failing_rust_seed_is_rolled_back_and_stops_the_rest() {
    let project = rust_seed_project("runner-seed-fails");
    project.kiseri(&["migration:run"]).ok();
    let mut command = Command::new(env!("CARGO_BIN_EXE_kiseri"));
    command
        .args(["seed:run"])
        .current_dir(&project.dir)
        .env("KISERI_EXAMPLE_FAIL_SEED", "1")
        .env_remove("DATABASE_URL")
        .stdin(std::process::Stdio::null());
    let output = command.output().unwrap();
    let (stdout, stderr) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stdout.contains("seeded  b_hermione"), "{stdout}");
    assert!(stderr.contains("failed  c_draco  (rolled back)"), "{stderr}");
    assert!(!stdout.contains("d_never_runs"), "{stdout}");
    // Draco was inserted before the seed failed and went with the rollback.
    assert_eq!(wizards(&project), ["Harry", "Hermione"]);
}

#[test]
fn the_seed_flags_run_the_embedded_seeds_after_the_migrations() {
    let project = rust_seed_project("runner-seed-flags");
    let run = project.kiseri(&["migration:run", "--seed"]).ok();
    let lines = run.lines();
    assert!(lines[1].starts_with("migrated  00000002_create_house_table"), "{lines:?}");
    assert!(lines[2].starts_with("seeded  a_harry"), "{lines:?}");
    assert_eq!(wizards(&project), ["Harry", "Hermione"]);

    let fresh = project.kiseri(&["migration:fresh", "--seed", "--force"]).ok();
    assert!(fresh.stdout.contains("seeded  b_hermione"), "{}", fresh.stdout);
    assert_eq!(wizards(&project), ["Harry", "Hermione"]);
}

#[test]
fn rust_seeds_with_sql_migrations_reach_the_runner_only_for_the_seed_commands() {
    let project = rust_seed_project("runner-seed-only");
    for file in ["00000001_create_wizard_table.rs", "00000002_create_house_table.rs"] {
        std::fs::remove_file(project.dir.join("migrations").join(file)).unwrap();
    }
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    // The runner (which embeds the Rust migrations) is not asked to migrate: the binary does it.
    project.kiseri(&["migration:run"]).ok();
    assert_eq!(project.tables(), ["kiseri_migration", "wizard"]);
    project.kiseri(&["seed:run"]).ok();
    assert_eq!(wizards(&project), ["Harry", "Hermione"]);
}
