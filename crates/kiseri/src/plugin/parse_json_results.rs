//! Mirrors Kysely's `plugin/parse-json-results/`.

use serde_json::Value as Json;

use super::Plugin;
use crate::driver::QueryResult;
use crate::query_id::QueryId;
use crate::row::Row;
use crate::value::Value;

/// Turns the JSON text a database returns into [`Value::Json`], as Kysely's `ParseJSONResultsPlugin`
/// does.
///
/// SQLite has no JSON type: `json_object` and `json_group_array` return text, so a nested row read
/// through [`kiseri_sqlite::helpers`](https://docs.rs/kiseri-sqlite) arrives as a `Value::Text`.
/// The plugin parses each text value that starts with `{` and ends with `}`, or starts with `[`
/// and ends with `]`, and keeps the text when it does not parse. It reads inside the parsed value
/// too: a string in it that looks like JSON is parsed in turn, and so are such strings in a
/// `Value::Json` the driver decoded itself.
///
/// Needs the `json` feature.
///
/// ```
/// use kiseri::driver::QueryResult;
/// use kiseri::plugin::{ParseJsonResults, Plugin};
/// use kiseri::{QueryId, Row, Value};
/// use std::sync::Arc;
///
/// let columns: Arc<[String]> = Arc::from(["pets".to_owned()]);
/// let row = Row::new(columns, vec![Value::from(r#"[{"name":"Hedwig"}]"#)]);
/// let result = QueryResult { rows: vec![row], ..Default::default() };
///
/// let result = ParseJsonResults::new().transform_result(QueryId::new(), result);
/// assert_eq!(result.rows[0].values()[0], Value::Json(serde_json::json!([{"name": "Hedwig"}])));
/// ```
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct ParseJsonResults;

impl ParseJsonResults {
    /// Creates the plugin.
    ///
    /// Since v0.1.0.
    pub fn new() -> Self {
        Self
    }
}

fn maybe_json(text: &str) -> bool {
    (text.starts_with('{') && text.ends_with('}')) || (text.starts_with('[') && text.ends_with(']'))
}

/// Parses a string that looks like JSON; `None` leaves it as text.
fn parse_text(text: &str) -> Option<Json> {
    if !maybe_json(text) {
        return None;
    }
    serde_json::from_str(text).ok().map(parse_inside)
}

fn parse_inside(json: Json) -> Json {
    match json {
        Json::String(text) => parse_text(&text).unwrap_or(Json::String(text)),
        Json::Array(items) => Json::Array(items.into_iter().map(parse_inside).collect()),
        Json::Object(entries) => Json::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key, parse_inside(value)))
                .collect(),
        ),
        other => other,
    }
}

impl Plugin for ParseJsonResults {
    fn transform_result(&self, _query_id: QueryId, mut result: QueryResult) -> QueryResult {
        result.rows = result
            .rows
            .into_iter()
            .map(|row| {
                let (columns, values) = row.into_parts();
                let values = values
                    .into_iter()
                    .map(|value| match value {
                        Value::Text(text) => parse_text(&text).map_or(Value::Text(text), Value::Json),
                        Value::Json(json) => Value::Json(parse_inside(json)),
                        other => other,
                    })
                    .collect();
                Row::new(columns, values)
            })
            .collect();
        result
    }
}
