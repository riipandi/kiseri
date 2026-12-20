//! The `migration:`, `seed:`, `sql`, and `database:` commands against MySQL, each test in a
//! database of its own. Ignored by default; `just test-mysql` sets `MYSQL_URL`, whose user must
//! be allowed to create and drop databases. The tests sit in one module so that `just test-pg`,
//! which runs ignored tests too, can skip them by name.

#![cfg(feature = "mysql")]

mod common;

mod against_mysql {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::common::{self, CREATE_HOUSE, CREATE_WIZARD, Project, run};

    /// A database name on the `MYSQL_URL` server that no other run uses, created and dropped through
    /// `kiseri database:create` and `database:drop`. It is dropped when the value goes away.
    struct Scratch {
        url: String,
    }

    impl Scratch {
        fn create(prefix: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let base = std::env::var("MYSQL_URL").expect("MYSQL_URL must name the MySQL server for these tests");
            let (head, query) = base
                .split_once('?')
                .map_or((base.as_str(), ""), |(head, query)| (head, query));
            let authority_end = head.find("://").map_or(0, |at| at + 3);
            let head = &head[..head[authority_end..]
                .find('/')
                .map_or(head.len(), |slash| authority_end + slash)];
            let name = format!(
                "kiseri_cli_{prefix}_{}_{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let query = if query.is_empty() {
                String::new()
            } else {
                format!("?{query}")
            };
            let scratch = Self {
                url: format!("{head}/{name}{query}"),
            };
            scratch.cli(&["database:create"]);
            scratch
        }

        fn cli(&self, args: &[&str]) -> common::Run {
            let mut all = vec!["--database-url", self.url.as_str()];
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
        (Project::with_url(name, &database.url), database)
    }

    /// The names `show tables` lists, sorted.
    fn tables(project: &Project) -> Vec<String> {
        let run = project.kiseri(&["sql", "show tables"]).ok();
        let lines = run.lines();
        if lines.last() == Some(&"(0 rows)") {
            return Vec::new();
        }
        let mut names: Vec<String> = lines[2..lines.len() - 1]
            .iter()
            .map(|line| (*line).to_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    #[ignore = "needs MYSQL_URL (just test-mysql)"]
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

        let batch = project.kiseri(&["migration:rollback"]).ok();
        assert!(
            batch.stdout.contains("rolled back  00000002_create_house_table"),
            "{}",
            batch.stdout
        );
        project.kiseri(&["migration:reset"]).ok();
        assert_eq!(tables(&project), ["kiseri_migration"]);
        project.kiseri(&["migration:run"]).ok();
        project.kiseri(&["migration:fresh"]).ok();
        assert_eq!(tables(&project), ["house", "kiseri_migration", "wizard"]);
    }

    #[test]
    #[ignore = "needs MYSQL_URL (just test-mysql)"]
    fn database_create_drop_and_reset_manage_the_database() {
        let (project, database) = project("manage");
        project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
        project.kiseri(&["migration:run"]).ok();

        let again = project.kiseri(&["database:create"]).failed();
        assert!(again.stderr.contains("database exists"), "{}", again.stderr);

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
        drop(database);
    }

    #[test]
    #[ignore = "needs MYSQL_URL (just test-mysql)"]
    fn a_server_database_is_never_dropped_and_no_error_shows_the_password() {
        let (project, database) = project("secrets");
        let system = database
            .url
            .replacen(database.url.rsplit('/').next().unwrap(), "mysql", 1);
        let refused = run(&std::env::temp_dir(), &["--database-url", &system, "database:drop", "--force"]).failed();
        assert!(refused.stderr.contains("the server's own databases"), "{}", refused.stderr);

        let wrong = project.kiseri(&[
            "--database-url",
            "mysql://kiseri:SECRETPW@127.0.0.1:3306/x",
            "sql",
            "select 1",
        ]);
        assert!(
            !wrong.stdout.contains("SECRETPW") && !wrong.stderr.contains("SECRETPW"),
            "{}",
            wrong.stderr
        );
    }

    /// The `mysql` image makes its own certificate, so a strict check has no issuer to trust and
    /// `verify_ca=false` is what lets the connection through.
    #[test]
    #[ignore = "needs MYSQL_URL (just test-mysql)"]
    fn a_tls_url_connects_when_it_skips_the_certificate_check() {
        let (_project, database) = project("tls");
        let url = |params: &str| {
            let joint = if database.url.contains('?') { '&' } else { '?' };
            format!("{}{joint}{params}", database.url)
        };

        let strict = run(
            &std::env::temp_dir(),
            &["--database-url", &url("require_ssl=true"), "sql", "select 1"],
        )
        .failed();
        assert!(strict.stderr.contains("certificate"), "{}", strict.stderr);

        let open = run(
            &std::env::temp_dir(),
            &[
                "--database-url",
                &url("require_ssl=true&verify_ca=false"),
                "sql",
                "show session status like 'Ssl_version'",
            ],
        )
        .ok();
        assert!(open.stdout.contains("TLSv1."), "{}", open.stdout);
    }
}
