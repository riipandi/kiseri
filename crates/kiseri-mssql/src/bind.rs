//! Binding a `Value` to a parameter of `sp_executesql`.
//!
//! The statement declares each parameter with a type (`@P1 bigint, @P2 nvarchar(4000)`), so a value
//! has one declared type and one wire form. SQL Server converts to the column's type on the server,
//! as it does for any parameter.

use std::borrow::Cow;
use std::sync::Arc;

use kiseri::{Error, Result, Value};
use tiberius::ColumnData;

/// A bound value: the type it is declared with, and its wire form.
pub(crate) struct Binding {
    pub(crate) declared: &'static str,
    pub(crate) data: ColumnData<'static>,
}

fn refuse(message: &str) -> Error {
    Error::Driver(Arc::new(std::io::Error::other(message.to_owned())))
}

/// Text up to this many bytes is declared `nvarchar(4000)`, which a plan can reuse for every
/// value; a longer one is `nvarchar(max)`.
const SHORT_TEXT: usize = 4000;
/// Binary up to this many bytes is declared `varbinary(8000)`.
const SHORT_BINARY: usize = 8000;

/// The wire form of `value`. Text, JSON, and a UUID's text travel as `nvarchar`; JSON is text in
/// SQL Server. A `jiff` value keeps 100 nanoseconds, the finest unit `datetime2(7)` stores.
pub(crate) fn bind(value: &Value) -> Result<Binding> {
    Ok(match value {
        // A null has no type of its own; `nvarchar` converts to every column type a null is
        // inserted into, except `varbinary` (cast the parameter there).
        Value::Null => Binding {
            declared: "nvarchar(4000)",
            data: ColumnData::String(None),
        },
        Value::Bool(b) => Binding {
            declared: "bit",
            data: ColumnData::Bit(Some(*b)),
        },
        Value::I64(n) => Binding {
            declared: "bigint",
            data: ColumnData::I64(Some(*n)),
        },
        Value::F64(x) => {
            if !x.is_finite() {
                return Err(refuse("SQL Server's `float` has no NaN or infinity"));
            }
            Binding {
                declared: "float(53)",
                data: ColumnData::F64(Some(*x)),
            }
        }
        Value::Text(s) => text(s.clone()),
        Value::Bytes(b) => Binding {
            declared: if b.len() <= SHORT_BINARY {
                "varbinary(8000)"
            } else {
                "varbinary(max)"
            },
            data: ColumnData::Binary(Some(Cow::Owned(b.clone()))),
        },
        #[cfg(feature = "json")]
        Value::Json(v) => text(v.to_string()),
        #[cfg(feature = "uuid")]
        Value::Uuid(v) => Binding {
            declared: "uniqueidentifier",
            data: ColumnData::Guid(Some(*v)),
        },
        #[cfg(feature = "jiff")]
        Value::Date(v) => Binding {
            declared: "date",
            data: ColumnData::Date(Some(date(v)?)),
        },
        #[cfg(feature = "jiff")]
        Value::Time(v) => Binding {
            declared: "time(7)",
            data: ColumnData::Time(Some(time(v)?)),
        },
        #[cfg(feature = "jiff")]
        Value::DateTime(v) => Binding {
            declared: "datetime2(7)",
            data: ColumnData::DateTime2(Some(date_time(v)?)),
        },
        #[cfg(feature = "jiff")]
        Value::Timestamp(v) => Binding {
            declared: "datetimeoffset(7)",
            data: ColumnData::DateTimeOffset(Some(tiberius::time::DateTimeOffset::new(
                date_time(&jiff::tz::Offset::UTC.to_datetime(*v))?,
                0,
            ))),
        },
        // A variant `kiseri` has through a feature this crate leaves off.
        #[allow(unreachable_patterns)]
        _ => {
            return Err(refuse(
                "this value needs the matching feature of kiseri-mssql (json, uuid, or jiff)",
            ));
        }
    })
}

fn text(s: String) -> Binding {
    Binding {
        declared: if s.len() <= SHORT_TEXT {
            "nvarchar(4000)"
        } else {
            "nvarchar(max)"
        },
        data: ColumnData::String(Some(Cow::Owned(s))),
    }
}

#[cfg(feature = "jiff")]
fn out_of_range() -> Error {
    refuse("a date or time outside the range `datetime2` stores (0001-01-01 to 9999-12-31)")
}

#[cfg(feature = "jiff")]
fn date(value: &jiff::civil::Date) -> Result<tiberius::time::Date> {
    // `date` runs from year 1 to 9999.
    if !(1..=9999).contains(&value.year()) {
        return Err(out_of_range());
    }
    let days = crate::civil::days_from_civil(i64::from(value.year()), i64::from(value.month()), i64::from(value.day()));
    Ok(tiberius::time::Date::new(u32::try_from(days).map_err(|_| out_of_range())?))
}

#[cfg(feature = "jiff")]
fn time(value: &jiff::civil::Time) -> Result<tiberius::time::Time> {
    let seconds = i64::from(value.hour()) * 3600 + i64::from(value.minute()) * 60 + i64::from(value.second());
    let increments = seconds * 10_000_000 + i64::from(value.subsec_nanosecond()) / 100;
    Ok(tiberius::time::Time::new(
        u64::try_from(increments).map_err(|_| out_of_range())?,
        7,
    ))
}

#[cfg(feature = "jiff")]
fn date_time(value: &jiff::civil::DateTime) -> Result<tiberius::time::DateTime2> {
    Ok(tiberius::time::DateTime2::new(date(&value.date())?, time(&value.time())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_value_has_one_declared_type() {
        let declared = |value: Value| bind(&value).unwrap().declared;
        assert_eq!(declared(Value::Null), "nvarchar(4000)");
        assert_eq!(declared(Value::Bool(true)), "bit");
        assert_eq!(declared(Value::I64(7)), "bigint");
        assert_eq!(declared(Value::F64(1.5)), "float(53)");
        assert_eq!(declared(Value::from("Hedwig")), "nvarchar(4000)");
        assert_eq!(declared(Value::Text("x".repeat(4001))), "nvarchar(max)");
        assert_eq!(declared(Value::Bytes(vec![1, 2])), "varbinary(8000)");
        assert_eq!(declared(Value::Bytes(vec![0; 8001])), "varbinary(max)");
    }

    #[test]
    fn a_float_that_is_not_a_number_is_refused() {
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(bind(&Value::F64(x)).is_err(), "{x}");
        }
    }

    #[cfg(feature = "uuid")]
    #[test]
    fn a_uuid_is_a_uniqueidentifier() {
        let uuid = uuid::Uuid::from_u128(0x1234);
        assert_eq!(bind(&Value::Uuid(uuid)).unwrap().declared, "uniqueidentifier");
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn dates_and_times_count_from_the_server_epoch() {
        let ColumnData::Date(Some(date)) = bind(&Value::Date("0001-01-01".parse().unwrap())).unwrap().data else {
            panic!("not a date");
        };
        assert_eq!(date.days(), 0);
        let ColumnData::Date(Some(date)) = bind(&Value::Date("1970-01-01".parse().unwrap())).unwrap().data else {
            panic!("not a date");
        };
        assert_eq!(date.days(), 719_162);
        let ColumnData::Date(Some(date)) = bind(&Value::Date("9999-12-31".parse().unwrap())).unwrap().data else {
            panic!("not a date");
        };
        assert_eq!(date.days(), 3_652_058);
        let ColumnData::Time(Some(time)) = bind(&Value::Time("08:30:15.25".parse().unwrap())).unwrap().data else {
            panic!("not a time");
        };
        assert_eq!((time.increments(), time.scale()), (306_152_500_000, 7));
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn a_date_before_year_one_is_refused() {
        assert!(bind(&Value::Date(jiff::civil::date(0, 1, 1))).is_err());
    }
}
