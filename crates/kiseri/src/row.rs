//! Rows and their decoding. Kysely returns plain objects whose values are whatever the driver
//! produced; a Rust row keeps the column names and the [`Value`]s and converts each column to the
//! type the caller names.

use std::sync::Arc;

use crate::{Error, Result, Value};

/// One row of a result: column names and values, in the order the database returned them.
///
/// The names are shared by every row of one result, so cloning a row copies its values only.
///
/// ```
/// use kiseri::{Row, Value};
///
/// let row = Row::new(
///     ["first_name", "house_id"].map(String::from).to_vec().into(),
///     vec![Value::from("Luna"), Value::from(4)],
/// );
/// assert_eq!(row.get::<String>("first_name")?, "Luna");
/// assert_eq!(row.get::<i32>(1)?, 4);
/// assert!(row.get::<String>("missing").is_err());
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    columns: Arc<[String]>,
    values: Vec<Value>,
}

impl Row {
    /// Creates a row. `columns` and `values` have one entry per column; a driver shares one
    /// `columns` across the rows of a result.
    ///
    /// Since v0.1.0.
    pub fn new(columns: Arc<[String]>, values: Vec<Value>) -> Self {
        Self { columns, values }
    }

    /// Takes the shared column list and the values apart, so a plugin can rebuild the row.
    pub(crate) fn into_parts(self) -> (Arc<[String]>, Vec<Value>) {
        (self.columns, self.values)
    }

    /// The column names.
    ///
    /// Since v0.1.0.
    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    /// The values, one per column.
    ///
    /// Since v0.1.0.
    pub fn values(&self) -> &[Value] {
        &self.values
    }

    /// The number of columns.
    ///
    /// Since v0.1.0.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the row has no columns.
    ///
    /// Since v0.1.0.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Decodes one column, by position or by name.
    ///
    /// A name or position the row lacks is [`Error::ColumnNotFound`]; a value that does not fit
    /// `T` (an `i32` from an integer too large for it, a `null` for a non-`Option` type) is
    /// [`Error::Decode`] naming the column. With duplicate names the first one wins.
    ///
    /// Since v0.1.0.
    pub fn get<T: FromValue>(&self, index: impl RowIndex) -> Result<T> {
        let position = index.position(self)?;
        let value = self.values.get(position).ok_or_else(|| Error::ColumnNotFound {
            column: position.to_string(),
        })?;
        T::from_value(value).map_err(|message| Error::Decode {
            column: self
                .columns
                .get(position)
                .cloned()
                .unwrap_or_else(|| position.to_string()),
            message,
        })
    }
}

/// Picks a column of a [`Row`]: a position (`usize`) or a name (`&str`).
///
/// Since v0.1.0.
pub trait RowIndex {
    /// The position of the column in `row`, or [`Error::ColumnNotFound`].
    fn position(&self, row: &Row) -> Result<usize>;
}

impl RowIndex for usize {
    fn position(&self, row: &Row) -> Result<usize> {
        if *self < row.values.len() {
            Ok(*self)
        } else {
            Err(Error::ColumnNotFound {
                column: self.to_string(),
            })
        }
    }
}

impl RowIndex for &str {
    fn position(&self, row: &Row) -> Result<usize> {
        row.columns
            .iter()
            .position(|col| col == self)
            .ok_or_else(|| Error::ColumnNotFound {
                column: (*self).to_owned(),
            })
    }
}

/// A type that one column [`Value`] converts to.
///
/// Integers check their range (`i32` from `I64(3_000_000_000)` fails), and `null` decodes only to
/// `Option<T>` (as `None`) or to `Value`. A `bool` also reads the integers `0` and `1`, because
/// SQLite has no boolean storage. Floats and integers do not convert to each other. A `Vec<u8>` also
/// reads `Text`, as its UTF-8 bytes, because ClickHouse has no type for bytes and a column of them
/// can come back as text.
///
/// With their features on, `serde_json::Value` and the jiff types also read `Text` (JSON, ISO 8601
/// dates and times, RFC 3339 timestamps) and `Uuid` also reads 16 `Bytes` or `Text`, because
/// SQLite hands those back as text or blobs. A parse failure names the type, not the text.
///
/// Since v0.1.0.
pub trait FromValue: Sized {
    /// Converts `value`, or says why it cannot. [`Row::get`] adds the column name.
    fn from_value(value: &Value) -> std::result::Result<Self, String>;
}

/// A type built from a whole [`Row`]; [`Row`] itself implements it.
///
/// Since v0.1.0.
pub trait FromRow: Sized {
    /// Builds `Self` from `row`.
    fn from_row(row: &Row) -> Result<Self>;
}

impl FromRow for Row {
    fn from_row(row: &Row) -> Result<Self> {
        Ok(row.clone())
    }
}

/// The variant of `value`, for a message that must not echo what may be a secret.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::I64(_) => "integer",
        Value::F64(_) => "float",
        Value::Text(_) => "text",
        Value::Bytes(_) => "bytes",
        #[cfg(feature = "json")]
        Value::Json(_) => "json",
        #[cfg(feature = "uuid")]
        Value::Uuid(_) => "uuid",
        #[cfg(feature = "jiff")]
        Value::Date(_) => "date",
        #[cfg(feature = "jiff")]
        Value::Time(_) => "time",
        #[cfg(feature = "jiff")]
        Value::DateTime(_) => "datetime",
        #[cfg(feature = "jiff")]
        Value::Timestamp(_) => "timestamp",
    }
}

fn mismatch<T>(value: &Value, expected: &str) -> std::result::Result<T, String> {
    Err(format!("expected {expected}, found {}", kind(value)))
}

impl FromValue for Value {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        Ok(value.clone())
    }
}

impl FromValue for bool {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Bool(b) => Ok(*b),
            Value::I64(0) => Ok(false),
            Value::I64(1) => Ok(true),
            _ => mismatch(value, "bool"),
        }
    }
}

macro_rules! integers {
    ($($ty:ty),* $(,)?) => {$(
        impl FromValue for $ty {
            fn from_value(value: &Value) -> std::result::Result<Self, String> {
                match value {
                    Value::I64(n) => <$ty>::try_from(*n)
                        .map_err(|_| format!("the integer is out of range for {}", stringify!($ty))),
                    _ => mismatch(value, stringify!($ty)),
                }
            }
        }
    )*};
}

integers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl FromValue for f64 {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::F64(n) => Ok(*n),
            _ => mismatch(value, "f64"),
        }
    }
}

impl FromValue for String {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Text(text) => Ok(text.clone()),
            _ => mismatch(value, "text"),
        }
    }
}

impl FromValue for Vec<u8> {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Bytes(bytes) => Ok(bytes.clone()),
            Value::Text(text) => Ok(text.clone().into_bytes()),
            _ => mismatch(value, "bytes"),
        }
    }
}

#[cfg(feature = "json")]
impl FromValue for serde_json::Value {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Json(json) => Ok(json.clone()),
            Value::Text(text) => serde_json::from_str(text)
                .map_err(|e| format!("invalid JSON text at line {} column {}", e.line(), e.column())),
            _ => mismatch(value, "json"),
        }
    }
}

#[cfg(feature = "uuid")]
impl FromValue for uuid::Uuid {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Uuid(uuid) => Ok(*uuid),
            Value::Bytes(bytes) => uuid::Uuid::from_slice(bytes)
                .map_err(|_| format!("expected 16 bytes for a uuid, found {}", bytes.len())),
            Value::Text(text) => uuid::Uuid::parse_str(text).map_err(|_| "invalid uuid text".to_owned()),
            _ => mismatch(value, "uuid"),
        }
    }
}

#[cfg(feature = "jiff")]
macro_rules! jiff_types {
    ($($ty:ty => $variant:ident, $name:literal),* $(,)?) => {$(
        impl FromValue for $ty {
            fn from_value(value: &Value) -> std::result::Result<Self, String> {
                match value {
                    Value::$variant(v) => Ok(*v),
                    Value::Text(text) => text.parse().map_err(|_| format!("invalid {} text", $name)),
                    _ => mismatch(value, $name),
                }
            }
        }
    )*};
}

#[cfg(feature = "jiff")]
jiff_types! {
    jiff::civil::Date => Date, "date",
    jiff::civil::Time => Time, "time",
    jiff::civil::DateTime => DateTime, "datetime",
    jiff::Timestamp => Timestamp, "timestamp",
}

impl<T: FromValue> FromValue for Option<T> {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Null => Ok(None),
            _ => T::from_value(value).map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Row {
        Row::new(
            Arc::from(["id", "name", "house_id", "pet"].map(String::from)),
            vec![
                Value::I64(9),
                Value::from("Hermione"),
                Value::I64(3_000_000_000),
                Value::Null,
            ],
        )
    }

    #[test]
    fn gets_by_name_and_by_position() {
        let row = row();
        assert_eq!(row.get::<i64>("id").unwrap(), 9);
        assert_eq!(row.get::<String>(1).unwrap(), "Hermione");
        assert_eq!(row.get::<Value>("name").unwrap(), Value::from("Hermione"));
        assert_eq!((row.len(), row.is_empty()), (4, false));
    }

    #[test]
    fn a_missing_column_is_not_found() {
        let row = row();
        assert!(matches!(row.get::<i64>("owl"), Err(Error::ColumnNotFound { column }) if column == "owl"));
        assert!(matches!(row.get::<i64>(7), Err(Error::ColumnNotFound { column }) if column == "7"));
    }

    #[test]
    fn an_integer_out_of_range_names_the_column() {
        let row = row();
        assert_eq!(row.get::<i64>("house_id").unwrap(), 3_000_000_000);
        assert_eq!(row.get::<u32>(2).unwrap(), 3_000_000_000);
        assert!(matches!(
            row.get::<i32>("house_id"),
            Err(Error::Decode { column, message }) if column == "house_id" && message.contains("out of range for i32")
        ));
        assert!(matches!(
            i64::from_value(&Value::I64(-1)).and_then(|n| u64::from_value(&Value::I64(n))),
            Err(message) if message == "the integer is out of range for u64"
        ));
    }

    #[test]
    fn integer_decode_errors_leave_the_number_out() {
        assert_eq!(
            bool::from_value(&Value::I64(1234)),
            Err("expected bool, found integer".to_owned())
        );
        let message = i8::from_value(&Value::I64(1234)).unwrap_err();
        assert!(!message.contains("1234"), "{message}");
    }

    #[test]
    fn null_decodes_only_to_an_option() {
        let row = row();
        assert_eq!(row.get::<Option<String>>("pet").unwrap(), None);
        assert_eq!(row.get::<Option<i64>>("id").unwrap(), Some(9));
        assert!(matches!(row.get::<String>("pet"), Err(Error::Decode { column, .. }) if column == "pet"));
    }

    #[test]
    fn a_type_mismatch_does_not_echo_the_value() {
        let Err(Error::Decode { message, .. }) = row().get::<i64>("name") else {
            panic!("expected a decode error");
        };
        assert_eq!(message, "expected i64, found text");
    }

    #[test]
    fn bool_reads_zero_and_one() {
        assert_eq!(bool::from_value(&Value::I64(1)), Ok(true));
        assert_eq!(bool::from_value(&Value::Bool(false)), Ok(false));
        assert!(bool::from_value(&Value::I64(2)).is_err());
        assert!(f64::from_value(&Value::I64(2)).is_err());
    }

    #[test]
    fn bytes_read_from_bytes_and_from_text() {
        assert_eq!(<Vec<u8>>::from_value(&Value::Bytes(vec![0, 255])), Ok(vec![0, 255]));
        assert_eq!(<Vec<u8>>::from_value(&Value::from("Luna")), Ok(b"Luna".to_vec()));
        assert_eq!(
            <Vec<u8>>::from_value(&Value::I64(1)),
            Err("expected bytes, found integer".to_owned())
        );
        // Not the other way: bytes that are not text have no `String`.
        assert!(String::from_value(&Value::Bytes(b"Luna".to_vec())).is_err());
    }

    #[cfg(feature = "json")]
    #[test]
    fn json_round_trips_and_parses_text() {
        let json = serde_json::json!({"spell": "Lumos", "level": 1});
        let value = Value::from(json.clone());
        assert_eq!(value, Value::Json(json.clone()));
        assert_eq!(serde_json::Value::from_value(&value), Ok(json.clone()));
        assert_eq!(
            serde_json::Value::from_value(&Value::from(r#"{"spell":"Lumos","level":1}"#)),
            Ok(json)
        );
        assert_eq!(Option::<serde_json::Value>::from_value(&Value::Null), Ok(None));
        assert_eq!(
            serde_json::Value::from_value(&Value::from("{secret")),
            Err("invalid JSON text at line 1 column 2".to_owned())
        );
        assert_eq!(
            serde_json::Value::from_value(&Value::I64(1)),
            Err("expected json, found integer".to_owned())
        );
    }

    #[cfg(feature = "uuid")]
    #[test]
    fn uuid_round_trips_and_reads_blob_and_text() {
        let id = uuid::Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
        assert_eq!(Value::from(id), Value::Uuid(id));
        assert_eq!(uuid::Uuid::from_value(&Value::Uuid(id)), Ok(id));
        assert_eq!(uuid::Uuid::from_value(&Value::Bytes(id.as_bytes().to_vec())), Ok(id));
        assert_eq!(uuid::Uuid::from_value(&Value::from(id.to_string())), Ok(id));
        assert_eq!(
            uuid::Uuid::from_value(&Value::Bytes(vec![1, 2, 3])),
            Err("expected 16 bytes for a uuid, found 3".to_owned())
        );
        assert_eq!(
            uuid::Uuid::from_value(&Value::from("not-a-uuid")),
            Err("invalid uuid text".to_owned())
        );
        assert_eq!(
            uuid::Uuid::from_value(&Value::Bool(true)),
            Err("expected uuid, found bool".to_owned())
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn jiff_types_round_trip_and_parse_text() {
        use jiff::civil::{Date, DateTime, Time};

        let date = Date::constant(1980, 7, 31);
        let time = Time::constant(23, 59, 1, 0);
        let datetime = DateTime::constant(1991, 6, 19, 9, 30, 0, 0);
        let timestamp: jiff::Timestamp = "1997-06-26T08:00:00Z".parse().unwrap();

        assert_eq!(Value::from(date), Value::Date(date));
        assert_eq!(Value::from(time), Value::Time(time));
        assert_eq!(Value::from(datetime), Value::DateTime(datetime));
        assert_eq!(Value::from(timestamp), Value::Timestamp(timestamp));

        assert_eq!(Date::from_value(&Value::Date(date)), Ok(date));
        assert_eq!(Time::from_value(&Value::Time(time)), Ok(time));
        assert_eq!(DateTime::from_value(&Value::DateTime(datetime)), Ok(datetime));
        assert_eq!(jiff::Timestamp::from_value(&Value::Timestamp(timestamp)), Ok(timestamp));

        assert_eq!(Date::from_value(&Value::from("1980-07-31")), Ok(date));
        assert_eq!(Time::from_value(&Value::from("23:59:01")), Ok(time));
        assert_eq!(DateTime::from_value(&Value::from("1991-06-19T09:30:00")), Ok(datetime));
        assert_eq!(DateTime::from_value(&Value::from("1991-06-19 09:30:00")), Ok(datetime));
        assert_eq!(jiff::Timestamp::from_value(&Value::from("1997-06-26T08:00:00Z")), Ok(timestamp));
        assert_eq!(Option::<Date>::from_value(&Value::Null), Ok(None));

        assert_eq!(Date::from_value(&Value::from("Harry")), Err("invalid date text".to_owned()));
        assert_eq!(Time::from_value(&Value::from("late")), Err("invalid time text".to_owned()));
        assert_eq!(
            DateTime::from_value(&Value::from("soon")),
            Err("invalid datetime text".to_owned())
        );
        assert_eq!(
            jiff::Timestamp::from_value(&Value::from("1997-06-26")),
            Err("invalid timestamp text".to_owned())
        );
        assert_eq!(Date::from_value(&Value::I64(1)), Err("expected date, found integer".to_owned()));
        assert_eq!(
            Date::from_value(&Value::Time(time)),
            Err("expected date, found time".to_owned())
        );
    }
}

/// Doc tests for `#[derive(FromRow)]`. A `compile_fail` block passes on any compile error, so the
/// first block is the same shape that compiles, which shows the failing ones fail for their reason.
#[cfg(all(doctest, feature = "macros"))]
mod derive_doctests {
    //! ```
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! #[kiseri(rename_all = "camelCase")]
    //! struct Wizard {
    //!     #[kiseri(rename = "name", default)]
    //!     first_name: String,
    //!     house_id: Option<i64>,
    //! }
    //! ```
    //!
    //! An unknown field attribute:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! struct Wizard {
    //!     #[kiseri(skip)]
    //!     first_name: String,
    //! }
    //! ```
    //!
    //! An unknown container attribute:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! #[kiseri(rename = "wizards")]
    //! struct Wizard {
    //!     first_name: String,
    //! }
    //! ```
    //!
    //! An unknown `rename_all` rule:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! #[kiseri(rename_all = "Title Case")]
    //! struct Wizard {
    //!     first_name: String,
    //! }
    //! ```
    //!
    //! Attributes that exclude each other:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! struct Wizard {
    //!     #[kiseri(json, try_from = "String")]
    //!     spells: Vec<String>,
    //! }
    //! ```
    //!
    //! An enum is not supported:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! enum House {
    //!     Gryffindor,
    //!     Slytherin,
    //! }
    //! ```
    //!
    //! A tuple struct is not supported:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! struct Wizard(String, i64);
    //! ```
    //!
    //! A field type that cannot be read from a column (`FromValue` is not implemented):
    //!
    //! ```compile_fail,E0277
    //! use kiseri::FromRow;
    //!
    //! struct Wand;
    //!
    //! #[derive(FromRow)]
    //! struct Wizard {
    //!     wand: Wand,
    //! }
    //! ```
}
