//! Mirrors Kysely's `plugin/camel-case/`.

use std::sync::Arc;

use super::Plugin;
use crate::driver::QueryResult;
use crate::operation_node::{IdentifierNode, OperationNodeTransformer, RootNode};
use crate::query_id::QueryId;
use crate::row::Row;
use crate::value::Value;

/// Lets code use camelCase names over a snake_case database, as Kysely's `CamelCasePlugin` does:
/// every identifier of a query is snake-cased (`firstName` becomes `first_name`), and every column
/// name of a result is camel-cased (`first_name` becomes `firstName`).
///
/// Only identifiers change: a table, a column, an alias, a schema, a CTE name. Raw SQL, function
/// names, and the members of a JSON path are left as written. With the `json` feature, the keys
/// of a JSON object in a result are camel-cased too, unless
/// [`maintain_nested_object_keys`](Self::maintain_nested_object_keys) is on; register
/// [`ParseJsonResults`](super::ParseJsonResults) before this plugin so a JSON text is an object
/// by the time it runs.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::plugin::CamelCase;
/// use kiseri_sqlite::SqliteDialect;
///
/// let db = Kiseri::new(SqliteDialect::compile_only()).with_plugin(CamelCase::new());
/// let query = db
///     .select_from("spellBook as sb")
///     .select(["sb.spellName", "sb.castBy as caster"])
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     r#"select "sb"."spell_name", "sb"."cast_by" as "caster" from "spell_book" as "sb""#
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone, Debug, Default)]
pub struct CamelCase {
    upper_case: bool,
    underscore_before_digits: bool,
    underscore_between_uppercase_letters: bool,
    maintain_nested_object_keys: bool,
}

impl CamelCase {
    /// Creates the plugin with Kysely's defaults: lower-case snake case, no underscore before a
    /// digit or between capitals.
    ///
    /// Since v0.1.0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes snake-cased identifiers in upper case (`FIRST_NAME`), and reads upper-case result
    /// columns back into camel case.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn upper_case(mut self, enabled: bool) -> Self {
        self.upper_case = enabled;
        self
    }

    /// Puts an underscore before the first digit of a run (`address1` becomes `address_1`).
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn underscore_before_digits(mut self, enabled: bool) -> Self {
        self.underscore_before_digits = enabled;
        self
    }

    /// Puts an underscore between consecutive capitals (`userID` becomes `user_i_d`, not
    /// `user_id`).
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn underscore_between_uppercase_letters(mut self, enabled: bool) -> Self {
        self.underscore_between_uppercase_letters = enabled;
        self
    }

    /// Leaves the keys of a JSON object in a result as the database wrote them. Needs the `json`
    /// feature to matter: without it no result holds a JSON object.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn maintain_nested_object_keys(mut self, enabled: bool) -> Self {
        self.maintain_nested_object_keys = enabled;
        self
    }

    fn snake_case(&self, name: &str) -> String {
        let chars: Vec<char> = name.chars().collect();
        let Some(&first) = chars.first() else {
            return String::new();
        };
        let mut out = String::with_capacity(name.len() + 4);
        out.extend(first.to_lowercase());
        for window in chars.windows(2) {
            let (prev, char) = (window[0], window[1]);
            // An underscore before a digit, only for the first of a run.
            if self.underscore_before_digits && char.is_ascii_digit() && !prev.is_ascii_digit() && !out.ends_with('_') {
                out.push('_');
                out.push(char);
                continue;
            }
            // A capital is a character that has a different lower-case form.
            if is_capital(char) {
                if self.underscore_between_uppercase_letters || !is_capital(prev) {
                    out.push('_');
                }
                out.extend(char.to_lowercase());
            } else {
                out.push(char);
            }
        }
        if self.upper_case { out.to_uppercase() } else { out }
    }

    fn camel_case(&self, name: &str) -> String {
        // Only an all-capitals snake_case name is lowered, so a camelCase name goes through as is.
        let lowered;
        let name = if self.upper_case && name.chars().skip(1).all(|c| c == '_' || c.to_uppercase().eq(Some(c))) {
            lowered = name.to_lowercase();
            &lowered
        } else {
            name
        };
        let mut chars = name.chars();
        let Some(first) = chars.next() else {
            return String::new();
        };
        let mut out = String::with_capacity(name.len());
        out.push(first);
        let mut prev = first;
        for char in chars {
            if char != '_' {
                if prev == '_' {
                    out.extend(char.to_uppercase());
                } else {
                    out.push(char);
                }
            }
            prev = char;
        }
        out
    }

    #[cfg(feature = "json")]
    fn camel_case_json(&self, value: serde_json::Value) -> serde_json::Value {
        use serde_json::Value as Json;
        match value {
            Json::Array(items) => Json::Array(
                items
                    .into_iter()
                    .map(|item| match item {
                        Json::Object(_) => self.camel_case_json(item),
                        other => other,
                    })
                    .collect(),
            ),
            Json::Object(entries) => Json::Object(
                entries
                    .into_iter()
                    .map(|(key, value)| {
                        let value = match value {
                            Json::Array(_) | Json::Object(_) => self.camel_case_json(value),
                            other => other,
                        };
                        (self.camel_case(&key), value)
                    })
                    .collect(),
            ),
            other => other,
        }
    }
}

/// A character with a distinct lower-case form, as Kysely's test `char === upper && upper !== lower`.
fn is_capital(char: char) -> bool {
    char.to_lowercase().ne(Some(char)) && char.to_uppercase().eq(Some(char))
}

struct SnakeCase<'a>(&'a CamelCase);

impl OperationNodeTransformer for SnakeCase<'_> {
    fn transform_identifier(&mut self, node: IdentifierNode) -> IdentifierNode {
        IdentifierNode {
            name: self.0.snake_case(&node.name),
        }
    }
}

impl Plugin for CamelCase {
    fn transform_query(&self, _query_id: QueryId, node: RootNode) -> RootNode {
        SnakeCase(self).transform_root(node)
    }

    fn transform_result(&self, _query_id: QueryId, mut result: QueryResult) -> QueryResult {
        // A driver shares one column list across the rows of a result; map it once for each.
        type Columns = Arc<[String]>;
        let mut mapped: Option<(Columns, Columns)> = None;
        result.rows = result
            .rows
            .into_iter()
            .map(|row| {
                let (columns, values) = row.into_parts();
                let columns = match &mapped {
                    Some((from, to)) if Arc::ptr_eq(from, &columns) => Arc::clone(to),
                    _ => {
                        let to: Columns = columns.iter().map(|name| self.camel_case(name)).collect();
                        mapped = Some((columns, Arc::clone(&to)));
                        to
                    }
                };
                Row::new(columns, self.map_values(values))
            })
            .collect();
        result
    }
}

impl CamelCase {
    #[cfg(feature = "json")]
    fn map_values(&self, values: Vec<Value>) -> Vec<Value> {
        if self.maintain_nested_object_keys {
            return values;
        }
        values
            .into_iter()
            .map(|value| match value {
                Value::Json(json) => Value::Json(self.camel_case_json(json)),
                other => other,
            })
            .collect()
    }

    #[cfg(not(feature = "json"))]
    fn map_values(&self, values: Vec<Value>) -> Vec<Value> {
        let _ = self.maintain_nested_object_keys;
        values
    }
}
