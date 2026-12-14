//! `kiseri sql`: runs one statement the user typed and prints its rows or its affected row count.

use std::fmt::Write as _;
use std::io::{self, Write};

use kiseri::driver::QueryResult;
use kiseri::operation_node::{RawNode, RootNode};
use kiseri::sql::AssertSqlSafe;
use kiseri::{Row, Value};

use crate::context::Context;
use crate::error::CliError;

pub(crate) async fn execute(context: &Context, query: &str, json: bool) -> Result<(), CliError> {
    let session = context.open()?;
    // The text is the one the user typed on their own command line, as with `psql -c`; it is
    // never assembled from anything else, so it goes to the database as written.
    let statement = RootNode::Raw(RawNode::new(AssertSqlSafe(query.to_owned()), Vec::new()));
    let result = session.run(&statement).await?;
    let mut out = io::stdout().lock();
    match render(&result, json) {
        Output::Stdout(text) => {
            let _ = write!(out, "{text}");
        }
        Output::Note(note) => {
            let _ = writeln!(io::stderr(), "{note}");
            let _ = writeln!(out, "[]");
        }
    }
    Ok(())
}

enum Output {
    Stdout(String),
    /// A JSON run whose statement returned no rows: stdout keeps the empty array, so a script can
    /// always parse it, and the count goes to stderr.
    Note(String),
}

fn render(result: &QueryResult, json: bool) -> Output {
    match (json, result.rows.is_empty(), result.num_affected_rows) {
        (false, false, _) => Output::Stdout(table(&result.rows)),
        (false, true, Some(changed)) => Output::Stdout(format!("{changed} {} affected\n", plural(changed))),
        (false, true, None) => Output::Stdout("(0 rows)\n".to_owned()),
        (true, false, _) => Output::Stdout(format!("{}\n", json_array(&result.rows))),
        (true, true, Some(changed)) => Output::Note(format!("{changed} {} affected", plural(changed))),
        (true, true, None) => Output::Stdout("[]\n".to_owned()),
    }
}

fn plural(count: u64) -> &'static str {
    if count == 1 { "row" } else { "rows" }
}

/// A cell of the text table. A line break would split a row, so it shows as its escape.
fn cell(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::I64(number) => number.to_string(),
        Value::F64(number) => format!("{number:?}"),
        Value::Text(text) => text.replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t"),
        Value::Bytes(bytes) => hex(bytes),
        // A build of `kiseri` with more value types (json, uuid, jiff) has no case of its own
        // here yet; their `Debug` text is still readable.
        #[allow(unreachable_patterns)]
        other => format!("{other:?}"),
    }
}

/// Binary data as `\x` and lowercase hex, the form Postgres prints a `bytea` in.
fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(2 + bytes.len() * 2);
    text.push_str("\\x");
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// Header, a rule, then the rows, each column padded to its widest cell and separated by two
/// spaces; the last column is not padded.
fn table(rows: &[Row]) -> String {
    let header: Vec<String> = rows.first().map(Row::columns).unwrap_or_default().to_vec();
    let body: Vec<Vec<String>> = rows.iter().map(|row| row.values().iter().map(cell).collect()).collect();
    let widths: Vec<usize> = header
        .iter()
        .enumerate()
        .map(|(column, name)| {
            body.iter()
                .filter_map(|row| row.get(column))
                .chain([name])
                .map(|text| text.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let rule: Vec<String> = widths.iter().map(|width| "-".repeat(*width)).collect();
    let mut out = String::new();
    for line in [&header, &rule].into_iter().chain(&body) {
        for (column, text) in line.iter().enumerate() {
            if column > 0 {
                out.push_str("  ");
            }
            out.push_str(text);
            if column + 1 < widths.len() {
                out.extend(std::iter::repeat_n(' ', widths[column] - text.chars().count()));
            }
        }
        out.push('\n');
    }
    let _ = writeln!(out, "({} {})", rows.len(), plural(rows.len() as u64));
    out
}

/// One JSON array of objects, one per row, with the keys in column order. `serde_json` writes each
/// string and number, so escaping is its job; the objects are joined by hand because its map type
/// sorts keys and merges a column name that repeats.
fn json_array(rows: &[Row]) -> String {
    let objects: Vec<String> = rows
        .iter()
        .map(|row| {
            let members: Vec<String> = row
                .columns()
                .iter()
                .zip(row.values())
                .map(|(name, value)| format!("{}:{}", json_text(name), json_value(value)))
                .collect();
            format!("{{{}}}", members.join(","))
        })
        .collect();
    format!("[{}]", objects.join(","))
}

fn json_text(text: &str) -> String {
    // A string always serializes.
    serde_json::to_string(text).unwrap_or_else(|_| "null".to_owned())
}

fn json_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::I64(number) => number.to_string(),
        // JSON has no NaN or infinity; serde_json writes `null` for them.
        Value::F64(number) => serde_json::to_string(number).unwrap_or_else(|_| "null".to_owned()),
        Value::Text(text) => json_text(text),
        Value::Bytes(bytes) => json_text(&hex(bytes)),
        #[allow(unreachable_patterns)]
        other => json_text(&format!("{other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn rows() -> Vec<Row> {
        let columns: Arc<[String]> = ["first_name", "wand", "photo"].map(String::from).into();
        vec![
            Row::new(
                Arc::clone(&columns),
                vec![
                    Value::Text("Harry".into()),
                    Value::F64(11.5),
                    Value::Bytes(vec![0x01, 0xff]),
                ],
            ),
            Row::new(columns, vec![Value::Null, Value::F64(1.0), Value::Bool(true)]),
        ]
    }

    #[test]
    fn the_table_aligns_its_columns() {
        assert_eq!(
            table(&rows()),
            "first_name  wand  photo\n----------  ----  ------\nHarry       11.5  \\x01ff\nNULL        1.0   true\n(2 rows)\n"
        );
    }

    #[test]
    fn json_keeps_column_order_and_escapes() {
        let columns: Arc<[String]> = ["spell", "a\"b", "wand"].map(String::from).into();
        let row = Row::new(
            columns,
            vec![
                Value::Text("Expecto \"Patronum\"\n".into()),
                Value::I64(-3),
                Value::F64(f64::NAN),
            ],
        );
        assert_eq!(
            json_array(&[row]),
            r#"[{"spell":"Expecto \"Patronum\"\n","a\"b":-3,"wand":null}]"#
        );
        assert_eq!(
            json_array(&rows()),
            r#"[{"first_name":"Harry","wand":11.5,"photo":"\\x01ff"},{"first_name":null,"wand":1.0,"photo":true}]"#
        );
    }

    #[test]
    fn a_statement_without_rows_reports_its_count() {
        let changed = |count| QueryResult {
            num_affected_rows: Some(count),
            ..QueryResult::default()
        };
        let text = |output| match output {
            Output::Stdout(text) => text,
            Output::Note(note) => format!("note: {note}"),
        };
        assert_eq!(text(render(&changed(1), false)), "1 row affected\n");
        assert_eq!(text(render(&changed(0), false)), "0 rows affected\n");
        assert_eq!(text(render(&QueryResult::default(), false)), "(0 rows)\n");
        assert_eq!(text(render(&QueryResult::default(), true)), "[]\n");
        assert_eq!(text(render(&changed(3), true)), "note: 3 rows affected");
    }
}
