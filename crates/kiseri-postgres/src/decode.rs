//! Decoding a binary result row into `Value`s by column type.

use std::error::Error as StdError;
use std::fmt::Write as _;
use std::sync::Arc;

use deadpool_postgres::tokio_postgres::Row as PgRow;
use deadpool_postgres::tokio_postgres::types::{FromSql, Type};
use kiseri::{Error, Result, Row, Value};

/// Decodes one result row. `columns` is shared by every row of the result.
pub(crate) fn decode_row(row: &PgRow, columns: &Arc<[String]>) -> Result<Row> {
    let values = row
        .columns()
        .iter()
        .enumerate()
        .map(|(index, column)| {
            decode_value(row, index, column.type_()).map_err(|message| Error::Decode {
                column: column.name().to_owned(),
                message,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Row::new(Arc::clone(columns), values))
}

fn get<'a, T: FromSql<'a>>(
    row: &'a PgRow,
    index: usize,
    wrap: impl FnOnce(T) -> Value,
) -> std::result::Result<Value, String> {
    row.try_get::<_, Option<T>>(index)
        .map(|value| value.map_or(Value::Null, wrap))
        .map_err(|error| error.to_string())
}

fn decode_value(row: &PgRow, index: usize, ty: &Type) -> std::result::Result<Value, String> {
    match *ty {
        Type::BOOL => get(row, index, Value::Bool),
        Type::INT2 => get(row, index, |n: i16| Value::I64(n.into())),
        Type::INT4 => get(row, index, |n: i32| Value::I64(n.into())),
        Type::INT8 => get(row, index, Value::I64),
        Type::OID => get(row, index, |n: u32| Value::I64(n.into())),
        Type::FLOAT4 => get(row, index, |x: f32| Value::F64(x.into())),
        Type::FLOAT8 => get(row, index, Value::F64),
        Type::NUMERIC => get(row, index, |n: Numeric| Value::Text(n.0)),
        Type::BYTEA => get(row, index, Value::Bytes),
        #[cfg(feature = "json")]
        Type::JSON | Type::JSONB => get(row, index, Value::Json),
        #[cfg(feature = "uuid")]
        Type::UUID => get(row, index, Value::Uuid),
        #[cfg(feature = "jiff")]
        Type::DATE => get(row, index, Value::Date),
        #[cfg(feature = "jiff")]
        Type::TIME => get(row, index, Value::Time),
        #[cfg(feature = "jiff")]
        Type::TIMESTAMP => get(row, index, Value::DateTime),
        #[cfg(feature = "jiff")]
        Type::TIMESTAMPTZ => get(row, index, Value::Timestamp),
        _ if <String as FromSql>::accepts(ty) => get(row, index, Value::Text),
        _ => Err(format!(
            "the column type `{}` has no `Value`; cast it in the query, for example `::text`",
            ty.name()
        )),
    }
}

/// A `numeric` as its exact decimal text: `Value` has no decimal type, and text loses nothing.
struct Numeric(String);

impl<'a> FromSql<'a> for Numeric {
    fn from_sql(_: &Type, raw: &'a [u8]) -> std::result::Result<Self, Box<dyn StdError + Sync + Send>> {
        numeric_text(raw).map(Self).ok_or_else(|| "malformed numeric".into())
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::NUMERIC
    }
}

/// Reads Postgres's binary numeric: a header of `ndigits`, `weight`, `sign`, and `dscale`
/// (big-endian 16-bit), then `ndigits` base-10000 digits, the first at weight `weight`.
fn numeric_text(raw: &[u8]) -> Option<String> {
    let word = |at: usize| raw.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let ndigits = usize::from(word(0)?);
    let weight = i32::from(word(2)? as i16);
    let sign = word(4)?;
    let dscale = usize::from(word(6)?);
    let digit = |position: i32| -> Option<u16> {
        match usize::try_from(position) {
            Ok(i) if i < ndigits => word(8 + 2 * i),
            _ => Some(0),
        }
    };
    match sign {
        0xC000 => return Some("NaN".into()),
        0xD000 => return Some("Infinity".into()),
        0xF000 => return Some("-Infinity".into()),
        _ => {}
    }
    if raw.len() != 8 + 2 * ndigits {
        return None;
    }
    let mut text = String::new();
    if sign == 0x4000 {
        text.push('-');
    }
    if weight < 0 {
        text.push('0');
    } else {
        for position in 0..=weight {
            let group = digit(position)?;
            if position == 0 {
                let _ = write!(text, "{group}");
            } else {
                let _ = write!(text, "{group:04}");
            }
        }
    }
    if dscale > 0 {
        text.push('.');
        let mut fraction = String::new();
        let mut position = weight + 1;
        while fraction.len() < dscale {
            let _ = write!(fraction, "{:04}", digit(position)?);
            position += 1;
        }
        fraction.truncate(dscale);
        text.push_str(&fraction);
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::numeric_text;

    fn numeric(weight: i16, sign: u16, dscale: u16, digits: &[u16]) -> Vec<u8> {
        let mut raw = (digits.len() as u16).to_be_bytes().to_vec();
        raw.extend(weight.to_be_bytes());
        raw.extend(sign.to_be_bytes());
        raw.extend(dscale.to_be_bytes());
        digits.iter().for_each(|d| raw.extend(d.to_be_bytes()));
        raw
    }

    #[test]
    fn numeric_decodes_to_exact_text() {
        assert_eq!(numeric_text(&numeric(0, 0, 0, &[])).unwrap(), "0");
        assert_eq!(numeric_text(&numeric(0, 0, 2, &[])).unwrap(), "0.00");
        assert_eq!(numeric_text(&numeric(1, 0, 0, &[12, 3456])).unwrap(), "123456");
        assert_eq!(numeric_text(&numeric(1, 0, 0, &[1])).unwrap(), "10000");
        assert_eq!(numeric_text(&numeric(0, 0x4000, 2, &[42, 5000])).unwrap(), "-42.50");
        assert_eq!(numeric_text(&numeric(-1, 0, 4, &[12])).unwrap(), "0.0012");
        assert_eq!(numeric_text(&numeric(-2, 0, 8, &[12])).unwrap(), "0.00000012");
        assert_eq!(numeric_text(&numeric(0, 0xC000, 0, &[])).unwrap(), "NaN");
    }

    #[test]
    fn a_truncated_numeric_is_malformed() {
        assert!(numeric_text(&[0, 1, 0, 0]).is_none());
        assert!(numeric_text(&numeric(0, 0, 0, &[1])[..9]).is_none());
    }
}
