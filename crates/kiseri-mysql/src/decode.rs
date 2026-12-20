//! Decoding a result row of the binary protocol into `Value`s by column type.

use std::sync::Arc;

use kiseri::{Error, Result, Row, Value};
use mysql_async::Value as MyValue;
use mysql_async::consts::ColumnType;

/// The character set number MySQL gives a binary string (`binary`, `varbinary`, `blob`, `bit`).
const BINARY_CHARSET: u16 = 63;

/// Decodes one result row. `columns` holds the column names, shared by every row of the result.
pub(crate) fn decode_row(row: mysql_async::Row, columns: &Arc<[String]>) -> Result<Row> {
    let kinds: Vec<(ColumnType, u16)> = row
        .columns_ref()
        .iter()
        .map(|column| (column.column_type(), column.character_set()))
        .collect();
    let values = row
        .unwrap()
        .into_iter()
        .zip(kinds)
        .enumerate()
        .map(|(index, (value, (kind, charset)))| {
            decode_value(value, kind, charset).map_err(|message| Error::Decode {
                column: columns.get(index).cloned().unwrap_or_default(),
                message,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Row::new(Arc::clone(columns), values))
}

fn text(bytes: Vec<u8>) -> std::result::Result<Value, String> {
    String::from_utf8(bytes)
        .map(Value::Text)
        .map_err(|_| "the text is not valid UTF-8; cast the column to `binary` to read its bytes".to_owned())
}

fn no_value(kind: ColumnType, hint: &str) -> String {
    format!("the column type `{kind:?}` has no `Value` here; {hint}")
}

/// The `Value` for `value`, which the server sent for a column of type `kind` in character set
/// `charset`.
pub(crate) fn decode_value(value: MyValue, kind: ColumnType, charset: u16) -> std::result::Result<Value, String> {
    match value {
        MyValue::NULL => Ok(Value::Null),
        MyValue::Int(n) => Ok(Value::I64(n)),
        MyValue::UInt(n) => i64::try_from(n)
            .map(Value::I64)
            .map_err(|_| "the unsigned integer is larger than `i64::MAX`; cast it to `decimal` to read it".to_owned()),
        MyValue::Float(x) => Ok(Value::F64(f64::from(x))),
        MyValue::Double(x) => Ok(Value::F64(x)),
        MyValue::Bytes(bytes) => match kind {
            // A decimal keeps every digit as text: `Value` has no decimal type.
            ColumnType::MYSQL_TYPE_DECIMAL | ColumnType::MYSQL_TYPE_NEWDECIMAL => text(bytes),
            ColumnType::MYSQL_TYPE_JSON => json(bytes),
            ColumnType::MYSQL_TYPE_VECTOR => Err(no_value(kind, "cast it with `vector_to_string` in the query")),
            _ if charset == BINARY_CHARSET => Ok(Value::Bytes(bytes)),
            _ => text(bytes),
        },
        MyValue::Date(year, month, day, hour, minute, second, micro) => {
            date_or_time(kind, year, month, day, hour, minute, second, micro)
        }
        MyValue::Time(negative, days, hour, minute, second, micro) => time(negative, days, hour, minute, second, micro),
    }
}

#[cfg(feature = "json")]
fn json(bytes: Vec<u8>) -> std::result::Result<Value, String> {
    serde_json::from_slice(&bytes)
        .map(Value::Json)
        .map_err(|error| format!("the column holds invalid JSON: {error}"))
}

#[cfg(not(feature = "json"))]
fn json(bytes: Vec<u8>) -> std::result::Result<Value, String> {
    // Without the feature a JSON column is its text, as every other string is.
    text(bytes)
}

#[cfg(feature = "jiff")]
#[allow(clippy::too_many_arguments)]
fn date_or_time(
    kind: ColumnType,
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    micro: u32,
) -> std::result::Result<Value, String> {
    use jiff::civil::{Date, DateTime};

    let zero_date = year == 0 || month == 0 || day == 0;
    let invalid = |what: &str| format!("the {what} is outside the range `jiff` holds");
    if zero_date {
        return Err("the date has a zero year, month, or day, which no calendar date is".to_owned());
    }
    let date = Date::new(
        i16::try_from(year).map_err(|_| invalid("date"))?,
        i8::try_from(month).map_err(|_| invalid("date"))?,
        i8::try_from(day).map_err(|_| invalid("date"))?,
    )
    .map_err(|error| error.to_string())?;
    if matches!(kind, ColumnType::MYSQL_TYPE_DATE | ColumnType::MYSQL_TYPE_NEWDATE) {
        return Ok(Value::Date(date));
    }
    let nanos = i32::try_from(micro * 1000).map_err(|_| invalid("time"))?;
    let datetime = DateTime::new(
        date.year(),
        date.month(),
        date.day(),
        i8::try_from(hour).map_err(|_| invalid("time"))?,
        i8::try_from(minute).map_err(|_| invalid("time"))?,
        i8::try_from(second).map_err(|_| invalid("time"))?,
        nanos,
    )
    .map_err(|error| error.to_string())?;
    if matches!(kind, ColumnType::MYSQL_TYPE_TIMESTAMP | ColumnType::MYSQL_TYPE_TIMESTAMP2) {
        // The session runs in UTC, so the server's `timestamp` is an instant in UTC.
        return jiff::tz::Offset::UTC
            .to_timestamp(datetime)
            .map(Value::Timestamp)
            .map_err(|error| error.to_string());
    }
    Ok(Value::DateTime(datetime))
}

#[cfg(not(feature = "jiff"))]
#[allow(clippy::too_many_arguments)]
fn date_or_time(
    kind: ColumnType,
    _: u16,
    _: u8,
    _: u8,
    _: u8,
    _: u8,
    _: u8,
    _: u32,
) -> std::result::Result<Value, String> {
    Err(no_value(
        kind,
        "enable the `jiff` feature of kiseri-mysql, or cast the column to `char` in the query",
    ))
}

#[cfg(feature = "jiff")]
fn time(negative: bool, days: u32, hour: u8, minute: u8, second: u8, micro: u32) -> std::result::Result<Value, String> {
    // A `time` column holds -838:59:59 to 838:59:59, a duration; `Value::Time` is a time of day.
    if negative || days != 0 || hour >= 24 {
        return Err("the `time` is outside 00:00:00 to 23:59:59, which a time of day is".to_owned());
    }
    let nanos = i32::try_from(micro * 1000).map_err(|_| "the time has too many fractional digits".to_owned())?;
    jiff::civil::Time::new(hour as i8, minute as i8, second as i8, nanos)
        .map(Value::Time)
        .map_err(|error| error.to_string())
}

#[cfg(not(feature = "jiff"))]
fn time(_: bool, _: u32, _: u8, _: u8, _: u8, _: u32) -> std::result::Result<Value, String> {
    Err(no_value(
        ColumnType::MYSQL_TYPE_TIME,
        "enable the `jiff` feature of kiseri-mysql, or cast the column to `char` in the query",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(value: MyValue, kind: ColumnType, charset: u16) -> std::result::Result<Value, String> {
        decode_value(value, kind, charset)
    }

    const UTF8MB4: u16 = 255;

    #[test]
    fn numbers_decode_by_their_wire_form() {
        assert_eq!(decode(MyValue::NULL, ColumnType::MYSQL_TYPE_LONG, 63), Ok(Value::Null));
        assert_eq!(decode(MyValue::Int(-3), ColumnType::MYSQL_TYPE_LONG, 63), Ok(Value::I64(-3)));
        assert_eq!(decode(MyValue::UInt(7), ColumnType::MYSQL_TYPE_LONGLONG, 63), Ok(Value::I64(7)));
        assert_eq!(
            decode(MyValue::Double(1.5), ColumnType::MYSQL_TYPE_DOUBLE, 63),
            Ok(Value::F64(1.5))
        );
        assert_eq!(
            decode(MyValue::Float(0.5), ColumnType::MYSQL_TYPE_FLOAT, 63),
            Ok(Value::F64(0.5))
        );
    }

    #[test]
    fn an_unsigned_integer_past_i64_is_refused() {
        let error = decode(MyValue::UInt(u64::MAX), ColumnType::MYSQL_TYPE_LONGLONG, 63).unwrap_err();
        assert!(error.contains("i64::MAX"), "{error}");
    }

    #[test]
    fn a_decimal_is_its_exact_text() {
        let decimal = decode(MyValue::Bytes(b"12.50".to_vec()), ColumnType::MYSQL_TYPE_NEWDECIMAL, 63);
        assert_eq!(decimal, Ok(Value::from("12.50")));
    }

    #[test]
    fn a_string_is_text_unless_its_character_set_is_binary() {
        let bytes = || MyValue::Bytes(b"Hedwig".to_vec());
        assert_eq!(
            decode(bytes(), ColumnType::MYSQL_TYPE_VAR_STRING, UTF8MB4),
            Ok(Value::from("Hedwig"))
        );
        assert_eq!(decode(bytes(), ColumnType::MYSQL_TYPE_BLOB, UTF8MB4), Ok(Value::from("Hedwig")));
        assert_eq!(decode(bytes(), ColumnType::MYSQL_TYPE_ENUM, UTF8MB4), Ok(Value::from("Hedwig")));
        assert_eq!(
            decode(bytes(), ColumnType::MYSQL_TYPE_BLOB, BINARY_CHARSET),
            Ok(Value::Bytes(b"Hedwig".to_vec()))
        );
        assert_eq!(
            decode(bytes(), ColumnType::MYSQL_TYPE_BIT, BINARY_CHARSET),
            Ok(Value::Bytes(b"Hedwig".to_vec()))
        );
    }

    #[test]
    fn text_that_is_not_utf8_is_an_error_that_says_what_to_do() {
        let error = decode(MyValue::Bytes(vec![0xff, 0xfe]), ColumnType::MYSQL_TYPE_VAR_STRING, UTF8MB4).unwrap_err();
        assert!(error.contains("UTF-8"), "{error}");
    }

    #[cfg(feature = "json")]
    #[test]
    fn json_decodes_to_a_document() {
        let value = decode(
            MyValue::Bytes(br#"{"a": [1, 2]}"#.to_vec()),
            ColumnType::MYSQL_TYPE_JSON,
            UTF8MB4,
        );
        assert_eq!(value, Ok(Value::Json(serde_json::json!({"a": [1, 2]}))));
        assert!(decode(MyValue::Bytes(b"{".to_vec()), ColumnType::MYSQL_TYPE_JSON, UTF8MB4).is_err());
    }

    #[cfg(not(feature = "json"))]
    #[test]
    fn json_is_text_without_the_feature() {
        let value = decode(MyValue::Bytes(b"[1]".to_vec()), ColumnType::MYSQL_TYPE_JSON, UTF8MB4);
        assert_eq!(value, Ok(Value::from("[1]")));
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn dates_and_times_decode_to_jiff() {
        let date = decode(MyValue::Date(1997, 6, 26, 0, 0, 0, 0), ColumnType::MYSQL_TYPE_DATE, 63);
        assert_eq!(date, Ok(Value::Date("1997-06-26".parse().unwrap())));
        let datetime = decode(
            MyValue::Date(1997, 6, 26, 8, 30, 15, 250_000),
            ColumnType::MYSQL_TYPE_DATETIME,
            63,
        );
        assert_eq!(datetime, Ok(Value::DateTime("1997-06-26T08:30:15.25".parse().unwrap())));
        let timestamp = decode(MyValue::Date(1997, 6, 26, 8, 30, 15, 0), ColumnType::MYSQL_TYPE_TIMESTAMP, 63);
        assert_eq!(timestamp, Ok(Value::Timestamp("1997-06-26T08:30:15Z".parse().unwrap())));
        let time = decode(MyValue::Time(false, 0, 8, 30, 15, 0), ColumnType::MYSQL_TYPE_TIME, 63);
        assert_eq!(time, Ok(Value::Time("08:30:15".parse().unwrap())));
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn a_zero_date_and_a_duration_are_refused() {
        assert!(decode(MyValue::Date(0, 0, 0, 0, 0, 0, 0), ColumnType::MYSQL_TYPE_DATE, 63).is_err());
        assert!(decode(MyValue::Time(true, 0, 1, 0, 0, 0), ColumnType::MYSQL_TYPE_TIME, 63).is_err());
        assert!(decode(MyValue::Time(false, 1, 1, 0, 0, 0), ColumnType::MYSQL_TYPE_TIME, 63).is_err());
    }

    #[cfg(not(feature = "jiff"))]
    #[test]
    fn dates_need_the_jiff_feature() {
        let error = decode(MyValue::Date(1997, 6, 26, 0, 0, 0, 0), ColumnType::MYSQL_TYPE_DATE, 63).unwrap_err();
        assert!(error.contains("jiff"), "{error}");
    }
}
