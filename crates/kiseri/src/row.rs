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
            .position(|column| column == self)
            .ok_or_else(|| Error::ColumnNotFound {
                column: (*self).to_owned(),
            })
    }
}

/// A type that one column [`Value`] converts to.
///
/// Integers check their range (`i32` from `I64(3_000_000_000)` fails), and `null` decodes only to
/// `Option<T>` (as `None`) or to `Value`. A `bool` also reads the integers `0` and `1`, because
/// SQLite has no boolean storage. Floats and integers do not convert to each other.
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
            Value::I64(n) => Err(format!("expected bool, found the integer {n}")),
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
                        .map_err(|_| format!("the integer {n} is out of range for {}", stringify!($ty))),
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
            _ => mismatch(value, "bytes"),
        }
    }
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
            Err(message) if message.contains("u64")
        ));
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
        assert_eq!(<Vec<u8>>::from_value(&Value::Bytes(vec![1])), Ok(vec![1]));
    }
}
