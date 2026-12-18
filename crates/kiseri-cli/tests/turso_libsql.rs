//! The `turso` and `libsql` features, run as the built binary: a Turso file under the temp dir, and
//! the refusals of a libSQL URL, which need no server.

#![cfg(any(feature = "turso", feature = "libsql"))]

mod common;

use common::Project;

#[cfg(feature = "turso")]
#[test]
fn a_turso_file_migrates_answers_a_query_and_drops() {
    let project = Project::with_url("turso_file", "turso:hogwarts.db");
    project.write(
        "migrations/00000001_create_house.sql",
        "-- +kiseri-up\ncreate table house (id integer primary key, name text not null);\n-- +kiseri-down\ndrop table house;\n",
    );
    project.kiseri(&["database:create"]).ok();
    assert!(project.exists("hogwarts.db"));
    project.kiseri(&["migration:run"]).ok();
    project
        .kiseri(&["sql", "insert into house (name) values ('Ravenclaw')"])
        .ok();
    let run = project.kiseri(&["sql", "select name from house"]).ok();
    assert_eq!(run.lines(), ["name", "---------", "Ravenclaw", "(1 row)"]);
    project.kiseri(&["database:drop"]).ok();
    assert!(!project.exists("hogwarts.db"));
}

#[cfg(feature = "turso")]
#[test]
fn an_in_memory_turso_database_cannot_be_created() {
    let project = Project::with_url("turso_memory", "turso::memory:");
    let run = project.kiseri(&["database:create"]).failed();
    assert!(run.stderr.contains("turso::memory:"), "{}", run.stderr);
    assert_eq!(project.kiseri(&["sql", "select 1 as one"]).ok().lines()[0], "one");
}

#[cfg(feature = "libsql")]
#[test]
fn a_libsql_url_refuses_the_database_commands_and_tls_and_never_prints_its_token() {
    let project = Project::with_url("libsql_refusals", "http://127.0.0.1:1?authToken=Horcrux");
    for command in ["database:create", "database:drop", "database:reset"] {
        let run = project.kiseri(&[command]).failed();
        assert!(run.stderr.contains("a libSQL database"), "{}", run.stderr);
        assert!(!run.stderr.contains("Horcrux") && !run.stdout.contains("Horcrux"));
    }
    let tls = project
        .kiseri(&[
            "--database-url",
            "libsql://hogwarts.turso.io?authToken=Horcrux",
            "migration:status",
        ])
        .failed();
    assert!(
        tls.stderr.contains("need TLS") && !tls.stderr.contains("Horcrux"),
        "{}",
        tls.stderr
    );
    // Nothing listens on port 1: the error is a connection failure that does not echo the token.
    let unreachable = project.kiseri(&["sql", "select 1"]).failed();
    assert!(!unreachable.stderr.contains("Horcrux"), "{}", unreachable.stderr);
}
