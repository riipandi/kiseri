//! The `duckdb` feature, run as the built binary: a DuckDB file under the temp dir, from `database:create`
//! to `database:drop`.

#![cfg(feature = "duckdb")]

mod common;

use common::Project;

const MIGRATION: &str = "-- +kiseri-up\ncreate sequence house_id_seq start 1;\ncreate table house (id integer primary key default nextval('house_id_seq'), name varchar not null);\n-- +kiseri-down\ndrop table house;\ndrop sequence house_id_seq;\n";

#[test]
fn a_duckdb_file_is_created_migrated_queried_rolled_back_and_dropped() {
    let project = Project::with_url("duckdb_file", "duckdb:hogwarts.db");
    project.write("migrations/00000001_create_house.sql", MIGRATION);
    project.kiseri(&["database:create"]).ok();
    assert!(project.exists("hogwarts.db"));
    assert!(
        project
            .kiseri(&["database:create"])
            .failed()
            .stderr
            .contains("hogwarts.db")
    );
    project.kiseri(&["migration:run"]).ok();
    project
        .kiseri(&["sql", "insert into house (name) values ('Ravenclaw')"])
        .ok();
    let run = project.kiseri(&["sql", "select id, name from house"]).ok();
    assert_eq!(run.lines()[1..], ["--  ---------", "1   Ravenclaw", "(1 row)"]);
    project.kiseri(&["migration:rollback"]).ok();
    let run = project
        .kiseri(&[
            "sql",
            "select count(*) as n from duckdb_tables() where table_name = 'house'",
        ])
        .ok();
    assert_eq!(run.lines()[2], "0");
    project.kiseri(&["database:drop"]).ok();
    assert!(!project.exists("hogwarts.db") && !project.exists("hogwarts.db.wal"));
}

#[test]
fn an_in_memory_duckdb_database_cannot_be_created_or_dropped() {
    let project = Project::with_url("duckdb_memory", "duckdb::memory:");
    for command in ["database:create", "database:drop"] {
        let run = project.kiseri(&[command]).failed();
        assert!(run.stderr.contains("duckdb::memory:"), "{}", run.stderr);
    }
    assert_eq!(project.kiseri(&["sql", "select 1 as one"]).ok().lines()[0], "one");
}

#[test]
fn a_file_that_is_not_a_duckdb_database_is_never_dropped() {
    let project = Project::with_url("duckdb_foreign", "duckdb:notes.db");
    project.write("notes.db", "the Marauder's Map");
    let run = project.kiseri(&["database:drop"]).failed();
    assert!(run.stderr.contains("not a DuckDB database file"), "{}", run.stderr);
    assert!(project.exists("notes.db"));
}
