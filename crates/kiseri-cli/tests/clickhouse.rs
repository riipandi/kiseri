//! The `migration:`, `seed:`, `sql`, `schema:`, and `database:` commands against ClickHouse, each test
//! in a database of its own. Ignored by default; `just test-clickhouse` sets `CLICKHOUSE_URL`, and its
//! user must be allowed to create and drop databases. The tests sit in a module named
//! `against_clickhouse` so that the recipes of the other servers can skip them by name.

#![cfg(feature = "clickhouse")]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use common::{CREATE_HOUSE, CREATE_WIZARD, Project, run};

/// A database name on the server of `CLICKHOUSE_URL` that no other run uses, created and dropped
/// through `kiseri database:create` and `database:drop`. It is dropped when the value goes away.
struct Scratch {
    /// The URL up to the database name.
    server: String,
    name: String,
}

impl Scratch {
    fn create(prefix: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::var("CLICKHOUSE_URL").expect("CLICKHOUSE_URL must name the server for these tests");
        let (scheme, rest) = base.split_once("://").expect("CLICKHOUSE_URL is a URL");
        let scratch = Self {
            server: format!("{scheme}://{}", rest.split('/').next().unwrap_or_default()),
            name: format!(
                "kiseri_cli_{prefix}_{}_{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ),
        };
        scratch.cli(&["database:create"]).ok();
        scratch
    }

    fn url(&self) -> String {
        format!("{}/{}", self.server, self.name)
    }

    fn cli(&self, args: &[&str]) -> common::Run {
        self.cli_on(&self.name, args)
    }

    /// Runs a command on another database of the same server.
    fn cli_on(&self, database: &str, args: &[&str]) -> common::Run {
        let url = format!("{}/{database}", self.server);
        let mut all = vec!["--database-url", url.as_str()];
        all.extend_from_slice(args);
        run(&std::env::temp_dir(), &all)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        self.cli(&["database:drop", "--force"]);
    }
}

fn project(name: &str) -> (Project, Scratch) {
    let database = Scratch::create(name);
    (Project::with_url(name, &database.url()), database)
}

/// The one column a query returns, a value per row.
fn column(project: &Project, sql: &str) -> Vec<String> {
    let run = project.kiseri(&["sql", sql]).ok();
    let lines = run.lines();
    if lines.last() == Some(&"(0 rows)") {
        return Vec::new();
    }
    lines[2..lines.len() - 1]
        .iter()
        .map(|line| (*line).to_owned())
        .collect()
}

fn tables(project: &Project) -> Vec<String> {
    column(
        project,
        "select name from system.tables where database = currentDatabase() order by name",
    )
}

mod against_clickhouse {
    use super::{CREATE_HOUSE, CREATE_WIZARD, column, project, run, tables};

    #[test]
    #[ignore = "needs CLICKHOUSE_URL (just test-clickhouse)"]
    fn migrations_seeds_and_sql_run_and_roll_back() {
        let (project, _database) = project("flow");
        project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
        project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);

        let run = project.kiseri(&["migration:run"]).ok();
        assert!(run.stdout.contains("migrated  00000001_create_wizard_table"), "{}", run.stdout);
        assert_eq!(tables(&project), ["house", "kiseri_migration", "wizard"]);
        assert_eq!(project.kiseri(&["migration:run"]).ok().lines(), ["nothing to migrate"]);

        let status = project.kiseri(&["migration:status"]).ok();
        let columns = |line: &str| line.split_whitespace().take(3).map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(columns(status.lines()[2]), ["00000002_create_house_table", "applied", "1"]);

        project.write(
            "seeds/00000001_wizards.sql",
            "insert into wizard (id, first_name) values (1, 'Hermione'), (2, 'Luna');\n",
        );
        let seeded = project.kiseri(&["seed:run"]).ok();
        assert!(seeded.stdout.contains("seeded  00000001_wizards"), "{}", seeded.stdout);
        let rows = project
            .kiseri(&["sql", "select first_name from wizard order by id"])
            .ok();
        assert_eq!(rows.lines(), ["first_name", "----------", "Hermione", "Luna", "(2 rows)"]);

        let schema = project.kiseri(&["schema:generate", "--stdout"]).ok();
        assert!(schema.stdout.contains("pub struct Wizard"), "{}", schema.stdout);

        let batch = project.kiseri(&["migration:rollback"]).ok();
        assert!(
            batch.stdout.contains("rolled back  00000002_create_house_table"),
            "{}",
            batch.stdout
        );
        project.kiseri(&["migration:reset"]).ok();
        assert_eq!(tables(&project), ["kiseri_migration"]);
        project.kiseri(&["migration:run", "--seed"]).ok();
        project.kiseri(&["migration:fresh", "--seed"]).ok();
        assert_eq!(tables(&project), ["house", "kiseri_migration", "wizard"]);
        assert_eq!(
            column(&project, "select first_name from wizard order by id"),
            ["Hermione", "Luna"]
        );
    }

    /// There is no transaction to roll back, so the output must not say there was.
    #[test]
    #[ignore = "needs CLICKHOUSE_URL (just test-clickhouse)"]
    fn a_failing_seed_keeps_its_rows_and_says_so() {
        let (project, _database) = project("seed");
        project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
        project.kiseri(&["migration:run"]).ok();
        project.write(
            "seeds/a_wizards.sql",
            "insert into wizard (id, first_name) values (1, 'Draco');\n\
             insert into azkaban (id) values (1);\n\
             insert into wizard (id, first_name) values (2, 'Bellatrix');\n",
        );
        let failed = project.kiseri(&["seed:run"]).failed();
        assert!(
            failed
                .stderr
                .contains("failed  a_wizards  (not rolled back: the rows it wrote stay)"),
            "{}",
            failed.stderr
        );
        assert_eq!(column(&project, "select first_name from wizard"), ["Draco"]);
    }

    /// A dictionary is no table to `drop table`, and the server refuses to drop the table it reads.
    #[test]
    #[ignore = "needs CLICKHOUSE_URL (just test-clickhouse)"]
    fn fresh_drops_views_and_objects_that_depend_on_each_other() {
        let (project, database) = project("fresh");
        let (login, _) = database.server.split_once("://").unwrap().1.rsplit_once('@').unwrap();
        let (user, password) = login.split_once(':').unwrap();
        project.write("migrations/00000001_create_house_table.sql", CREATE_HOUSE);
        project.kiseri(&["migration:run"]).ok();
        for sql in [
            &format!(
                "create dictionary house_name (id UInt64, name String) primary key id \
                 source(clickhouse(user '{user}' password '{password}' db '{}' table 'house')) \
                 layout(flat()) lifetime(0)",
                database.name
            ),
            &format!(
                "create table owl (id Int64, house String default dictGet('{}.house_name', 'name', toUInt64(1))) \
                 engine = MergeTree order by id",
                database.name
            ),
            "create materialized view house_id engine = MergeTree order by id as select id from house",
            "create view great_hall as select name from house",
            // A name that needs quoting.
            "create table `the \"Marauder's\" map` (id Int64) engine = MergeTree order by id",
        ] {
            project.kiseri(&["sql", sql]).ok();
        }
        let fresh = project.kiseri(&["migration:fresh"]).ok();
        assert!(
            fresh.stdout.contains("dropped  house_name") && !fresh.stdout.contains(".inner"),
            "{}",
            fresh.stdout
        );
        assert_eq!(tables(&project), ["house", "kiseri_migration"]);
    }

    #[test]
    #[ignore = "needs CLICKHOUSE_URL (just test-clickhouse)"]
    fn database_create_drop_and_reset_manage_the_database() {
        let (project, _database) = project("manage");
        project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
        project.kiseri(&["migration:run"]).ok();

        let again = project.kiseri(&["database:create"]).failed();
        assert!(again.stderr.contains("already exists"), "{}", again.stderr);

        project.kiseri(&["sql", "create table owl (id Int64 primary key)"]).ok();
        project.kiseri(&["database:reset", "--force"]).ok();
        assert_eq!(tables(&project), ["kiseri_migration", "wizard"]);

        let dropped = project.kiseri(&["database:drop", "--force"]).ok();
        assert!(
            dropped.stdout.starts_with("dropped database kiseri_cli_manage_"),
            "{}",
            dropped.stdout
        );
        let nothing = project.kiseri(&["database:drop", "--force"]).ok();
        assert!(nothing.stdout.starts_with("nothing to drop"), "{}", nothing.stdout);
    }

    #[test]
    #[ignore = "needs CLICKHOUSE_URL (just test-clickhouse)"]
    fn a_server_database_is_never_dropped_and_no_error_shows_the_password() {
        let (project, database) = project("secrets");
        for system in ["default", "system", "INFORMATION_SCHEMA"] {
            let refused = database.cli_on(system, &["database:drop", "--force"]).failed();
            assert!(refused.stderr.contains("the server's own databases"), "{}", refused.stderr);
        }
        // The driver reads neither of these, so nothing may be dropped on a guess.
        for bad in [format!("{}/owls", database.name), format!("{}?x=1", database.name)] {
            let refused = database.cli_on(&bad, &["database:drop", "--force"]).failed();
            assert!(!refused.stdout.contains("dropped"), "{}", refused.stdout);
        }
        assert!(tables(&project).is_empty());

        let (_, host) = database.server.rsplit_once('@').unwrap();
        for url in [
            format!("clickhouse://kiseri:SECRETPW@{host}/x"),
            format!("clickhouse://kiseri@{host}/x?password=SECRETPW"),
            "clickhouse://kiseri:SECRETPW@127.0.0.1:1/x".to_owned(),
            // TLS to a port that speaks plain HTTP.
            format!("clickhouses://kiseri:SECRETPW@{host}/x"),
        ] {
            let wrong = run(&std::env::temp_dir(), &["--database-url", &url, "sql", "select 1"]).failed();
            assert!(
                !wrong.stdout.contains("SECRETPW") && !wrong.stderr.contains("SECRETPW"),
                "{}",
                wrong.stderr
            );
            assert!(!wrong.stderr.contains("panicked"), "{}", wrong.stderr);
        }
    }
}
