//! Sends values to the server: as typed parameters beside the SQL, or as rows of data behind an
//! `insert`.

use kiseri::operation_node::{ExpressionNode, InsertQueryNode, RawNode, RootNode, ValuesItemNode};
use kiseri::query_compiler::QueryCompiler;
use kiseri::sql::AssertSqlSafe;
use kiseri::{CompiledQuery, Result, Value};

use crate::ClickhouseQueryCompiler;
use crate::dialect::parameter_type;
use crate::error::invalid;

/// Refuses a value of a variant `kiseri` has through a feature this crate leaves off. The driver
/// asks before it turns any value into text.
pub(crate) fn check_features(values: &[Value]) -> Result<()> {
    let known = |value: &Value| match value {
        Value::Null | Value::Bool(_) | Value::I64(_) | Value::F64(_) | Value::Text(_) | Value::Bytes(_) => true,
        #[cfg(feature = "json")]
        Value::Json(_) => true,
        #[cfg(feature = "uuid")]
        Value::Uuid(_) => true,
        #[cfg(feature = "jiff")]
        Value::Date(_) | Value::Time(_) | Value::DateTime(_) | Value::Timestamp(_) => true,
        #[allow(unreachable_patterns)]
        _ => false,
    };
    if values.iter().all(known) {
        Ok(())
    } else {
        Err(invalid(
            "this value needs the matching feature of kiseri-clickhouse (json, uuid, or jiff)",
        ))
    }
}

/// The text of a value, before any escaping. A date and time is written in UTC, as its parameter
/// type says. Bytes have none here: only [`parameter`] sends them.
fn text(value: &Value) -> String {
    match value {
        Value::Null | Value::Bytes(_) => String::new(),
        Value::Bool(value) => value.to_string(),
        Value::I64(value) => value.to_string(),
        Value::F64(value) if value.is_nan() => "nan".to_owned(),
        Value::F64(value) => value.to_string(),
        Value::Text(value) => value.clone(),
        #[cfg(feature = "json")]
        Value::Json(value) => value.to_string(),
        #[cfg(feature = "uuid")]
        Value::Uuid(value) => value.to_string(),
        #[cfg(feature = "jiff")]
        Value::Date(value) => value.to_string(),
        #[cfg(feature = "jiff")]
        Value::Time(value) => value.to_string(),
        #[cfg(feature = "jiff")]
        Value::DateTime(value) => value.strftime("%Y-%m-%d %H:%M:%S%.6f").to_string(),
        #[cfg(feature = "jiff")]
        Value::Timestamp(value) => value.strftime("%Y-%m-%d %H:%M:%S%.6f").to_string(),
        // `check_features` has refused it.
        #[allow(unreachable_patterns)]
        _ => String::new(),
    }
}

/// `value` as the server reads a parameter: in its tab-separated escaping, where a bare tab or line
/// end would end the value. A byte that is not part of UTF-8 text is written `\xff`.
pub(crate) fn parameter(value: &Value) -> String {
    match value {
        Value::Null => "\\N".to_owned(),
        Value::Bytes(bytes) => escape(bytes),
        value => escape(text(value).as_bytes()),
    }
}

fn escape(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\0' => out.push_str("\\0"),
                c => out.push(c),
            }
        }
        for byte in chunk.invalid() {
            out.push_str(&format!("\\x{byte:02x}"));
        }
    }
    out
}

/// An `insert` whose rows travel as data, which has no limit on the number of values.
pub(crate) struct RowInsert {
    pub(crate) sql: String,
    /// One JSON array per line.
    pub(crate) data: Vec<u8>,
    pub(crate) rows: u64,
}

/// The [`RowInsert`] for `query`, when it is an `insert` of bound values and nothing else: no
/// `default`, no expression, and no bytes, which JSON cannot hold.
///
/// The rows go through the `input` function, which gives every column the type its values have as
/// parameters. The server then converts them as it converts a parameter. Read straight into the
/// table, a null becomes `0` in a number column with no error, and a time goes into a column with a
/// time zone as if it were written in that zone.
pub(crate) fn row_insert(query: &CompiledQuery) -> Result<Option<RowInsert>> {
    let RootNode::Insert(node) = &query.query else {
        return Ok(None);
    };
    let Some(rows) = plain_rows(node) else {
        return Ok(None);
    };
    let width = rows[0].len();
    let columns: Vec<Column> = (0..width)
        .map(|index| Column::of(rows.iter().map(|row| &row[index])))
        .collect();

    let mut structure = String::new();
    for (index, column) in columns.iter().enumerate() {
        if index > 0 {
            structure.push_str(", ");
        }
        // The types are this crate's own names, so the quotes are all there is to escape.
        let name = column.name.replace('\'', "\\'");
        structure.push_str(&match column.nullable {
            true => format!("c{} Nullable({name})", index + 1),
            false => format!("c{} {name}", index + 1),
        });
    }
    let source = format!("select * from input('{structure}') format JSONCompactEachRow");
    let head = InsertQueryNode {
        with: None,
        into: node.into.clone(),
        columns: node.columns.clone(),
        values: None,
        expression: Some(ExpressionNode::Raw(RawNode::new(AssertSqlSafe(source), Vec::new()))),
        on_conflict: None,
        on_duplicate_key: None,
        or_action: None,
        ignore: false,
        replace: false,
        returning: None,
        default_values: false,
        end_modifiers: Vec::new(),
        explain: None,
    };
    let sql = ClickhouseQueryCompiler
        .compile_query(&RootNode::Insert(Box::new(head)), query.query_id)?
        .sql;

    let mut data = String::new();
    for row in &rows {
        for (index, (value, column)) in row.iter().zip(&columns).enumerate() {
            data.push(if index == 0 { '[' } else { ',' });
            json(&mut data, value, column.name);
        }
        data.push_str("]\n");
    }
    Ok(Some(RowInsert {
        sql,
        data: data.into_bytes(),
        rows: rows.len() as u64,
    }))
}

fn plain_rows(node: &InsertQueryNode) -> Option<Vec<&[Value]>> {
    if node.with.is_some()
        || node.expression.is_some()
        || node.on_conflict.is_some()
        || node.on_duplicate_key.is_some()
        || node.or_action.is_some()
        || node.ignore
        || node.replace
        || node.returning.is_some()
        || node.default_values
        || !node.end_modifiers.is_empty()
        || node.explain.is_some()
    {
        return None;
    }
    let rows = node
        .values
        .as_ref()?
        .values
        .iter()
        .map(|row| match row {
            ValuesItemNode::PrimitiveValueList(row) => Some(row.values.as_slice()),
            ValuesItemNode::ValueList(_) => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let width = rows.first()?.len();
    let plain = |row: &&[Value]| row.len() == width && !row.iter().any(|value| matches!(value, Value::Bytes(_)));
    (width > 0 && rows.iter().all(plain)).then_some(rows)
}

/// The type of one column of the rows: the one its values share, or `String` when they differ.
struct Column {
    name: &'static str,
    nullable: bool,
}

impl Column {
    fn of<'a>(values: impl Iterator<Item = &'a Value>) -> Self {
        let mut name = None;
        let mut nullable = false;
        for value in values {
            if matches!(value, Value::Null) {
                nullable = true;
                continue;
            }
            let data_type = parameter_type(value);
            name = Some(match name {
                Some(name) if name != data_type => "String",
                _ => data_type,
            });
        }
        Self {
            name: name.unwrap_or("String"),
            nullable,
        }
    }
}

/// Appends `value` as JSON for a column of type `data_type`.
fn json(out: &mut String, value: &Value, data_type: &str) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(_) | Value::I64(_) if data_type != "String" => out.push_str(&text(value)),
        Value::F64(number) if number.is_finite() && data_type != "String" => out.push_str(&text(value)),
        value => {
            out.push('"');
            for c in text(value).chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    c if c < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
    }
}

#[cfg(test)]
mod tests {
    use kiseri::Kiseri;

    use super::*;
    use crate::ClickhouseDialect;

    fn db() -> Kiseri {
        Kiseri::new(ClickhouseDialect::compile_only())
    }

    #[test]
    fn a_parameter_escapes_what_would_end_it() {
        assert_eq!(parameter(&Value::from("a\tb\nc\r\\d\0é'")), "a\\tb\\nc\\r\\\\d\\0é'");
        assert_eq!(
            parameter(&Value::from(vec![0xff_u8, b'a', b'\\', 0, 0xc3])),
            "\\xffa\\\\\\0\\xc3"
        );
        assert_eq!(parameter(&Value::Null), "\\N");
        assert_eq!(parameter(&Value::from("\\N")), "\\\\N");
        assert_eq!(parameter(&Value::from(f64::NAN)), "nan");
        assert_eq!(parameter(&Value::from(f64::NEG_INFINITY)), "-inf");
        assert_eq!(parameter(&Value::from(-0.5)), "-0.5");
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn a_time_is_sent_in_utc_with_six_digits() {
        let instant: jiff::Timestamp = "1998-05-02T23:59:58.1234567+02:00".parse().unwrap();
        assert_eq!(parameter(&Value::from(instant)), "1998-05-02 21:59:58.123456");
        assert_eq!(parameter(&Value::from(jiff::civil::date(1998, 5, 2))), "1998-05-02");
    }

    // The conformance suite turns the features of `kiseri` on, whatever this crate's are.
    #[cfg(not(feature = "uuid"))]
    #[test]
    fn a_value_whose_feature_is_off_is_refused() {
        let values = [Value::from(1), Value::Uuid(uuid::Uuid::nil())];
        assert!(check_features(&values[..1]).is_ok());
        let error = check_features(&values).unwrap_err();
        assert!(error.to_string().contains("feature of kiseri-clickhouse"), "{error}");
    }

    #[test]
    fn rows_of_plain_values_become_typed_data() {
        let query = db()
            .insert_into("wizard")
            .values(vec![
                vec![
                    ("name", Value::from("O'Brien \"\\\n")),
                    ("age", 17.into()),
                    ("score", 1.5.into()),
                ],
                vec![("name", "Luna".into()), ("age", Value::Null), ("score", 2.into())],
            ])
            .compile()
            .unwrap();
        let insert = row_insert(&query).unwrap().unwrap();
        assert_eq!(
            insert.sql,
            "insert into \"wizard\" (\"name\", \"age\", \"score\") select * from input('c1 String, c2 Nullable(Int64), \
             c3 String') format JSONCompactEachRow"
        );
        assert_eq!(
            String::from_utf8(insert.data).unwrap(),
            "[\"O'Brien \\\"\\\\\\u000a\",17,\"1.5\"]\n[\"Luna\",null,\"2\"]\n"
        );
        assert_eq!(insert.rows, 2);
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn the_quotes_of_a_type_are_escaped_in_the_structure() {
        let query = db()
            .insert_into("owl_post")
            .values([("sent_at", Value::from(jiff::Timestamp::UNIX_EPOCH))])
            .compile()
            .unwrap();
        let sql = row_insert(&query).unwrap().unwrap().sql;
        assert!(sql.contains("input('c1 DateTime64(6, \\'UTC\\')')"), "{sql}");
    }

    #[test]
    fn bytes_defaults_and_expressions_stay_parameters() {
        let bytes = db()
            .insert_into("wizard")
            .values([("photo", Value::from(vec![0xff_u8]))])
            .compile()
            .unwrap();
        assert!(row_insert(&bytes).unwrap().is_none());
        let uneven = db()
            .insert_into("wizard")
            .values(vec![
                vec![("name", Value::from("Harry")), ("age", 17.into())],
                vec![("name", "Luna".into())],
            ])
            .compile()
            .unwrap();
        assert!(row_insert(&uneven).unwrap().is_none());
        let select = db().select_from("wizard").select_all().compile().unwrap();
        assert!(row_insert(&select).unwrap().is_none());
    }
}
