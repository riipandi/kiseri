//! Binding a `Value` to a parameter of a prepared statement.
//!
//! MySQL types a parameter by the value sent, not by the column it meets, and converts on the
//! server, so each variant has one wire form and no pairing is refused here.

use kiseri::{Error, Result, Value};
use mysql_async::Value as MyValue;

/// The wire form of `value`. Text, JSON, and UUIDs travel as text in the connection's character
/// set (`utf8mb4`); a UUID is its hyphenated form, which fits a `char(36)` column and
/// `uuid_to_bin(?)`.
///
/// A `jiff` value keeps microseconds, the finest unit MySQL stores (`datetime(6)`); finer digits
/// are dropped. A `Timestamp` is written as its UTC date and time, which a `timestamp` column
/// reads back as the same instant because the session runs in UTC.
pub(crate) fn bind(value: &Value) -> Result<MyValue> {
    Ok(match value {
        Value::Null => MyValue::NULL,
        Value::Bool(b) => MyValue::Int(i64::from(*b)),
        Value::I64(n) => MyValue::Int(*n),
        Value::F64(x) => MyValue::Double(*x),
        Value::Text(s) => MyValue::Bytes(s.as_bytes().to_vec()),
        Value::Bytes(b) => MyValue::Bytes(b.clone()),
        #[cfg(feature = "json")]
        Value::Json(v) => MyValue::Bytes(v.to_string().into_bytes()),
        #[cfg(feature = "uuid")]
        Value::Uuid(v) => MyValue::Bytes(v.hyphenated().to_string().into_bytes()),
        #[cfg(feature = "jiff")]
        Value::Date(v) => date_time(v.year(), v.month(), v.day(), 0, 0, 0, 0)?,
        #[cfg(feature = "jiff")]
        Value::Time(v) => MyValue::Time(
            false,
            0,
            to_u8(v.hour())?,
            to_u8(v.minute())?,
            to_u8(v.second())?,
            micros(v.subsec_nanosecond()),
        ),
        #[cfg(feature = "jiff")]
        Value::DateTime(v) => from_civil(v)?,
        #[cfg(feature = "jiff")]
        Value::Timestamp(v) => from_civil(&jiff::tz::Offset::UTC.to_datetime(*v))?,
        // A variant `kiseri` has through a feature this crate leaves off.
        #[allow(unreachable_patterns)]
        _ => {
            return Err(Error::Driver(std::sync::Arc::new(std::io::Error::other(
                "this value needs the matching feature of kiseri-mysql (json, uuid, or jiff)",
            ))));
        }
    })
}

#[cfg(feature = "jiff")]
fn micros(nanos: i32) -> u32 {
    u32::try_from(nanos / 1000).unwrap_or(0)
}

#[cfg(feature = "jiff")]
fn to_u8(n: i8) -> Result<u8> {
    u8::try_from(n).map_err(|_| out_of_range())
}

#[cfg(feature = "jiff")]
fn out_of_range() -> Error {
    Error::Driver(std::sync::Arc::new(std::io::Error::other(
        "a date or time outside the range MySQL stores",
    )))
}

#[cfg(feature = "jiff")]
fn date_time(year: i16, month: i8, day: i8, hour: u8, minute: u8, second: u8, micro: u32) -> Result<MyValue> {
    // MySQL's `date` and `datetime` start at year 1000 (`1000-01-01`); the server checks that, and
    // a negative year cannot be sent.
    Ok(MyValue::Date(
        u16::try_from(year).map_err(|_| out_of_range())?,
        to_u8(month)?,
        to_u8(day)?,
        hour,
        minute,
        second,
        micro,
    ))
}

#[cfg(feature = "jiff")]
fn from_civil(v: &jiff::civil::DateTime) -> Result<MyValue> {
    date_time(
        v.year(),
        v.month(),
        v.day(),
        to_u8(v.hour())?,
        to_u8(v.minute())?,
        to_u8(v.second())?,
        micros(v.subsec_nanosecond()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_plain_variant_has_one_wire_form() {
        assert_eq!(bind(&Value::Null).unwrap(), MyValue::NULL);
        assert_eq!(bind(&Value::Bool(true)).unwrap(), MyValue::Int(1));
        assert_eq!(bind(&Value::Bool(false)).unwrap(), MyValue::Int(0));
        assert_eq!(bind(&Value::I64(-7)).unwrap(), MyValue::Int(-7));
        assert_eq!(bind(&Value::F64(2.5)).unwrap(), MyValue::Double(2.5));
        assert_eq!(bind(&Value::from("Luna")).unwrap(), MyValue::Bytes(b"Luna".to_vec()));
        assert_eq!(bind(&Value::Bytes(vec![0, 255])).unwrap(), MyValue::Bytes(vec![0, 255]));
    }

    #[cfg(feature = "json")]
    #[test]
    fn json_travels_as_text() {
        let value = Value::Json(serde_json::json!({"house": "Ravenclaw"}));
        assert_eq!(bind(&value).unwrap(), MyValue::Bytes(br#"{"house":"Ravenclaw"}"#.to_vec()));
    }

    #[cfg(feature = "uuid")]
    #[test]
    fn a_uuid_travels_as_hyphenated_text() {
        let id = uuid::Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
        assert_eq!(
            bind(&Value::Uuid(id)).unwrap(),
            MyValue::Bytes(b"01234567-89ab-cdef-0123-456789abcdef".to_vec())
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn dates_and_times_keep_microseconds() {
        let datetime: jiff::civil::DateTime = "1997-06-26T08:30:15.123456789".parse().unwrap();
        assert_eq!(
            bind(&Value::DateTime(datetime)).unwrap(),
            MyValue::Date(1997, 6, 26, 8, 30, 15, 123_456)
        );
        assert_eq!(
            bind(&Value::Date(datetime.date())).unwrap(),
            MyValue::Date(1997, 6, 26, 0, 0, 0, 0)
        );
        assert_eq!(
            bind(&Value::Time(datetime.time())).unwrap(),
            MyValue::Time(false, 0, 8, 30, 15, 123_456)
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn a_timestamp_is_written_in_utc() {
        let instant: jiff::Timestamp = "1997-06-26T08:30:15Z".parse().unwrap();
        assert_eq!(
            bind(&Value::Timestamp(instant)).unwrap(),
            MyValue::Date(1997, 6, 26, 8, 30, 15, 0)
        );
    }
}
