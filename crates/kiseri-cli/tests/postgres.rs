//! The `migration:` and `database:` commands against Postgres, each test in a database of its own.
//! Run with `just test-pg`, which sets `DATABASE_URL`.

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
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);

    let run = project.kiseri(&["migration:run"]).ok();
    assert!(run.stdout.contains("migrated  00000001_create_wizard_table"), "{}", run.stdout);
    assert!(run.stdout.contains("migrated  00000002_create_house_table"), "{}", run.stdout);
    assert_eq!(database.tables(), ["house", "kiseri_migration", "wizard"]);
    assert_eq!(project.kiseri(&["migration:run"]).ok().lines(), ["nothing to migrate"]);

    project.write("migrations/00000003_create_spell_table.sql", CREATE_SPELL);
    let status = project.kiseri(&["migration:status"]).ok();
    let columns = |line: &str| line.split_whitespace().take(3).map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(columns(status.lines()[1]), ["00000001_create_wizard_table", "applied", "1"]);
    assert_eq!(columns(status.lines()[3]), ["00000003_create_spell_table", "pending", "-"]);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn the_rollback_forms_and_reset_undo_migrations() {
    let (project, database) = project("pg_rollback");
    for (file, sql) in [
        ("00000001_create_wizard_table.sql", CREATE_WIZARD),
        ("00000002_create_house_table.sql", CREATE_HOUSE),
        ("00000003_create_spell_table.sql", CREATE_SPELL),
    ] {
        project.write(&format!("migrations/{file}"), sql);
        project.kiseri(&["migration:run"]).ok();
    }

    let batch = project.kiseri(&["migration:rollback"]).ok();
    assert!(
        batch.stdout.contains("rolled back  00000003_create_spell_table"),
        "{}",
        batch.stdout
    );
    assert_eq!(database.tables(), ["house", "kiseri_migration", "wizard"]);

    project.kiseri(&["migration:run"]).ok();
    let to = project
        .kiseri(&["migration:rollback", "--to", "00000001_create_wizard_table"])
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
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);

    let run = project.kiseri(&["migration:run"]).failed();
    assert!(run.stderr.contains("00000001_create_wizard_table"), "{}", run.stderr);
    project.kiseri(&["migration:run", "--allow-unordered"]).ok();
    assert_eq!(database.tables(), ["house", "kiseri_migration", "wizard"]);

    project.write(
        "migrations/00000002_create_house_table.sql",
        &format!("{CREATE_HOUSE}-- reviewed\n"),
    );
    assert!(project.kiseri(&["migration:run"]).failed().stderr.contains("checksum"));
    project.kiseri(&["migration:run", "--ignore-checksum"]).ok();
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn fix_flags_a_renamed_migration_that_already_ran() {
    let (project, _database) = project("pg_fix");
    project.write("migrations/20261213120000_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);

    let run = project.kiseri(&["migration:run", "--allow-unordered"]).failed();
    assert!(run.stderr.contains("not both"), "{}", run.stderr);
    let run = project.kiseri(&["migration:fix"]).ok();
    assert!(run.stdout.contains("00000002_create_house_table.sql"), "{}", run.stdout);
    assert!(
        run.stderr.contains("20261213120000_create_house_table already ran"),
        "{}",
        run.stderr
    );
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn database_create_and_drop_quote_the_name() {
    // A name that is only safe when it is quoted as one identifier.
    let database = ScratchDatabase::reserve("pg_quote", " \"great hall\"; drop table wizard; --");
    let project = Project::with_url("pg-quote", &database.url);
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);

    let created = project.kiseri(&["database:create"]).ok();
    assert!(created.stdout.starts_with("created database "), "{}", created.stdout);
    assert!(created.stdout.contains("great hall"), "{}", created.stdout);
    let again = project.kiseri(&["database:create"]).failed();
    assert!(again.stderr.contains("already exists"), "{}", again.stderr);

    project.kiseri(&["migration:run"]).ok();
    assert_eq!(database.tables(), ["kiseri_migration", "wizard"]);

    let dropped = project.kiseri(&["database:drop"]).ok();
    assert!(dropped.stdout.starts_with("dropped database "), "{}", dropped.stdout);
    assert!(
        project
            .kiseri(&["migration:status"])
            .failed()
            .stderr
            .contains("does not exist")
    );
    // A second drop is not an error, and says there was nothing to drop.
    let again = project.kiseri(&["database:drop"]).ok();
    assert!(again.stdout.starts_with("nothing to drop: database "), "{}", again.stdout);
    assert!(again.stdout.contains("does not exist"), "{}", again.stdout);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn database_reset_drops_creates_and_migrates() {
    let (project, database) = project("pg_reset");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    project.write("migrations/00000002_create_house_table.sql", CREATE_HOUSE);
    project.kiseri(&["migration:run"]).ok();
    database.execute("create table azkaban (id integer)");

    let run = project.kiseri(&["database:reset"]).ok();
    assert!(run.stdout.contains("dropped database"), "{}", run.stdout);
    assert!(run.stdout.contains("created database"), "{}", run.stdout);
    assert_eq!(database.tables(), ["house", "kiseri_migration", "wizard"]);
    let status = project.kiseri(&["migration:status"]).ok();
    assert_eq!(status.lines()[2].split_whitespace().nth(2), Some("1"), "{}", status.stdout);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn database_drop_refuses_the_maintenance_database() {
    let base = std::env::var("DATABASE_URL").unwrap();
    let project = Project::sqlite("pg-maintenance");
    let url = common::with_database(&base, "postgres");
    let run = project.kiseri(&["--database-url", &url, "database:drop"]).failed();
    assert!(run.stderr.contains("refusing to drop `postgres`"), "{}", run.stderr);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn fresh_drops_the_tables_and_views_of_the_current_schema_only() {
    let (project, database) = project("pg_fresh");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.kiseri(&["migration:run"]).ok();
    database.execute("create table house (id integer primary key)");
    database.execute("create table prefect (id integer primary key, house_id integer references house (id))");
    database.execute("insert into house values (1)");
    database.execute("insert into prefect values (1, 1)");
    database.execute("create view prefect_house as select house_id from prefect");
    database.execute("create schema azkaban");
    database.execute("create table azkaban.prisoner (id integer)");
    project.write("migrations/00000002_create_spell_table.sql", CREATE_SPELL);

    let run = project.kiseri(&["migration:fresh"]).ok();
    for dropped in ["prefect_house", "prefect", "house", "wizard", "kiseri_migration"] {
        assert!(
            run.stdout.contains(&format!("dropped  {dropped}\n")),
            "{dropped}: {}",
            run.stdout
        );
    }
    assert!(run.stdout.contains("migrated  00000002_create_spell_table"), "{}", run.stdout);
    assert_eq!(database.tables(), ["kiseri_migration", "spell", "wizard"]);
    // Another schema is not the current one: its table stays.
    assert_eq!(database.tables_in("azkaban"), ["prisoner"]);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn sql_prints_each_kind_of_value_as_a_table_and_as_json() {
    let (project, _database) = project("pg_sql");
    let query = "select 'Harry'::text as first_name, 42 as house_points, 11.5::float8 as wand, \
                 true as alive, null::text as owl, '\\x01ff'::bytea as photo, 1.50::numeric as galleons";
    let table = project.kiseri(&["sql", query]).ok();
    assert_eq!(
        table.lines(),
        [
            "first_name  house_points  wand  alive  owl   photo   galleons",
            "----------  ------------  ----  -----  ----  ------  --------",
            "Harry       42            11.5  true   NULL  \\x01ff  1.50",
            "(1 row)",
        ]
    );
    let json = project.kiseri(&["sql", query, "--json"]).ok();
    assert_eq!(
        json.stdout,
        "[{\"first_name\":\"Harry\",\"house_points\":42,\"wand\":11.5,\"alive\":true,\"owl\":null,\
         \"photo\":\"\\\\x01ff\",\"galleons\":\"1.50\"}]\n"
    );
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn sql_counts_affected_rows_and_reports_the_server_message_on_an_error() {
    let (project, database) = project("pg_sql_write");
    project
        .kiseri(&["sql", "create table wizard (id integer primary key, first_name text)"])
        .ok();
    assert_eq!(
        project
            .kiseri(&["sql", "insert into wizard values (1, 'Harry'), (2, 'Hermione')"])
            .ok()
            .lines(),
        ["2 rows affected"]
    );
    assert_eq!(
        project
            .kiseri(&["sql", "update wizard set first_name = 'Ron' where id = 2"])
            .ok()
            .lines(),
        ["1 row affected"]
    );
    let run = project.kiseri(&["sql", "selct 1"]).failed();
    assert!(run.stderr.contains("syntax error"), "{}", run.stderr);
    assert_eq!(database.tables(), ["wizard"]);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn sql_decodes_timestamps_dates_uuids_and_json() {
    let (project, _database) = project("pg_sql_types");
    let query = "select now() as sorted_at, '2026-12-14 05:30:00+00'::timestamptz as ts, \
                 '2026-12-14 05:30:00'::timestamp as dt, '1991-07-31'::date as born, '05:30:00'::time as at, \
                 '67e55044-10b1-426f-9247-bb680e5fe0c8'::uuid as id, \
                 '{\"owls\": [1, 2], \"house\": \"Gryffindor\"}'::jsonb as doc";
    let json = project.kiseri(&["sql", query, "--json"]).ok();
    assert!(json.stdout.starts_with("[{\"sorted_at\":\"20"), "{}", json.stdout);
    let rest = &json.stdout[json.stdout.find(",\"ts\"").unwrap()..];
    assert_eq!(
        rest,
        ",\"ts\":\"2026-12-14T05:30:00Z\",\"dt\":\"2026-12-14T05:30:00\",\"born\":\"1991-07-31\",\"at\":\"05:30:00\",\
         \"id\":\"67e55044-10b1-426f-9247-bb680e5fe0c8\",\"doc\":{\"house\":\"Gryffindor\",\"owls\":[1,2]}}]\n"
    );
    let now = project.kiseri(&["sql", "select now() as sorted_at"]).ok();
    let value = now.lines()[2].to_owned();
    assert!(value.ends_with('Z') && value.contains('T'), "{value}");
    let table = project.kiseri(&["sql", query]).ok();
    assert!(
        table.lines()[2].ends_with(
            "2026-12-14T05:30:00Z  2026-12-14T05:30:00  1991-07-31  05:30:00  67e55044-10b1-426f-9247-bb680e5fe0c8  {\"house\":\"Gryffindor\",\"owls\":[1,2]}"
        ),
        "{}",
        table.stdout
    );
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn seeds_run_in_order_roll_back_a_failure_and_keep_a_function_body_whole() {
    let (project, _database) = project("pg_seed");
    project.write(
        "migrations/00000001_create_wizard_table.sql",
        CREATE_WIZARD
            .replace("integer primary key", "serial primary key")
            .as_str(),
    );
    project.kiseri(&["migration:run"]).ok();
    project.write(
        "seeds/a_function.sql",
        "-- +kiseri-statement-begin\n\
         create or replace function shout(name text) returns text as $$\n\
         begin\n\
         \x20 return upper(name) || '!';\n\
         end;\n\
         $$ language plpgsql;\n\
         -- +kiseri-statement-end\n\
         insert into wizard (first_name) values (shout('Harry'));\n",
    );
    project.write(
        "seeds/b_bad.sql",
        "insert into wizard (first_name) values ('Draco');\ninsert into wizard (nope) values (1);\n",
    );
    project.write("seeds/c_later.sql", "insert into wizard (first_name) values ('Neville');\n");

    let run = project.kiseri(&["seed:run"]).failed();
    assert!(run.stdout.contains("seeded  a_function"), "{}", run.stdout);
    assert!(run.stderr.contains("failed  b_bad  (rolled back)"), "{}", run.stderr);
    assert!(run.stderr.contains("nope"), "{}", run.stderr);
    let names = project
        .kiseri(&["sql", "select first_name from wizard order by id"])
        .ok();
    assert_eq!(names.lines(), ["first_name", "----------", "HARRY!", "(1 row)"]);

    // After the failure, a seed still runs on its own, and the function is replaced, not duplicated.
    project.write("seeds/b_bad.sql", "insert into wizard (first_name) values ('Draco');\n");
    project.kiseri(&["seed:run", "--only", "c_later"]).ok();
    let names = project
        .kiseri(&["sql", "select first_name from wizard order by id"])
        .ok();
    assert_eq!(names.lines()[2..4], ["HARRY!", "Neville"]);
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn run_and_fresh_with_seed_chain_the_seeds() {
    let (project, _database) = project("pg_seed_flag");
    project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
    project.write(
        "seeds/a_first.sql",
        "insert into wizard (id, first_name) values (1, 'Harry');\n",
    );
    let run = project.kiseri(&["migration:run", "--seed"]).ok();
    assert!(run.stdout.contains("seeded  a_first"), "{}", run.stdout);
    let fresh = project.kiseri(&["migration:fresh", "--seed"]).ok();
    assert!(fresh.stdout.contains("seeded  a_first"), "{}", fresh.stdout);
    let names = project.kiseri(&["sql", "select first_name from wizard"]).ok();
    assert_eq!(names.lines()[2], "Harry");
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn sslmode_picks_the_connection_and_a_mode_that_is_not_supported_is_refused() {
    let (project, database) = project("pg_sslmode");
    let with = |mode: &str| {
        let joint = if database.url.contains('?') { '&' } else { '?' };
        format!("{}{joint}sslmode={mode}", database.url)
    };
    let ssl = "select ssl from pg_stat_ssl where pid = pg_backend_pid()";

    // `disable` never encrypts, and `prefer` falls back to plain when the server has no TLS.
    let plain = project.kiseri(&["--database-url", &with("disable"), "sql", ssl]).ok();
    assert!(plain.stdout.contains("false"), "{}", plain.stdout);
    project
        .kiseri(&["--database-url", &with("prefer"), "sql", "select 1"])
        .ok();

    // `verify-ca` is a TLS mode: against a server without TLS it fails the handshake, as `require` does.
    let ca = project
        .kiseri(&["--database-url", &with("verify-ca"), "sql", "select 1"])
        .failed();
    assert!(ca.stderr.contains("does not support TLS"), "{}", ca.stderr);

    // A root file that is not there fails with its path, not the URL.
    let rooted = project
        .kiseri(&[
            "--database-url",
            &format!("{}&sslrootcert=ca.pem", with("require")),
            "sql",
            "select 1",
        ])
        .failed();
    assert!(rooted.stderr.contains("ca.pem"), "{}", rooted.stderr);
    assert!(!rooted.stderr.contains(&database.url), "{}", rooted.stderr);

    for mode in ["allow", "bogus"] {
        let refused = project
            .kiseri(&["--database-url", &with(mode), "sql", "select 1"])
            .failed();
        assert!(refused.stderr.contains("not supported"), "{}", refused.stderr);
        assert!(!refused.stderr.contains(&database.url), "{}", refused.stderr);
    }
}

// The module name is the filter the recipes use to run or skip these tests.
mod pgbouncer {
    use super::{CREATE_WIZARD, Project};

    /// On the database of `PGBOUNCER_URL` itself, and reading only: the pooler keeps its server
    /// connections open, so a scratch database could not be dropped.
    #[test]
    #[ignore = "needs PGBOUNCER_URL (just test-pgbouncer)"]
    fn queries_and_the_status_work_through_a_pooler() {
        let url = std::env::var("PGBOUNCER_URL").expect("PGBOUNCER_URL must point at a PgBouncer");
        let project = Project::with_url("pg_pooler", &url);
        project.write(
            "kiseri.toml",
            &format!("database_url = \"{url}\"\ntransaction_pooler = true\n[migrations]\ntable = \"kiseri_cli_pooler_probe\"\n"),
        );
        project.write("migrations/00000001_create_wizard_table.sql", CREATE_WIZARD);
        for _ in 0..3 {
            let run = project.kiseri(&["sql", "select 'Hedwig' as owl"]).ok();
            assert!(run.stdout.contains("Hedwig"), "{}", run.stdout);
        }
        let status = project.kiseri(&["migration:status"]).ok();
        assert!(status.stdout.contains("pending"), "{}", status.stdout);
        let run = project.kiseri(&["migration:run"]).failed();
        assert!(run.stderr.contains("transaction pooler"), "{}", run.stderr);
    }
}
