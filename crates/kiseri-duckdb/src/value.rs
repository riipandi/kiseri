//! Binding `Value`s to DuckDB and reading DuckDB's values back.

use std::sync::Arc;

use duckdb::types::{TimeUnit, Value as DuckValue, ValueRef};
use kiseri::{Error, Result, Row, Value};

/// Converts a parameter to the value `duckdb` binds.
///
/// A boolean, an integer, a float, text, and bytes bind as themselves. JSON and a UUID bind as
/// text, which DuckDB casts to the column's type. A date, a time of day, and a date-time bind as
/// DuckDB's own date and time values (microseconds, so a finer fraction is cut), and a timestamp
/// (an instant) as RFC 3339 text in UTC, which a `timestamptz` column reads without the session's
/// time zone getting a say.
pub(crate) fn to_duckdb(value: &Value) -> Result<DuckValue> {
    Ok(match value {
        Value::Null => DuckValue::Null,
        Value::Bool(b) => DuckValue::Boolean(*b),
        Value::I64(n) => DuckValue::BigInt(*n),
        Value::F64(f) => DuckValue::Double(*f),
        Value::Text(s) => DuckValue::Text(s.clone()),
        Value::Bytes(b) => DuckValue::Blob(b.clone()),
        #[cfg(feature = "json")]
        Value::Json(json) => DuckValue::Text(json.to_string()),
        #[cfg(feature = "uuid")]
        Value::Uuid(uuid) => DuckValue::Text(uuid.to_string()),
        #[cfg(feature = "jiff")]
        Value::Date(date) => DuckValue::Date32(days_since_epoch(*date)?),
        #[cfg(feature = "jiff")]
        Value::Time(time) => DuckValue::Time64(TimeUnit::Microsecond, microseconds_of_day(*time)),
        #[cfg(feature = "jiff")]
        Value::DateTime(datetime) => DuckValue::Timestamp(TimeUnit::Microsecond, microseconds_since_epoch(*datetime)?),
        #[cfg(feature = "jiff")]
        Value::Timestamp(timestamp) => DuckValue::Text(timestamp.to_string()),
        // Another crate can switch on a `kiseri` feature that this crate's own feature did not
        // forward; that value has no binding here, so it fails instead of binding wrongly. The
        // message leaves the value out: it is a parameter, and a parameter may be a secret.
        #[allow(unreachable_patterns)]
        _ => {
            return Err(driver_error(
                "cannot bind a parameter: enable the matching `kiseri-duckdb` feature (json, uuid, or jiff)",
            ));
        }
    })
}

pub(crate) fn to_duckdb_all(values: &[Value]) -> Result<Vec<DuckValue>> {
    values.iter().map(to_duckdb).collect()
}

fn driver_error(message: &str) -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        message.to_owned(),
    )))
}

fn decode_error(column: &str, message: impl Into<String>) -> Error {
    Error::Decode {
        column: column.to_owned(),
        message: message.into(),
    }
}

/// Reads one value by the variant DuckDB gives it.
///
/// - Integers (every width, signed and unsigned) are `I64`; one that does not fit fails, `HUGEINT`
///   included: a `sum` over integers is a `HUGEINT` and reads when its value fits.
/// - `FLOAT` and `DOUBLE` are `F64`. `DECIMAL` keeps every digit as text (`Value` has no decimal).
/// - `VARCHAR`, `ENUM`, `UUID`, and `JSON` are text, which `FromValue` parses for UUID and JSON.
///   `BLOB` is bytes.
/// - `DATE`, `TIME`, `TIMESTAMP`, and `TIMESTAMPTZ` are the jiff variants with the `jiff` feature
///   and fail without it. A `TIMESTAMPTZ` is an instant (`Timestamp`) and a `TIMESTAMP` a date-time.
/// - `INTERVAL`, lists, arrays, structs, maps, and unions fail: cast them to `varchar` in the query.
pub(crate) fn from_duckdb(value: ValueRef<'_>, column: &str, with_zone: bool) -> Result<Value> {
    let _ = with_zone;
    let integer = |n: std::result::Result<i64, std::num::TryFromIntError>, kind: &str| {
        n.map(Value::I64).map_err(|_| {
            decode_error(
                column,
                format!("the {kind} is outside the range of an i64; cast it to `varchar`"),
            )
        })
    };
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Boolean(b) => Value::Bool(b),
        ValueRef::TinyInt(n) => Value::I64(n.into()),
        ValueRef::SmallInt(n) => Value::I64(n.into()),
        ValueRef::Int(n) => Value::I64(n.into()),
        ValueRef::BigInt(n) => Value::I64(n),
        ValueRef::UTinyInt(n) => Value::I64(n.into()),
        ValueRef::USmallInt(n) => Value::I64(n.into()),
        ValueRef::UInt(n) => Value::I64(n.into()),
        ValueRef::UBigInt(n) => integer(i64::try_from(n), "integer")?,
        ValueRef::HugeInt(n) => integer(i64::try_from(n), "hugeint")?,
        ValueRef::UHugeInt(n) => integer(i64::try_from(n), "uhugeint")?,
        ValueRef::Float(f) => Value::F64(f.into()),
        ValueRef::Double(f) => Value::F64(f),
        ValueRef::Decimal(decimal) => Value::Text(decimal.to_string()),
        ValueRef::Text(bytes) => {
            Value::Text(String::from_utf8(bytes.to_vec()).map_err(|_| decode_error(column, "text is not valid UTF-8"))?)
        }
        ValueRef::Enum(..) => Value::Text(
            value
                .as_str()
                .map_err(|_| decode_error(column, "an enum value is not valid UTF-8"))?
                .to_owned(),
        ),
        ValueRef::Blob(bytes) | ValueRef::Geometry(bytes) => Value::Bytes(bytes.to_vec()),
        ValueRef::Date32(days) => date(days, column)?,
        ValueRef::Time64(unit, n) => time(unit, n, column)?,
        ValueRef::Timestamp(unit, n) => timestamp(unit, n, with_zone, column)?,
        _ => {
            return Err(decode_error(
                column,
                "this DuckDB type has no `Value`; cast the column to `varchar` in the query",
            ));
        }
    })
}

#[cfg(not(feature = "jiff"))]
fn needs_jiff(column: &str) -> Error {
    decode_error(
        column,
        "enable the `jiff` feature of kiseri-duckdb, or cast the column to `varchar` in the query",
    )
}

#[cfg(not(feature = "jiff"))]
fn date(_: i32, column: &str) -> Result<Value> {
    Err(needs_jiff(column))
}

#[cfg(not(feature = "jiff"))]
fn time(_: TimeUnit, _: i64, column: &str) -> Result<Value> {
    Err(needs_jiff(column))
}

#[cfg(not(feature = "jiff"))]
fn timestamp(_: TimeUnit, _: i64, _: bool, column: &str) -> Result<Value> {
    Err(needs_jiff(column))
}

#[cfg(feature = "jiff")]
const NANOSECONDS_PER_SECOND: i128 = 1_000_000_000;

#[cfg(feature = "jiff")]
fn nanoseconds(unit: TimeUnit, n: i64) -> i128 {
    let n = i128::from(n);
    match unit {
        TimeUnit::Second => n * NANOSECONDS_PER_SECOND,
        TimeUnit::Millisecond => n * 1_000_000,
        TimeUnit::Microsecond => n * 1_000,
        TimeUnit::Nanosecond => n,
    }
}

#[cfg(feature = "jiff")]
fn outside_jiff(column: &str, what: &str) -> Error {
    decode_error(column, format!("the {what} is outside the range `jiff` holds"))
}

#[cfg(feature = "jiff")]
fn date(days: i32, column: &str) -> Result<Value> {
    let timestamp = jiff::Timestamp::from_second(i64::from(days) * 86_400).map_err(|_| outside_jiff(column, "date"))?;
    Ok(Value::Date(jiff::tz::Offset::UTC.to_datetime(timestamp).date()))
}

#[cfg(feature = "jiff")]
fn time(unit: TimeUnit, n: i64, column: &str) -> Result<Value> {
    let nanos = nanoseconds(unit, n);
    let in_day = (0..86_400 * NANOSECONDS_PER_SECOND).contains(&nanos);
    let (hour, minute, second, nanosecond) = (
        nanos / (3_600 * NANOSECONDS_PER_SECOND),
        nanos / (60 * NANOSECONDS_PER_SECOND) % 60,
        nanos / NANOSECONDS_PER_SECOND % 60,
        nanos % NANOSECONDS_PER_SECOND,
    );
    let time = in_day
        .then(|| jiff::civil::Time::new(hour as i8, minute as i8, second as i8, nanosecond as i32).ok())
        .flatten();
    time.map(Value::Time).ok_or_else(|| outside_jiff(column, "time"))
}

#[cfg(feature = "jiff")]
fn timestamp(unit: TimeUnit, n: i64, with_zone: bool, column: &str) -> Result<Value> {
    let instant =
        jiff::Timestamp::from_nanosecond(nanoseconds(unit, n)).map_err(|_| outside_jiff(column, "timestamp"))?;
    Ok(if with_zone {
        Value::Timestamp(instant)
    } else {
        Value::DateTime(jiff::tz::Offset::UTC.to_datetime(instant))
    })
}

#[cfg(feature = "jiff")]
fn days_since_epoch(date: jiff::civil::Date) -> Result<i32> {
    let seconds = jiff::tz::Offset::UTC
        .to_timestamp(date.to_datetime(jiff::civil::Time::midnight()))
        .map_err(|_| driver_error("the date is outside the range DuckDB holds"))?
        .as_second();
    i32::try_from(seconds.div_euclid(86_400)).map_err(|_| driver_error("the date is outside the range DuckDB holds"))
}

#[cfg(feature = "jiff")]
fn microseconds_of_day(time: jiff::civil::Time) -> i64 {
    (i64::from(time.hour()) * 3_600 + i64::from(time.minute()) * 60 + i64::from(time.second())) * 1_000_000
        + i64::from(time.subsec_nanosecond()) / 1_000
}

#[cfg(feature = "jiff")]
fn microseconds_since_epoch(datetime: jiff::civil::DateTime) -> Result<i64> {
    jiff::tz::Offset::UTC
        .to_timestamp(datetime)
        .map(|instant| instant.as_microsecond())
        .map_err(|_| driver_error("the date-time is outside the range DuckDB holds"))
}

/// One row of values, in the order of `columns`.
pub(crate) fn row_from(row: &duckdb::Row<'_>, columns: &Arc<[String]>, zones: &[bool]) -> Result<Row> {
    let values = columns
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let value = row.get_ref(index).map_err(crate::error::map_error)?;
            from_duckdb(value, name, zones.get(index).copied().unwrap_or(false))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Row::new(Arc::clone(columns), values))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(value: ValueRef<'_>) -> Result<Value> {
        from_duckdb(value, "n", false)
    }

    #[test]
    fn integers_read_as_i64_within_range() {
        assert_eq!(read(ValueRef::TinyInt(-3)).unwrap(), Value::I64(-3));
        assert_eq!(read(ValueRef::UInt(4_000_000_000)).unwrap(), Value::I64(4_000_000_000));
        assert_eq!(read(ValueRef::UBigInt(7)).unwrap(), Value::I64(7));
        assert_eq!(read(ValueRef::HugeInt(i128::from(i64::MIN))).unwrap(), Value::I64(i64::MIN));
        assert_eq!(read(ValueRef::HugeInt(i128::from(i64::MAX))).unwrap(), Value::I64(i64::MAX));
        assert_eq!(read(ValueRef::UHugeInt(12)).unwrap(), Value::I64(12));
    }

    #[test]
    fn an_integer_outside_i64_fails_and_names_the_column() {
        for value in [
            ValueRef::UBigInt(u64::MAX),
            ValueRef::HugeInt(i128::from(i64::MAX) + 1),
            ValueRef::HugeInt(i128::MIN),
            ValueRef::UHugeInt(u128::MAX),
        ] {
            match read(value) {
                Err(Error::Decode { column, message }) => {
                    assert_eq!(column, "n");
                    assert!(message.contains("outside the range of an i64"), "{message}");
                }
                other => panic!("expected a decode error, got {other:?}"),
            }
        }
    }

    #[test]
    fn text_blobs_and_floats_read_as_themselves() {
        assert_eq!(read(ValueRef::Text(b"Hedwig")).unwrap(), Value::from("Hedwig"));
        assert_eq!(read(ValueRef::Blob(&[1, 2])).unwrap(), Value::Bytes(vec![1, 2]));
        assert_eq!(read(ValueRef::Double(1.5)).unwrap(), Value::F64(1.5));
        assert_eq!(read(ValueRef::Float(0.5)).unwrap(), Value::F64(0.5));
        assert_eq!(read(ValueRef::Boolean(true)).unwrap(), Value::Bool(true));
        assert_eq!(read(ValueRef::Null).unwrap(), Value::Null);
        assert!(read(ValueRef::Text(&[0xff, 0xfe])).is_err());
    }

    #[test]
    fn binds_core_variants() {
        assert_eq!(to_duckdb(&Value::Bool(true)).unwrap(), DuckValue::Boolean(true));
        assert_eq!(to_duckdb(&Value::I64(7)).unwrap(), DuckValue::BigInt(7));
        assert_eq!(to_duckdb(&Value::Null).unwrap(), DuckValue::Null);
        assert_eq!(to_duckdb(&Value::Bytes(vec![1, 2])).unwrap(), DuckValue::Blob(vec![1, 2]));
        assert_eq!(to_duckdb(&Value::from("Hedwig")).unwrap(), DuckValue::Text("Hedwig".into()));
    }

    #[cfg(feature = "json")]
    #[test]
    fn binds_json_as_text() {
        let json = serde_json::json!({ "wand": "holly" });
        assert_eq!(
            to_duckdb(&Value::Json(json)).unwrap(),
            DuckValue::Text(r#"{"wand":"holly"}"#.into())
        );
    }

    #[cfg(feature = "uuid")]
    #[test]
    fn binds_uuid_as_hyphenated_text() {
        let uuid = uuid::Uuid::from_u128(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10);
        assert_eq!(
            to_duckdb(&Value::Uuid(uuid)).unwrap(),
            DuckValue::Text("01020304-0506-0708-090a-0b0c0d0e0f10".into())
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn dates_and_times_bind_as_duckdb_values_and_instants_as_text() {
        use jiff::civil::{date, time};
        assert_eq!(to_duckdb(&Value::Date(date(1970, 1, 2))).unwrap(), DuckValue::Date32(1));
        assert_eq!(to_duckdb(&Value::Date(date(1969, 12, 31))).unwrap(), DuckValue::Date32(-1));
        assert_eq!(
            to_duckdb(&Value::Time(time(9, 30, 5, 250_000_000))).unwrap(),
            DuckValue::Time64(TimeUnit::Microsecond, 34_205_250_000)
        );
        assert_eq!(
            to_duckdb(&Value::DateTime(date(1970, 1, 1).at(0, 0, 1, 0))).unwrap(),
            DuckValue::Timestamp(TimeUnit::Microsecond, 1_000_000)
        );
        let timestamp = "1991-07-31T09:30:05+02:00".parse::<jiff::Timestamp>().unwrap();
        assert_eq!(
            to_duckdb(&Value::Timestamp(timestamp)).unwrap(),
            DuckValue::Text("1991-07-31T07:30:05Z".into())
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn dates_and_times_read_as_jiff_values() {
        use jiff::civil::{date, time};
        assert_eq!(read(ValueRef::Date32(0)).unwrap(), Value::Date(date(1970, 1, 1)));
        assert_eq!(read(ValueRef::Date32(-1)).unwrap(), Value::Date(date(1969, 12, 31)));
        assert_eq!(
            read(ValueRef::Time64(TimeUnit::Microsecond, 34_205_250_000)).unwrap(),
            Value::Time(time(9, 30, 5, 250_000_000))
        );
        assert_eq!(
            read(ValueRef::Timestamp(TimeUnit::Microsecond, 1_000_000)).unwrap(),
            Value::DateTime(date(1970, 1, 1).at(0, 0, 1, 0))
        );
        let instant = from_duckdb(ValueRef::Timestamp(TimeUnit::Second, 680_945_405), "n", true).unwrap();
        assert_eq!(instant, Value::Timestamp("1991-07-31T07:30:05Z".parse().unwrap()));
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn a_date_beyond_jiff_fails() {
        // `'infinity'::DATE` is `i32::MAX` days.
        assert!(matches!(read(ValueRef::Date32(i32::MAX)), Err(Error::Decode { .. })));
        assert!(matches!(
            read(ValueRef::Time64(TimeUnit::Microsecond, -1)),
            Err(Error::Decode { .. })
        ));
    }

    #[cfg(not(feature = "jiff"))]
    #[test]
    fn dates_need_the_jiff_feature() {
        match read(ValueRef::Date32(0)) {
            Err(Error::Decode { message, .. }) => assert!(message.contains("jiff"), "{message}"),
            other => panic!("expected a decode error, got {other:?}"),
        }
    }
}
