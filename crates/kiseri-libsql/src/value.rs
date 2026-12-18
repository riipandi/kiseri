//! Binding and decoding: Kiseri's `Value` to the five storage classes `libsql` knows.

use std::sync::Arc;

use kiseri::{Error, Result, Value};
use libsql::Value as SqlValue;

/// Converts a parameter to the value `libsql` binds.
///
/// libSQL has no boolean, JSON, UUID, or date storage, as SQLite has none: a boolean binds as `0` or
/// `1`, JSON as text, a UUID as a 16-byte blob, a date, time, or date-time as ISO 8601 text, and a
/// timestamp as RFC 3339 text in UTC (`2026-12-12T12:04:32Z`).
pub(crate) fn to_sql(value: &Value) -> Result<SqlValue> {
    Ok(match value {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
        Value::I64(n) => SqlValue::Integer(*n),
        Value::F64(f) => SqlValue::Real(*f),
        Value::Text(s) => SqlValue::Text(s.clone()),
        Value::Bytes(b) => SqlValue::Blob(b.clone()),
        #[cfg(feature = "json")]
        Value::Json(json) => SqlValue::Text(json.to_string()),
        #[cfg(feature = "uuid")]
        Value::Uuid(uuid) => SqlValue::Blob(uuid.as_bytes().to_vec()),
        #[cfg(feature = "jiff")]
        Value::Date(date) => SqlValue::Text(date.to_string()),
        #[cfg(feature = "jiff")]
        Value::Time(time) => SqlValue::Text(time.to_string()),
        #[cfg(feature = "jiff")]
        Value::DateTime(datetime) => SqlValue::Text(datetime.to_string()),
        #[cfg(feature = "jiff")]
        Value::Timestamp(timestamp) => SqlValue::Text(timestamp.to_string()),
        // Another crate can switch on a `kiseri` feature that this crate's own feature did not
        // forward; that value has no binding here, so it fails instead of binding wrongly. The
        // message leaves the value out: it is a parameter, and a parameter may be a secret.
        #[allow(unreachable_patterns)]
        _ => {
            return Err(Error::Driver(Arc::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "cannot bind a parameter: enable the matching `kiseri-libsql` feature (json, uuid, or jiff)",
            ))));
        }
    })
}

pub(crate) fn to_sql_all(values: &[Value]) -> Result<Vec<SqlValue>> {
    values.iter().map(to_sql).collect()
}

/// Reads one column by its storage class. A date, JSON, or UUID column comes back as text or a
/// blob, and `FromValue` parses those.
pub(crate) fn from_sql(value: SqlValue) -> Value {
    match value {
        SqlValue::Null => Value::Null,
        SqlValue::Integer(n) => Value::I64(n),
        SqlValue::Real(f) => Value::F64(f),
        SqlValue::Text(s) => Value::Text(s),
        SqlValue::Blob(b) => Value::Bytes(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_core_variants() {
        assert_eq!(to_sql(&Value::Bool(true)).unwrap(), SqlValue::Integer(1));
        assert_eq!(to_sql(&Value::Bool(false)).unwrap(), SqlValue::Integer(0));
        assert_eq!(to_sql(&Value::Null).unwrap(), SqlValue::Null);
        assert_eq!(to_sql(&Value::Bytes(vec![1, 2])).unwrap(), SqlValue::Blob(vec![1, 2]));
    }

    #[cfg(feature = "json")]
    #[test]
    fn binds_json_as_text() {
        let json = serde_json::json!({ "wand": "holly" });
        assert_eq!(
            to_sql(&Value::Json(json)).unwrap(),
            SqlValue::Text(r#"{"wand":"holly"}"#.into())
        );
    }

    #[test]
    fn decodes_each_storage_class() {
        assert_eq!(from_sql(SqlValue::Integer(7)), Value::I64(7));
        assert_eq!(from_sql(SqlValue::Real(1.5)), Value::F64(1.5));
        assert_eq!(from_sql(SqlValue::Text("Hedwig".into())), Value::Text("Hedwig".into()));
        assert_eq!(from_sql(SqlValue::Null), Value::Null);
    }
}
