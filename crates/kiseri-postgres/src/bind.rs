//! Binding a `Value` to a query parameter by the type the server reports.
//!
//! `tokio-postgres` binds a Rust `i64` to `int8` only, but a statement's parameter type comes from
//! the column it is compared with (`int4`, `int2`, `numeric`, ...). A closed `Value` therefore
//! decides at encode time, from the `Type` the server reported, how to write itself, and refuses
//! a pairing that would lose data.

use std::error::Error as StdError;

use deadpool_postgres::tokio_postgres::types::private::BytesMut;
use deadpool_postgres::tokio_postgres::types::{Format, IsNull, Kind, ToSql, Type, to_sql_checked};
use kiseri::Value;

type BoxError = Box<dyn StdError + Sync + Send>;

/// A parameter of a prepared statement.
#[derive(Debug)]
pub(crate) struct Param<'a>(pub(crate) &'a Value);

/// Integers up to these magnitudes convert to a float without rounding.
const EXACT_F32: u64 = 1 << 24;
const EXACT_F64: u64 = 1 << 53;

fn mismatch(kind: &str, ty: &Type) -> BoxError {
    format!("cannot bind {kind} to a parameter of type `{}`", ty.name()).into()
}

fn out_of_range(ty: &Type) -> BoxError {
    format!("integer out of range for `{}`", ty.name()).into()
}

fn write_text(text: &str, out: &mut BytesMut) -> IsNull {
    out.extend_from_slice(text.as_bytes());
    IsNull::No
}

fn bind_i64(n: i64, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
    match *ty {
        Type::INT2 => i16::try_from(n).map_err(|_| out_of_range(ty))?.to_sql(ty, out),
        Type::INT4 => i32::try_from(n).map_err(|_| out_of_range(ty))?.to_sql(ty, out),
        Type::INT8 => n.to_sql(ty, out),
        Type::OID => u32::try_from(n).map_err(|_| out_of_range(ty))?.to_sql(ty, out),
        Type::FLOAT4 if n.unsigned_abs() <= EXACT_F32 => (n as f32).to_sql(ty, out),
        Type::FLOAT8 if n.unsigned_abs() <= EXACT_F64 => (n as f64).to_sql(ty, out),
        // Text format: the server parses it, so no binary numeric encoder is needed.
        Type::NUMERIC => Ok(write_text(&n.to_string(), out)),
        Type::FLOAT4 | Type::FLOAT8 => Err(format!("integer is not exact in `{}`", ty.name()).into()),
        _ => Err(mismatch("an integer", ty)),
    }
}

fn bind_f64(x: f64, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
    match *ty {
        Type::FLOAT8 => x.to_sql(ty, out),
        Type::FLOAT4 if x.is_finite() && !(x as f32).is_finite() => Err("float out of range for `float4`".into()),
        Type::FLOAT4 => (x as f32).to_sql(ty, out),
        Type::NUMERIC => {
            let text = if x.is_nan() {
                "NaN".to_owned()
            } else if x.is_infinite() {
                if x > 0.0 { "Infinity" } else { "-Infinity" }.to_owned()
            } else {
                x.to_string()
            };
            Ok(write_text(&text, out))
        }
        _ => Err(mismatch("a float", ty)),
    }
}

fn bind_text(s: &str, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
    if <&str as ToSql>::accepts(ty) {
        s.to_sql(ty, out)
    } else if matches!(ty.kind(), Kind::Enum(_)) {
        // The binary form of an enum label is its text.
        Ok(write_text(s, out))
    } else {
        Err(mismatch("text", ty))
    }
}

/// Every `Value` accepts or refuses each server type in `to_sql`, with a message that names the
/// pairing, so `accepts` lets every type through.
impl ToSql for Param<'_> {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        match self.0 {
            Value::Null => Ok(IsNull::Yes),
            Value::Bool(b) if *ty == Type::BOOL => b.to_sql(ty, out),
            Value::Bool(_) => Err(mismatch("a boolean", ty)),
            Value::I64(n) => bind_i64(*n, ty, out),
            Value::F64(x) => bind_f64(*x, ty, out),
            Value::Text(s) => bind_text(s, ty, out),
            Value::Bytes(b) if *ty == Type::BYTEA => b.as_slice().to_sql(ty, out),
            Value::Bytes(_) => Err(mismatch("bytes", ty)),
            #[cfg(feature = "json")]
            Value::Json(v) if matches!(*ty, Type::JSON | Type::JSONB) => v.to_sql(ty, out),
            #[cfg(feature = "json")]
            Value::Json(_) => Err(mismatch("JSON", ty)),
            #[cfg(feature = "uuid")]
            Value::Uuid(v) if *ty == Type::UUID => v.to_sql(ty, out),
            #[cfg(feature = "uuid")]
            Value::Uuid(_) => Err(mismatch("a UUID", ty)),
            #[cfg(feature = "jiff")]
            Value::Date(v) if *ty == Type::DATE => v.to_sql(ty, out),
            #[cfg(feature = "jiff")]
            Value::Time(v) if *ty == Type::TIME => v.to_sql(ty, out),
            #[cfg(feature = "jiff")]
            Value::DateTime(v) if *ty == Type::TIMESTAMP => v.to_sql(ty, out),
            #[cfg(feature = "jiff")]
            Value::Timestamp(v) if *ty == Type::TIMESTAMPTZ => v.to_sql(ty, out),
            #[cfg(feature = "jiff")]
            Value::Date(_) | Value::Time(_) | Value::DateTime(_) | Value::Timestamp(_) => {
                Err(mismatch("a date or time", ty))
            }
            // A variant `kiseri` has through a feature this crate leaves off.
            #[allow(unreachable_patterns)]
            _ => Err("this value needs the matching feature of kiseri-postgres (json, uuid, or jiff)".into()),
        }
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    fn encode_format(&self, ty: &Type) -> Format {
        match self.0 {
            Value::I64(_) | Value::F64(_) if *ty == Type::NUMERIC => Format::Text,
            _ => Format::Binary,
        }
    }

    to_sql_checked!();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(value: &Value, ty: &Type) -> Result<Vec<u8>, BoxError> {
        let mut out = BytesMut::new();
        match Param(value).to_sql(ty, &mut out)? {
            IsNull::Yes => Ok(Vec::new()),
            IsNull::No => Ok(out.to_vec()),
        }
    }

    #[test]
    fn an_integer_fits_each_integer_width() {
        assert_eq!(bind(&Value::I64(7), &Type::INT2).unwrap(), [0, 7]);
        assert_eq!(bind(&Value::I64(7), &Type::INT4).unwrap(), [0, 0, 0, 7]);
        assert_eq!(bind(&Value::I64(7), &Type::INT8).unwrap(), [0, 0, 0, 0, 0, 0, 0, 7]);
    }

    #[test]
    fn an_integer_out_of_range_is_refused() {
        assert!(bind(&Value::I64(40_000), &Type::INT2).is_err());
        assert!(bind(&Value::I64(3_000_000_000), &Type::INT4).is_err());
        assert!(bind(&Value::I64(-1), &Type::OID).is_err());
        assert!(bind(&Value::I64((1 << 53) + 1), &Type::FLOAT8).is_err());
        assert!(bind(&Value::I64(1 << 53), &Type::FLOAT8).is_ok());
    }

    #[test]
    fn a_float_fits_float4_only_in_range() {
        assert!(bind(&Value::F64(1.5), &Type::FLOAT4).is_ok());
        assert!(bind(&Value::F64(1e300), &Type::FLOAT4).is_err());
        assert!(bind(&Value::F64(f64::NAN), &Type::FLOAT4).is_ok());
    }

    #[test]
    fn numbers_reach_numeric_as_text() {
        assert_eq!(bind(&Value::I64(-12), &Type::NUMERIC).unwrap(), b"-12");
        assert_eq!(bind(&Value::F64(2.5), &Type::NUMERIC).unwrap(), b"2.5");
        assert!(matches!(Param(&Value::I64(1)).encode_format(&Type::NUMERIC), Format::Text));
        assert!(matches!(Param(&Value::I64(1)).encode_format(&Type::INT4), Format::Binary));
    }

    #[test]
    fn text_goes_to_every_text_type_and_nowhere_else() {
        for ty in [Type::TEXT, Type::VARCHAR, Type::BPCHAR, Type::NAME] {
            assert_eq!(bind(&Value::from("Luna"), &ty).unwrap(), b"Luna");
        }
        assert!(bind(&Value::from("Luna"), &Type::INT4).is_err());
    }

    #[test]
    fn a_mismatched_pair_is_refused_and_null_goes_anywhere() {
        assert!(bind(&Value::Bool(true), &Type::INT4).is_err());
        assert!(bind(&Value::Bytes(vec![1]), &Type::TEXT).is_err());
        assert!(bind(&Value::F64(1.0), &Type::INT8).is_err());
        assert!(matches!(
            Param(&Value::Null).to_sql(&Type::UUID, &mut BytesMut::new()),
            Ok(IsNull::Yes)
        ));
    }
}
