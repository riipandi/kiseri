//! `kiseri sql`, run as the built binary against a SQLite file under the temp dir.

#![cfg(feature = "sqlite")]

mod common;

use common::Project;

const SETUP: &str = "create table wizard (id integer primary key, first_name text, wand real, photo blob)";
const FILL: &str = "insert into wizard (first_name, wand, photo) values ('Harry', 11.5, x'01ff'), (NULL, 10, NULL)";

fn filled(name: &str) -> Project {
    let project = Project::sqlite(name);
    project.kiseri(&["sql", SETUP]).ok();
    project.kiseri(&["sql", FILL]).ok();
    project
}

#[test]
fn a_select_prints_an_aligned_table_with_each_kind_of_value() {
    let project = filled("sql_table");
    let run = project.kiseri(&["sql", "select * from wizard order by id"]).ok();
    assert_eq!(
        run.lines(),
        [
            "id  first_name  wand  photo",
            "--  ----------  ----  ------",
            "1   Harry       11.5  \\x01ff",
            "2   NULL        10.0  NULL",
            "(2 rows)",
        ]
    );
}

#[test]
fn json_prints_one_array_of_objects_in_column_order() {
    let project = filled("sql_json");
    let run = project
        .kiseri(&[
            "sql",
            "select first_name, id, wand, photo from wizard order by id",
            "--json",
        ])
        .ok();
    assert_eq!(
        run.stdout,
        "[{\"first_name\":\"Harry\",\"id\":1,\"wand\":11.5,\"photo\":\"\\\\x01ff\"},\
         {\"first_name\":null,\"id\":2,\"wand\":10.0,\"photo\":null}]\n"
    );
}

#[test]
fn a_statement_without_rows_prints_the_affected_row_count() {
    let project = filled("sql_count");
    assert_eq!(
        project.kiseri(&["sql", "update wizard set wand = 1"]).ok().lines(),
        ["2 rows affected"]
    );
    assert_eq!(
        project.kiseri(&["sql", "delete from wizard where id = 1"]).ok().lines(),
        ["1 row affected"]
    );
    assert_eq!(
        project
            .kiseri(&["sql", "select * from wizard where id = 99"])
            .ok()
            .lines(),
        ["(0 rows)"]
    );
    // With --json the count goes to stderr, so stdout stays an array a script can parse.
    let json = project.kiseri(&["sql", "delete from wizard", "--json"]).ok();
    assert_eq!(json.stdout, "[]\n");
    assert_eq!(json.stderr, "1 row affected\n");
}

#[test]
fn a_syntax_error_exits_1_with_the_database_message() {
    let project = filled("sql_error");
    let run = project.kiseri(&["sql", "selct 1"]).failed();
    assert!(run.stdout.is_empty(), "{}", run.stdout);
    assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
    assert!(run.stderr.contains("syntax error"), "{}", run.stderr);
}

#[test]
fn a_missing_database_url_fails_before_running_anything() {
    let project = Project::sqlite("sql_no_url");
    project.write("kiseri.toml", "");
    let run = project.kiseri(&["sql", "select 1"]).failed();
    assert!(run.stderr.contains("no database URL"), "{}", run.stderr);
}
