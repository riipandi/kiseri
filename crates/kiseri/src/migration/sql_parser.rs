//! Splits a SQL migration file into statements.
//!
//! The format is goose's with `kiseri` as the marker name: `-- +kiseri Up` and `-- +kiseri Down`
//! open the two sections, `-- +kiseri NO TRANSACTION` opts out of the transaction,
//! `-- +kiseri StatementBegin` and `StatementEnd` wrap a statement that holds semicolons (a
//! Postgres function body). Outside such a block a statement ends at a line whose last word,
//! before any `--` comment, ends with `;`. The scan is by line, so a line that ends a string
//! literal or a `$$` body with `;` splits a statement in two; wrap it in a block.

use super::MigrationError;

/// The statements of one file, in file order.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ParsedSql {
    pub(crate) up: Vec<String>,
    pub(crate) down: Vec<String>,
    pub(crate) transaction: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Start,
    Up,
    UpBlock,
    Down,
    DownBlock,
}

enum Marker {
    Up,
    Down,
    StatementBegin,
    StatementEnd,
    NoTransaction,
}

const MARKER: &str = "+kiseri";

fn marker(file: &str, line_number: usize, line: &str) -> Result<Marker, MigrationError> {
    let fail = |message: String| MigrationError::Parse {
        file: file.to_owned(),
        line: line_number,
        message,
    };
    if line.starts_with([' ', '\t']) {
        return Err(fail(format!("`{line}` must start at the first column")));
    }
    let rest = line.replace("--", "");
    let Some((before, after)) = rest.split_once(MARKER) else {
        return Err(fail(format!("`{line}` is not a marker")));
    };
    if !before.trim().is_empty() || after.contains(MARKER) {
        return Err(fail(format!("`{line}` is not a marker")));
    }
    let name = after.trim();
    let known = [
        ("up", Marker::Up),
        ("down", Marker::Down),
        ("statementbegin", Marker::StatementBegin),
        ("statementend", Marker::StatementEnd),
        ("no transaction", Marker::NoTransaction),
    ];
    known
        .into_iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(_, marker)| marker)
        .ok_or_else(|| {
            fail(if name.is_empty() {
                String::from("empty marker; expected Up, Down, NO TRANSACTION, StatementBegin, or StatementEnd")
            } else {
                format!("unknown marker `{name}`; expected Up, Down, NO TRANSACTION, StatementBegin, or StatementEnd")
            })
        })
}

/// Whether the last word before a `--` comment ends with `;`.
fn ends_with_semicolon(line: &str) -> bool {
    line.split_whitespace()
        .take_while(|word| !word.starts_with("--"))
        .last()
        .is_some_and(|word| word.ends_with(';'))
}

pub(crate) fn parse_sql(file: &str, text: &str) -> Result<ParsedSql, MigrationError> {
    parse(file, text, false)
}

/// Splits a SQL script into statements, the way a migration's `Up` section is split. There are no
/// sections: the whole text is one list of statements, so a file needs none of the `-- +kiseri`
/// markers, such as a seed file that only inserts rows. A statement ends at a line whose last word,
/// before a `--` comment, ends with `;`, and `-- +kiseri StatementBegin` and `StatementEnd` wrap a
/// statement that holds semicolons, such as a Postgres function body. The `Up`, `Down`, and
/// `NO TRANSACTION` markers are errors here, since a script has no sections and the caller decides
/// whether it runs in a transaction. The scan is by line, so a line that ends a string literal or
/// a `$$` body with `;` splits a statement in two; wrap it in a block.
///
/// An empty text has no statements. The error is [`MigrationError::Parse`] with an empty `file`
/// and the 1-based line.
///
/// ```
/// use kiseri::migration::split_statements;
///
/// let statements = split_statements(
///     "insert into house (name) values ('Gryffindor');\n\
///      -- +kiseri StatementBegin\n\
///      create function sort_wizard() returns trigger as $$\n\
///      begin return new; end;\n\
///      $$ language plpgsql;\n\
///      -- +kiseri StatementEnd\n",
/// )?;
/// assert_eq!(statements.len(), 2);
/// assert!(statements[1].starts_with("create function"));
/// # Ok::<(), kiseri::migration::MigrationError>(())
/// ```
///
/// Since v0.1.0.
pub fn split_statements(text: &str) -> Result<Vec<String>, MigrationError> {
    parse("", text, true).map(|parsed| parsed.up)
}

/// `script` starts inside an `Up` section and refuses the section markers.
fn parse(file: &str, text: &str, script: bool) -> Result<ParsedSql, MigrationError> {
    let fail = |line: usize, message: &str| MigrationError::Parse {
        file: file.to_owned(),
        line,
        message: message.to_owned(),
    };
    let mut parsed = ParsedSql {
        transaction: true,
        ..ParsedSql::default()
    };
    let mut state = if script { State::Up } else { State::Start };
    let mut buffer = String::new();
    // The line the text in `buffer` began on, to point at an unfinished statement.
    let mut buffer_line = 0;
    let mut last_line = 1;
    let mut block_line = 0;

    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        last_line = number;
        if state == State::Start && line.trim().is_empty() {
            continue;
        }
        if line.trim_start().starts_with("--") && line.contains(MARKER) {
            let found = marker(file, number, line)?;
            if script && matches!(found, Marker::Up | Marker::Down | Marker::NoTransaction) {
                return Err(fail(
                    number,
                    "a script has no sections: remove the `Up`, `Down`, or `NO TRANSACTION` marker",
                ));
            }
            match found {
                Marker::Up => {
                    if state != State::Start {
                        return Err(fail(number, "duplicate `-- +kiseri Up` marker"));
                    }
                    state = State::Up;
                }
                Marker::Down => match state {
                    State::Up => {
                        if !buffer.trim().is_empty() {
                            return Err(fail(
                                buffer_line,
                                "unfinished statement before `-- +kiseri Down`: missing `;`",
                            ));
                        }
                        buffer.clear();
                        state = State::Down;
                    }
                    State::Start => return Err(fail(number, "the file must start with `-- +kiseri Up`")),
                    State::Down | State::DownBlock => return Err(fail(number, "duplicate `-- +kiseri Down` marker")),
                    State::UpBlock => return Err(fail(number, "`-- +kiseri Down` inside a StatementBegin block")),
                },
                Marker::StatementBegin => {
                    state = match state {
                        State::Up => State::UpBlock,
                        State::Down => State::DownBlock,
                        State::Start => {
                            return Err(fail(number, "`-- +kiseri StatementBegin` must come after Up or Down"));
                        }
                        State::UpBlock | State::DownBlock => {
                            return Err(fail(number, "`-- +kiseri StatementBegin` inside a block"));
                        }
                    };
                    if !buffer.trim().is_empty() {
                        return Err(fail(buffer_line, "unfinished statement before `-- +kiseri StatementBegin`"));
                    }
                    buffer.clear();
                    block_line = number;
                }
                Marker::StatementEnd => {
                    let target = match state {
                        State::UpBlock => {
                            state = State::Up;
                            &mut parsed.up
                        }
                        State::DownBlock => {
                            state = State::Down;
                            &mut parsed.down
                        }
                        _ => return Err(fail(number, "`-- +kiseri StatementEnd` without a StatementBegin")),
                    };
                    let statement = buffer.trim();
                    if statement.is_empty() {
                        return Err(fail(block_line, "the StatementBegin block is empty"));
                    }
                    target.push(statement.to_owned());
                    buffer.clear();
                }
                Marker::NoTransaction => parsed.transaction = false,
            }
            continue;
        }
        if state == State::Start {
            if line.trim_start().starts_with("--") {
                continue;
            }
            return Err(fail(number, "the file must start with `-- +kiseri Up`"));
        }
        // Comments and blank lines before a statement are dropped; inside one they stay.
        if buffer.is_empty() && (line.trim().is_empty() || line.trim_start().starts_with("--")) {
            continue;
        }
        if buffer.is_empty() {
            buffer_line = number;
        }
        buffer.push_str(line);
        buffer.push('\n');
        let target = match state {
            State::Up if ends_with_semicolon(line) => &mut parsed.up,
            State::Down if ends_with_semicolon(line) => &mut parsed.down,
            _ => continue,
        };
        target.push(buffer.trim().to_owned());
        buffer.clear();
    }

    match state {
        State::Start => Err(fail(last_line, "the file must start with `-- +kiseri Up`")),
        State::UpBlock | State::DownBlock => Err(fail(block_line, "missing `-- +kiseri StatementEnd`")),
        _ if !buffer.trim().is_empty() => Err(fail(buffer_line, "unfinished statement: missing `;`")),
        _ => Ok(parsed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> ParsedSql {
        parse_sql("000001_create_wizard_table.sql", text).expect("the file parses")
    }

    fn error(text: &str) -> (usize, String) {
        match parse_sql("000001_create_wizard_table.sql", text) {
            Err(MigrationError::Parse { line, message, .. }) => (line, message),
            other => panic!("expected a parse error, got {other:?}"),
        }
    }

    #[test]
    fn splits_up_and_down_statements() {
        let parsed = parse(
            "-- +kiseri Up\n\
             create table wizard (id integer primary key, first_name text not null);\n\
             insert into wizard (first_name) values ('Harry');\n\
             \n\
             -- +kiseri Down\n\
             drop table wizard;\n",
        );
        assert_eq!(
            parsed.up,
            [
                "create table wizard (id integer primary key, first_name text not null);",
                "insert into wizard (first_name) values ('Harry');",
            ]
        );
        assert_eq!(parsed.down, ["drop table wizard;"]);
        assert!(parsed.transaction);
    }

    #[test]
    fn a_statement_may_span_lines_and_keep_its_comments() {
        let parsed = parse(
            "-- +kiseri Up\n\
             -- the houses of Hogwarts\n\
             create table house (\n\
             \x20 id integer primary key, -- sorted by the hat\n\
             \x20 name text not null\n\
             );\n",
        );
        assert_eq!(
            parsed.up,
            ["create table house (\n  id integer primary key, -- sorted by the hat\n  name text not null\n);"]
        );
    }

    #[test]
    fn a_trailing_comment_after_the_semicolon_still_ends_the_statement() {
        let parsed = parse("-- +kiseri Up\ninsert into house (name) values ('Ravenclaw'); -- Rowena\n");
        assert_eq!(parsed.up, ["insert into house (name) values ('Ravenclaw'); -- Rowena"]);
    }

    #[test]
    fn a_semicolon_inside_a_comment_does_not_end_a_statement() {
        let parsed = parse("-- +kiseri Up\nselect 1 -- not the end;\n, 2;\n");
        assert_eq!(parsed.up, ["select 1 -- not the end;\n, 2;"]);
    }

    #[test]
    fn no_transaction_marker_turns_the_transaction_off_anywhere() {
        let top = parse("-- +kiseri NO TRANSACTION\n-- +kiseri Up\nselect 1;\n");
        assert!(!top.transaction);
        let after_up = parse("-- +kiseri Up\n-- +kiseri NO TRANSACTION\nselect 1;\n");
        assert!(!after_up.transaction);
    }

    #[test]
    fn markers_match_case_insensitively() {
        let parsed = parse("-- +kiseri up\nselect 1;\n-- +kiseri DOWN\nselect 2;\n");
        assert_eq!((parsed.up.len(), parsed.down.len()), (1, 1));
    }

    #[test]
    fn a_function_body_runs_as_one_statement_inside_a_block() {
        let parsed = parse(
            "-- +kiseri Up\n\
             -- +kiseri StatementBegin\n\
             create function sort_wizard() returns trigger as $$\n\
             begin\n\
             \x20 new.house_id := 1;\n\
             \x20 return new;\n\
             end;\n\
             $$ language plpgsql;\n\
             -- +kiseri StatementEnd\n\
             create trigger sort_wizard before insert on wizard for each row execute function sort_wizard();\n\
             -- +kiseri Down\n\
             -- +kiseri StatementBegin\n\
             drop function sort_wizard();\n\
             -- +kiseri StatementEnd\n",
        );
        assert_eq!(parsed.up.len(), 2);
        assert!(parsed.up[0].starts_with("create function sort_wizard()"));
        assert!(parsed.up[0].contains("return new;\nend;\n$$ language plpgsql;"));
        assert!(parsed.up[1].starts_with("create trigger"));
        assert_eq!(parsed.down, ["drop function sort_wizard();"]);
    }

    #[test]
    fn a_file_without_down_has_no_down_statements() {
        let parsed = parse("-- +kiseri Up\nselect 1;\n");
        assert!(parsed.down.is_empty());
    }

    #[test]
    fn a_file_without_up_is_an_error() {
        assert!(error("select 1;\n").1.contains("must start with `-- +kiseri Up`"));
        assert!(error("").1.contains("must start with `-- +kiseri Up`"));
        assert!(
            error("-- +kiseri Down\nselect 1;\n")
                .1
                .contains("must start with `-- +kiseri Up`")
        );
    }

    #[test]
    fn an_unclosed_block_names_the_line_it_began_on() {
        let (line, message) = error("-- +kiseri Up\nselect 1;\n-- +kiseri StatementBegin\ncreate function f();\n");
        assert_eq!(line, 3);
        assert!(message.contains("StatementEnd"));
    }

    #[test]
    fn a_statement_end_without_a_begin_is_an_error() {
        assert!(
            error("-- +kiseri Up\n-- +kiseri StatementEnd\n")
                .1
                .contains("without a StatementBegin")
        );
    }

    #[test]
    fn a_statement_begin_before_up_is_an_error() {
        assert!(error("-- +kiseri StatementBegin\n").1.contains("after Up or Down"));
    }

    #[test]
    fn a_missing_semicolon_names_the_statement_line() {
        let (line, message) = error("-- +kiseri Up\nselect 1;\nselect 2\n");
        assert_eq!(line, 3);
        assert!(message.contains("missing `;`"));
        let (line, _) = error("-- +kiseri Up\nselect 1\n-- +kiseri Down\nselect 2;\n");
        assert_eq!(line, 2);
    }

    #[test]
    fn an_unknown_marker_is_an_error() {
        let (line, message) = error("-- +kiseri Up\nselect 1;\n-- +kiseri Sideways\n");
        assert_eq!(line, 3);
        assert!(message.contains("unknown marker `Sideways`"));
        assert!(error("-- +kiseri\n").1.contains("empty marker"));
    }

    #[test]
    fn an_indented_marker_is_an_error() {
        assert!(error("-- +kiseri Up\n  -- +kiseri Down\n").1.contains("first column"));
    }

    #[test]
    fn a_duplicate_up_or_down_is_an_error() {
        assert!(error("-- +kiseri Up\n-- +kiseri Up\n").1.contains("duplicate"));
        assert!(
            error("-- +kiseri Up\n-- +kiseri Down\n-- +kiseri Down\n")
                .1
                .contains("duplicate")
        );
    }

    #[test]
    fn a_script_is_one_list_of_statements_with_no_markers() {
        let statements = split_statements(
            "-- the houses of Hogwarts\n\
             insert into house (name) values ('Gryffindor');\n\
             \n\
             insert into house (name)\n\
             values ('Slytherin'); -- Salazar\n\
             -- +kiseri StatementBegin\n\
             create function sort_wizard() returns trigger as $$\n\
             begin return new; end;\n\
             $$ language plpgsql;\n\
             -- +kiseri StatementEnd\n",
        )
        .unwrap();
        assert_eq!(
            statements,
            [
                "insert into house (name) values ('Gryffindor');",
                "insert into house (name)\nvalues ('Slytherin'); -- Salazar",
                "create function sort_wizard() returns trigger as $$\nbegin return new; end;\n$$ language plpgsql;",
            ]
        );
        assert_eq!(split_statements("").unwrap(), Vec::<String>::new());
        assert_eq!(split_statements("-- nothing yet\n\n").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_script_reports_the_line_of_a_problem() {
        fn line(text: &str) -> (usize, String) {
            match split_statements(text) {
                Err(MigrationError::Parse { line, message, .. }) => (line, message),
                other => panic!("expected a parse error, got {other:?}"),
            }
        }
        assert_eq!(line("select 1;\nselect 2\n").0, 2);
        assert_eq!(line("select 1;\n-- +kiseri StatementBegin\nselect 2;\n").0, 2);
        for marker in ["Up", "Down", "NO TRANSACTION"] {
            let (number, message) = line(&format!("select 1;\n-- +kiseri {marker}\nselect 2;\n"));
            assert_eq!(number, 2, "{marker}");
            assert!(message.contains("a script has no sections"), "{message}");
        }
        assert!(line("-- +kiseri StatementEnd\n").1.contains("without a StatementBegin"));
    }

    #[test]
    fn crlf_line_endings_parse_like_lf() {
        let parsed = parse("-- +kiseri Up\r\nselect 1;\r\n-- +kiseri Down\r\nselect 2;\r\n");
        assert_eq!(
            (parsed.up, parsed.down),
            (vec!["select 1;".to_owned()], vec!["select 2;".to_owned()])
        );
    }
}
