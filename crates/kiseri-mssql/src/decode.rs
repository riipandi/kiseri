//! Decoding a result row into `Value`s by column type.

use std::sync::Arc;

use kiseri::{Error, Result, Row, Value};
use tiberius::numeric::Numeric;
use tiberius::{ColumnData, ColumnType};

/// Decodes one result row. `columns` holds the column names, shared by every row of the result.
pub(crate) fn decode_row(row: tiberius::Row, columns: &Arc<[String]>) -> Result<Row> {
    let kinds: Vec<ColumnType> = row.columns().iter().map(tiberius::Column::column_type).collect();
    let values = row
        .into_iter()
        .zip(kinds)
        .enumerate()
        .map(|(index, (data, kind))| {
            decode_value(data, kind).map_err(|message| Error::Decode {
                column: columns.get(index).cloned().unwrap_or_default(),
                message,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Row::new(Arc::clone(columns), values))
}

/// The `Value` for `data`, which the server sent for a column of type `kind`.
///
/// `decimal`, `numeric`, `money`, and `smallmoney` are their exact text (`Value` has no decimal
/// type); `money` reaches the driver as a `float`, so past 2^53 hundredths (about 90 billion) its
/// last digits are lost, and `cast(.. as decimal(19, 4))` keeps them. JSON is `nvarchar(max)` in SQL
/// Server and is text here.
pub(crate) fn decode_value(data: ColumnData<'static>, kind: ColumnType) -> std::result::Result<Value, String> {
    Ok(match data {
        ColumnData::U8(v) => v.map_or(Value::Null, |n| Value::I64(i64::from(n))),
        ColumnData::I16(v) => v.map_or(Value::Null, |n| Value::I64(i64::from(n))),
        ColumnData::I32(v) => v.map_or(Value::Null, |n| Value::I64(i64::from(n))),
        ColumnData::I64(v) => v.map_or(Value::Null, Value::I64),
        ColumnData::F32(v) => v.map_or(Value::Null, |x| Value::F64(f64::from(x))),
        ColumnData::F64(Some(x)) if matches!(kind, ColumnType::Money | ColumnType::Money4) => {
            Value::Text(format!("{x:.4}"))
        }
        ColumnData::F64(v) => v.map_or(Value::Null, Value::F64),
        ColumnData::Bit(v) => v.map_or(Value::Null, Value::Bool),
        ColumnData::String(v) => v.map_or(Value::Null, |s| Value::Text(s.into_owned())),
        ColumnData::Guid(v) => v.map_or(Value::Null, guid),
        ColumnData::Binary(v) => v.map_or(Value::Null, |b| Value::Bytes(b.into_owned())),
        ColumnData::Numeric(v) => v.map_or(Value::Null, |n| Value::Text(numeric_text(n))),
        ColumnData::Xml(v) => v.map_or(Value::Null, |x| Value::Text(x.to_string())),
        ColumnData::DateTime(v) => v.map_or(Ok(Value::Null), legacy_datetime)?,
        ColumnData::SmallDateTime(v) => v.map_or(Ok(Value::Null), small_datetime)?,
        ColumnData::Time(v) => v.map_or(Ok(Value::Null), time_of_day)?,
        ColumnData::Date(v) => v.map_or(Ok(Value::Null), date)?,
        ColumnData::DateTime2(v) => v.map_or(Ok(Value::Null), datetime2)?,
        ColumnData::DateTimeOffset(v) => v.map_or(Ok(Value::Null), offset_date_time)?,
    })
}

#[cfg(feature = "uuid")]
fn guid(uuid: tiberius::Uuid) -> Value {
    Value::Uuid(uuid)
}

/// Without the feature a `uniqueidentifier` is its hyphenated text, which `uuid` columns of the
/// other databases also read as.
#[cfg(not(feature = "uuid"))]
fn guid(uuid: tiberius::Uuid) -> Value {
    Value::Text(uuid.hyphenated().to_string())
}

/// The exact decimal text of `n`: `-12.50` for a value of scale 2.
fn numeric_text(n: Numeric) -> String {
    let scale = usize::from(n.scale());
    let value = n.value();
    let sign = if value < 0 { "-" } else { "" };
    let digits = value.unsigned_abs().to_string();
    if scale == 0 {
        return format!("{sign}{digits}");
    }
    let padded = format!("{digits:0>width$}", width = scale + 1);
    let (whole, fraction) = padded.split_at(padded.len() - scale);
    format!("{sign}{whole}.{fraction}")
}

#[cfg(feature = "jiff")]
fn civil_date(days: i64) -> std::result::Result<jiff::civil::Date, String> {
    let (year, month, day) = crate::civil::civil_from_days(days);
    let narrow = |n: i64| format!("the date is outside the range `jiff` holds ({n})");
    jiff::civil::Date::new(
        i16::try_from(year).map_err(|_| narrow(year))?,
        i8::try_from(month).map_err(|_| narrow(month))?,
        i8::try_from(day).map_err(|_| narrow(day))?,
    )
    .map_err(|error| error.to_string())
}

#[cfg(feature = "jiff")]
fn date(date: tiberius::time::Date) -> std::result::Result<Value, String> {
    civil_date(i64::from(date.days())).map(Value::Date)
}

#[cfg(feature = "jiff")]
fn civil_time(increments: u64, scale: u8) -> std::result::Result<jiff::civil::Time, String> {
    // `increments` are 10^-scale seconds since midnight; `time` stores at most scale 7.
    let nanos_per_increment = 10u64
        .checked_pow(9u32.saturating_sub(u32::from(scale)))
        .ok_or_else(|| "the time has too many fractional digits".to_owned())?;
    let total = increments
        .checked_mul(nanos_per_increment)
        .ok_or_else(|| "the time is out of range".to_owned())?;
    let seconds = total / 1_000_000_000;
    let nanos = i32::try_from(total % 1_000_000_000).map_err(|_| "the time is out of range".to_owned())?;
    let to_i8 = |n: u64| i8::try_from(n).map_err(|_| "the time is out of range".to_owned());
    jiff::civil::Time::new(to_i8(seconds / 3600)?, to_i8(seconds / 60 % 60)?, to_i8(seconds % 60)?, nanos)
        .map_err(|error| error.to_string())
}

#[cfg(feature = "jiff")]
fn time_of_day(time: tiberius::time::Time) -> std::result::Result<Value, String> {
    civil_time(time.increments(), time.scale()).map(Value::Time)
}

#[cfg(feature = "jiff")]
fn date_time(value: tiberius::time::DateTime2) -> std::result::Result<jiff::civil::DateTime, String> {
    let date = civil_date(i64::from(value.date().days()))?;
    let time = civil_time(value.time().increments(), value.time().scale())?;
    Ok(date.to_datetime(time))
}

/// A `datetimeoffset` is an instant: its date and time are in the stored offset (minutes), and the
/// value is that moment in UTC.
#[cfg(feature = "jiff")]
fn offset_date_time(value: tiberius::time::DateTimeOffset) -> std::result::Result<Value, String> {
    let local = date_time(value.datetime2())?;
    let offset = jiff::tz::Offset::from_seconds(i32::from(value.offset()) * 60).map_err(|error| error.to_string())?;
    offset
        .to_timestamp(local)
        .map(Value::Timestamp)
        .map_err(|error| error.to_string())
}

/// A legacy `datetime`: days since 1900-01-01 and 1/300 s since midnight.
#[cfg(feature = "jiff")]
fn datetime2(value: tiberius::time::DateTime2) -> std::result::Result<Value, String> {
    date_time(value).map(Value::DateTime)
}

#[cfg(feature = "jiff")]
fn legacy_datetime(value: tiberius::time::DateTime) -> std::result::Result<Value, String> {
    // 1900-01-01 is day 693,595 after 0001-01-01.
    let date = civil_date(693_595 + i64::from(value.days()))?;
    let fragments = u64::from(value.seconds_fragments());
    let time = civil_time(fragments * 10_000_000 / 3, 9)?;
    Ok(Value::DateTime(date.to_datetime(time)))
}

#[cfg(feature = "jiff")]
fn small_datetime(value: tiberius::time::SmallDateTime) -> std::result::Result<Value, String> {
    let date = civil_date(693_595 + i64::from(value.days()))?;
    let time = civil_time(u64::from(value.seconds_fragments()) * 60, 0)?;
    Ok(Value::DateTime(date.to_datetime(time)))
}

#[cfg(not(feature = "jiff"))]
fn needs_jiff<T>(what: &str) -> std::result::Result<T, String> {
    Err(format!(
        "the column type `{what}` has no `Value` here; enable the `jiff` feature of kiseri-mssql, or cast the column \
         to `nvarchar` in the query"
    ))
}

#[cfg(not(feature = "jiff"))]
fn date(_: tiberius::time::Date) -> std::result::Result<Value, String> {
    needs_jiff("date")
}

#[cfg(not(feature = "jiff"))]
fn time_of_day(_: tiberius::time::Time) -> std::result::Result<Value, String> {
    needs_jiff("time")
}

#[cfg(not(feature = "jiff"))]
fn datetime2(_: tiberius::time::DateTime2) -> std::result::Result<Value, String> {
    needs_jiff("datetime2")
}

#[cfg(not(feature = "jiff"))]
fn offset_date_time(_: tiberius::time::DateTimeOffset) -> std::result::Result<Value, String> {
    needs_jiff("datetimeoffset")
}

#[cfg(not(feature = "jiff"))]
fn legacy_datetime(_: tiberius::time::DateTime) -> std::result::Result<Value, String> {
    needs_jiff("datetime")
}

#[cfg(not(feature = "jiff"))]
fn small_datetime(_: tiberius::time::SmallDateTime) -> std::result::Result<Value, String> {
    needs_jiff("smalldatetime")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(data: ColumnData<'static>) -> std::result::Result<Value, String> {
        decode_value(data, ColumnType::Null)
    }

    #[test]
    fn integers_floats_bits_and_text_decode_by_their_wire_form() {
        assert_eq!(decode(ColumnData::I32(None)), Ok(Value::Null));
        assert_eq!(decode(ColumnData::U8(Some(7))), Ok(Value::I64(7)));
        assert_eq!(decode(ColumnData::I16(Some(-3))), Ok(Value::I64(-3)));
        assert_eq!(decode(ColumnData::I64(Some(9))), Ok(Value::I64(9)));
        assert_eq!(decode(ColumnData::F32(Some(0.5))), Ok(Value::F64(0.5)));
        assert_eq!(decode(ColumnData::F64(Some(1.5))), Ok(Value::F64(1.5)));
        assert_eq!(decode(ColumnData::Bit(Some(true))), Ok(Value::Bool(true)));
        assert_eq!(decode(ColumnData::String(Some("Hedwig".into()))), Ok(Value::from("Hedwig")));
        assert_eq!(
            decode(ColumnData::Binary(Some(vec![1, 2].into()))),
            Ok(Value::Bytes(vec![1, 2]))
        );
    }

    #[test]
    fn a_decimal_is_its_exact_text() {
        let text = |value, scale| decode(ColumnData::Numeric(Some(Numeric::new_with_scale(value, scale))));
        assert_eq!(text(1250, 2), Ok(Value::from("12.50")));
        assert_eq!(text(-5, 3), Ok(Value::from("-0.005")));
        assert_eq!(text(42, 0), Ok(Value::from("42")));
        assert_eq!(text(i128::MAX, 0), Ok(Value::from(i128::MAX.to_string())));
    }

    #[test]
    fn money_is_text_with_four_places_and_a_float_is_not() {
        assert_eq!(
            decode_value(ColumnData::F64(Some(12.5)), ColumnType::Money),
            Ok(Value::from("12.5000"))
        );
        assert_eq!(
            decode_value(ColumnData::F64(Some(12.5)), ColumnType::Money4),
            Ok(Value::from("12.5000"))
        );
        assert_eq!(
            decode_value(ColumnData::F64(Some(12.5)), ColumnType::Float8),
            Ok(Value::F64(12.5))
        );
    }

    #[cfg(feature = "uuid")]
    #[test]
    fn a_uniqueidentifier_is_a_uuid() {
        let uuid = tiberius::Uuid::from_u128(0x1234);
        assert_eq!(decode(ColumnData::Guid(Some(uuid))), Ok(Value::Uuid(uuid)));
    }

    #[cfg(not(feature = "uuid"))]
    #[test]
    fn a_uniqueidentifier_is_text_without_the_feature() {
        let uuid = tiberius::Uuid::from_u128(0x1234);
        assert_eq!(
            decode(ColumnData::Guid(Some(uuid))),
            Ok(Value::from("00000000-0000-0000-0000-000000001234"))
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn dates_and_times_decode_to_jiff() {
        use tiberius::time::{Date, DateTime2, DateTimeOffset, Time};
        // 1997-06-26 is day 729,200 after 0001-01-01.
        let day = Date::new(729_200);
        assert_eq!(
            decode(ColumnData::Date(Some(day))),
            Ok(Value::Date("1997-06-26".parse().unwrap()))
        );
        // 08:30:15.25 at scale 7.
        let time = Time::new(306_152_500_000, 7);
        assert_eq!(
            decode(ColumnData::Time(Some(time))),
            Ok(Value::Time("08:30:15.25".parse().unwrap()))
        );
        let datetime = DateTime2::new(day, time);
        assert_eq!(
            decode(ColumnData::DateTime2(Some(datetime))),
            Ok(Value::DateTime("1997-06-26T08:30:15.25".parse().unwrap()))
        );
        // The same wall time at +02:00 is two hours earlier in UTC.
        let offset = DateTimeOffset::new(datetime, 120);
        assert_eq!(
            decode(ColumnData::DateTimeOffset(Some(offset))),
            Ok(Value::Timestamp("1997-06-26T06:30:15.25Z".parse().unwrap()))
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn the_bounds_of_date_decode() {
        use tiberius::time::Date;
        assert_eq!(
            decode(ColumnData::Date(Some(Date::new(0)))),
            Ok(Value::Date("0001-01-01".parse().unwrap()))
        );
        assert_eq!(
            decode(ColumnData::Date(Some(Date::new(3_652_058)))),
            Ok(Value::Date("9999-12-31".parse().unwrap()))
        );
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn a_legacy_datetime_decodes_from_its_fragments() {
        use tiberius::time::{DateTime, SmallDateTime};
        // 1900-01-02, 1/300 s fragments: 300 is one second.
        assert_eq!(
            decode(ColumnData::DateTime(Some(DateTime::new(1, 300)))),
            Ok(Value::DateTime("1900-01-02T00:00:01".parse().unwrap()))
        );
        assert_eq!(
            decode(ColumnData::SmallDateTime(Some(SmallDateTime::new(1, 90)))),
            Ok(Value::DateTime("1900-01-02T01:30:00".parse().unwrap()))
        );
    }

    #[cfg(not(feature = "jiff"))]
    #[test]
    fn dates_need_the_jiff_feature() {
        let error = decode(ColumnData::Date(Some(tiberius::time::Date::new(0)))).unwrap_err();
        assert!(error.contains("jiff"), "{error}");
    }
}
