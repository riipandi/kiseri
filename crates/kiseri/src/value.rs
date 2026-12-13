//! The parameter type shared by builders, plugins, compilers, and drivers.
//!
//! Kysely passes plain JavaScript values to the driver; a closed enum gives plugins, the CLI, and
//! `dyn Dialect` one type to carry, and each driver maps it to its own binding.

/// A value bound to a query parameter.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// SQL `null`.
    Null,
    /// A boolean.
    Bool(bool),
    /// A signed 64-bit integer.
    I64(i64),
    /// A 64-bit float.
    F64(f64),
    /// Text.
    Text(String),
    /// Binary data.
    Bytes(Vec<u8>),
    /// A JSON document. Needs the `json` feature.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "json")]
    Json(serde_json::Value),
    /// A UUID. Needs the `uuid` feature.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "uuid")]
    Uuid(uuid::Uuid),
    /// A calendar date without a time zone. Needs the `jiff` feature.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "jiff")]
    Date(jiff::civil::Date),
    /// A time of day without a date or zone. Needs the `jiff` feature.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "jiff")]
    Time(jiff::civil::Time),
    /// A date and time without a zone. Needs the `jiff` feature.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "jiff")]
    DateTime(jiff::civil::DateTime),
    /// An instant in UTC. Needs the `jiff` feature.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "jiff")]
    Timestamp(jiff::Timestamp),
}

macro_rules! from_lossless {
    ($($ty:ty => $variant:ident as $target:ty),* $(,)?) => {$(
        impl From<$ty> for Value {
            fn from(value: $ty) -> Self {
                Self::$variant(<$target>::from(value))
            }
        }
    )*};
}

// `u64`, `usize`, `i128`, and `u128` have no impl: `I64` cannot hold every value, so a caller
// picks the conversion (`i64::try_from`) instead of getting a silent wrap.
from_lossless! {
    bool => Bool as bool,
    i8 => I64 as i64,
    i16 => I64 as i64,
    i32 => I64 as i64,
    i64 => I64 as i64,
    u8 => I64 as i64,
    u16 => I64 as i64,
    u32 => I64 as i64,
    f32 => F64 as f64,
    f64 => F64 as f64,
}

impl From<isize> for Value {
    fn from(value: isize) -> Self {
        // isize is at most 64 bits on every supported target.
        Self::I64(value as i64)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<Vec<u8>> for Value {
    fn from(value: Vec<u8>) -> Self {
        Self::Bytes(value)
    }
}

impl From<&[u8]> for Value {
    fn from(value: &[u8]) -> Self {
        Self::Bytes(value.to_vec())
    }
}

#[cfg(feature = "json")]
from_lossless! { serde_json::Value => Json as serde_json::Value }
#[cfg(feature = "uuid")]
from_lossless! { uuid::Uuid => Uuid as uuid::Uuid }
#[cfg(feature = "jiff")]
from_lossless! {
    jiff::civil::Date => Date as jiff::civil::Date,
    jiff::civil::Time => Time as jiff::civil::Time,
    jiff::civil::DateTime => DateTime as jiff::civil::DateTime,
    jiff::Timestamp => Timestamp as jiff::Timestamp,
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::Value;

    #[test]
    fn converts_rust_types() {
        assert_eq!(Value::from(7_u8), Value::I64(7));
        assert_eq!(Value::from(-3_i32), Value::I64(-3));
        assert_eq!(Value::from(4_u32), Value::I64(4));
        assert_eq!(Value::from(isize::MIN), Value::I64(isize::MIN as i64));
        assert_eq!(Value::from(1.5_f32), Value::F64(1.5));
        assert_eq!(Value::from(true), Value::Bool(true));
        assert_eq!(Value::from("Hermione"), Value::Text("Hermione".into()));
        assert_eq!(Value::from(String::from("Hogwarts")), Value::Text("Hogwarts".into()));
        assert_eq!(Value::from(vec![1_u8, 2]), Value::Bytes(vec![1, 2]));
        assert_eq!(Value::from(&[3_u8][..]), Value::Bytes(vec![3]));
    }

    #[test]
    fn option_maps_none_to_null() {
        assert_eq!(Value::from(None::<i32>), Value::Null);
        assert_eq!(Value::from(Some("Albus")), Value::Text("Albus".into()));
    }
}
