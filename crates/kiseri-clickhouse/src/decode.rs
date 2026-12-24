//! Decodes a result in the format `RowBinaryWithNamesAndTypes`: a header with the names and the
//! types of the columns, then the values of each row, one after the other.

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Arc;

use kiseri::{Error, Result, Row, Value};

use crate::error::invalid;

/// A row that is cut off is read again from its start when more bytes come. Past this size that
/// waits until half as many bytes again have come, so a large row is not read once per packet.
const REREAD_AT: usize = 1 << 20;

/// Why a read stopped.
#[derive(Debug, PartialEq)]
enum Stop {
    /// The bytes end before the value does.
    More,
    /// The value cannot be read, with the reason.
    Bad(String),
}

impl From<String> for Stop {
    fn from(message: String) -> Self {
        Self::Bad(message)
    }
}

type Read<T> = std::result::Result<T, Stop>;

/// Turns the bytes of a response into rows, whatever way the network cut them.
pub(crate) struct Decoder {
    buffer: Vec<u8>,
    /// Where the next row starts in `buffer`.
    start: usize,
    /// The length `buffer` must reach before a row that was cut off is read again.
    reread_at: usize,
    header: Option<Header>,
    /// Whether the server was told to send a JSON column as its text.
    json_as_text: bool,
}

struct Header {
    names: Arc<[String]>,
    types: Vec<Type>,
}

impl Decoder {
    pub(crate) fn new(json_as_text: bool) -> Self {
        Self {
            buffer: Vec::new(),
            start: 0,
            reread_at: 0,
            header: None,
            json_as_text,
        }
    }

    pub(crate) fn push(&mut self, bytes: &[u8]) {
        self.buffer.drain(..self.start);
        self.reread_at = self.reread_at.saturating_sub(self.start);
        self.start = 0;
        self.buffer.extend_from_slice(bytes);
    }

    /// Whether the statement returned columns, known once its first bytes are read.
    pub(crate) fn has_columns(&self) -> bool {
        self.header.is_some()
    }

    /// The next row, or `None` when the bytes so far hold no further one.
    pub(crate) fn next_row(&mut self) -> Result<Option<Row>> {
        self.read_row(false)
    }

    /// The next row after the last bytes came; an answer that ends inside a row is an error.
    pub(crate) fn last_row(&mut self) -> Result<Option<Row>> {
        match self.read_row(true)? {
            Some(row) => Ok(Some(row)),
            None if self.start == self.buffer.len() => Ok(None),
            None => Err(invalid("the server's answer ended in the middle of a row")),
        }
    }

    fn read_row(&mut self, last: bool) -> Result<Option<Row>> {
        if self.start == self.buffer.len() || (!last && self.buffer.len() < self.reread_at) {
            return Ok(None);
        }
        let mut reader = Reader {
            bytes: &self.buffer[self.start..],
        };
        if self.header.is_none() {
            match reader.header(self.json_as_text) {
                Ok(header) => self.header = Some(header),
                Err(Stop::More) => return Ok(None),
                Err(Stop::Bad(message)) => return Err(invalid(message)),
            }
            self.start = self.buffer.len() - reader.bytes.len();
            if reader.bytes.is_empty() {
                return Ok(None);
            }
        }
        let Some(header) = &self.header else {
            return Ok(None);
        };
        let mut values = Vec::with_capacity(header.types.len());
        for (index, data_type) in header.types.iter().enumerate() {
            match reader.value(data_type) {
                Ok(value) => values.push(value),
                Err(Stop::More) => {
                    let pending = self.buffer.len() - self.start;
                    if pending > REREAD_AT {
                        self.reread_at = self.buffer.len() + pending / 2;
                    }
                    return Ok(None);
                }
                Err(Stop::Bad(message)) => {
                    return Err(Error::Decode {
                        column: header.names[index].clone(),
                        message,
                    });
                }
            }
        }
        let rest = reader.bytes.len();
        self.start = self.buffer.len() - rest;
        Ok(Some(Row::new(Arc::clone(&header.names), values)))
    }
}

/// A column type, as far as reading its values needs it.
#[derive(Clone, Debug, PartialEq)]
enum Type {
    Bool,
    /// An integer of this many bytes.
    Int(usize),
    UInt(usize),
    /// A float of 2 (`BFloat16`), 4, or 8 bytes.
    Float(usize),
    /// A decimal of this many bytes with this many digits after the point.
    Decimal(usize, usize),
    String,
    FixedString(usize),
    Uuid,
    Ipv4,
    Ipv6,
    /// An enum of this many bytes, and its names by number.
    Enum(usize, Vec<(i64, String)>),
    Date,
    Date32,
    DateTime,
    /// Ticks since 1970, with this many digits after the second.
    DateTime64(u32),
    Time,
    Time64(u32),
    Json,
    /// The type of a bare `null`, which only occurs inside `Nullable`.
    Nothing,
    Nullable(Box<Type>),
    Array(Box<Type>),
    Map(Box<Type>, Box<Type>),
    /// The elements with their names, which are empty for a tuple without them.
    Tuple(Vec<(String, Type)>),
    /// A type the driver does not read, with the reason. The error waits for a value, so a result
    /// with no rows still works.
    Unread(String),
}

impl Type {
    fn parse(text: &str, json_as_text: bool) -> Self {
        Self::try_parse(text, json_as_text).unwrap_or_else(|| {
            Self::Unread(format!(
                "the driver does not read the type `{text}`; cast it to `String` in the query"
            ))
        })
    }

    fn try_parse(text: &str, json_as_text: bool) -> Option<Self> {
        let text = text.trim();
        let (name, arguments) = match text.split_once('(') {
            Some((name, rest)) => (name, split(rest.strip_suffix(')')?)),
            None => (text, Vec::new()),
        };
        let number = |index: usize| arguments.get(index)?.parse::<usize>().ok();
        let nested = |index: usize| Some(Box::new(Self::parse(arguments.get(index)?, json_as_text)));
        Some(match name {
            "Bool" => Self::Bool,
            "Int8" => Self::Int(1),
            "Int16" => Self::Int(2),
            "Int32" => Self::Int(4),
            "Int64" => Self::Int(8),
            "Int128" => Self::Int(16),
            "Int256" => Self::Int(32),
            "UInt8" => Self::UInt(1),
            "UInt16" => Self::UInt(2),
            "UInt32" => Self::UInt(4),
            "UInt64" => Self::UInt(8),
            "UInt128" => Self::UInt(16),
            "UInt256" => Self::UInt(32),
            "BFloat16" => Self::Float(2),
            "Float32" => Self::Float(4),
            "Float64" => Self::Float(8),
            "Decimal" => Self::Decimal(
                match number(0)? {
                    0..=9 => 4,
                    10..=18 => 8,
                    19..=38 => 16,
                    _ => 32,
                },
                number(1)?,
            ),
            "String" => Self::String,
            "FixedString" => Self::FixedString(number(0)?),
            "UUID" => Self::Uuid,
            "IPv4" => Self::Ipv4,
            "IPv6" => Self::Ipv6,
            "Enum8" => Self::Enum(1, names(&arguments)?),
            "Enum16" => Self::Enum(2, names(&arguments)?),
            "Date" => Self::Date,
            "Date32" => Self::Date32,
            "DateTime" => Self::DateTime,
            "DateTime64" => Self::DateTime64(precision(number(0)?)?),
            "Time" => Self::Time,
            "Time64" => Self::Time64(precision(number(0)?)?),
            "JSON" if json_as_text => Self::Json,
            "JSON" => Self::Unread(
                "a `JSON` column needs the setting `output_format_binary_write_json_as_string`, which is among the \
                 default settings; set it, or cast the column to `String` in the query"
                    .to_owned(),
            ),
            "Nothing" => Self::Nothing,
            "Nullable" => Self::Nullable(nested(0)?),
            // Both are stored in their own way and sent as the plain type.
            "LowCardinality" => *nested(0)?,
            "SimpleAggregateFunction" => *nested(1)?,
            "Array" => Self::Array(nested(0)?),
            "Map" => Self::Map(nested(0)?, nested(1)?),
            "Tuple" => Self::Tuple(elements(&arguments, json_as_text)?),
            "Nested" => Self::Array(Box::new(Self::Tuple(elements(&arguments, json_as_text)?))),
            _ => return None,
        })
    }
}

fn precision(digits: usize) -> Option<u32> {
    u32::try_from(digits).ok().filter(|digits| *digits <= 9)
}

/// The length of the quoted text `text` starts with, its quotes included. A backslash escapes the
/// character after it.
fn quoted_length(text: &str) -> Option<usize> {
    let mut chars = text.char_indices();
    let (_, quote) = chars.next().filter(|(_, c)| matches!(c, '\'' | '`' | '"'))?;
    while let Some((index, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == quote {
            return Some(index + 1);
        }
    }
    None
}

/// The text between the quotes, with its escapes undone.
fn unquote(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text[1..text.len() - 1].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('0') => out.push('\0'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some(c) => out.push(c),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

/// Splits the arguments of a type at the commas that are not inside parentheses or quotes.
fn split(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start, mut index) = (0_usize, 0, 0);
    while let Some(c) = text[index..].chars().next() {
        if let Some(length) = quoted_length(&text[index..]) {
            index += length;
            continue;
        }
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
        index += c.len_utf8();
    }
    if !text[start..].trim().is_empty() {
        parts.push(text[start..].trim());
    }
    parts
}

/// The names of an enum by number, from `'Gryffindor' = 1`.
fn names(arguments: &[&str]) -> Option<Vec<(i64, String)>> {
    arguments
        .iter()
        .map(|argument| {
            let (name, rest) = argument.split_at(quoted_length(argument)?);
            let number = rest.trim().strip_prefix('=')?.trim().parse().ok()?;
            Some((number, unquote(name)))
        })
        .collect()
}

/// The elements of a tuple: `Int32`, `a Int32`, or `` `a b` Int32 ``.
fn elements(arguments: &[&str], json_as_text: bool) -> Option<Vec<(String, Type)>> {
    arguments
        .iter()
        .map(|argument| {
            let (name, data_type) = if argument.starts_with('`') {
                let (name, rest) = argument.split_at(quoted_length(argument)?);
                (unquote(name), rest)
            } else {
                // A space before any parenthesis ends a name: `Decimal(10, 2)` has none.
                match argument.find([' ', '(']) {
                    Some(at) if argument.as_bytes()[at] == b' ' => (argument[..at].to_owned(), &argument[at..]),
                    _ => (String::new(), *argument),
                }
            };
            Some((name, Type::parse(data_type, json_as_text)))
        })
        .collect()
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Read<&'a [u8]> {
        let (head, rest) = self.bytes.split_at_checked(length).ok_or(Stop::More)?;
        self.bytes = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Read<[u8; N]> {
        let (head, rest) = self.bytes.split_first_chunk::<N>().ok_or(Stop::More)?;
        self.bytes = rest;
        Ok(*head)
    }

    /// A length, in the variable-width form ClickHouse writes (LEB128).
    fn length(&mut self) -> Read<usize> {
        let mut length = 0_u64;
        for shift in (0..64).step_by(7) {
            let [byte] = self.array()?;
            length |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return usize::try_from(length).map_err(|_| Stop::Bad("a length is out of range".to_owned()));
            }
        }
        Err(Stop::Bad("a length has too many bytes".to_owned()))
    }

    /// How many elements follow. Each is at least one byte, so a count past the bytes at hand is
    /// a value that is cut off.
    fn count(&mut self) -> Read<usize> {
        let count = self.length()?;
        if count > self.bytes.len() {
            return Err(Stop::More);
        }
        Ok(count)
    }

    fn string(&mut self) -> Read<&'a [u8]> {
        let length = self.length()?;
        self.take(length)
    }

    fn header(&mut self, json_as_text: bool) -> Read<Header> {
        let count = self.count()?;
        let mut strings = (0..count * 2)
            .map(|_| self.string().map(|bytes| String::from_utf8_lossy(bytes).into_owned()))
            .collect::<Read<Vec<_>>>()?;
        let types = strings
            .split_off(count)
            .iter()
            .map(|text| Type::parse(text, json_as_text))
            .collect();
        Ok(Header {
            names: strings.into(),
            types,
        })
    }

    /// An integer of up to eight bytes, with its sign.
    fn signed(&mut self, bytes: usize) -> Read<i64> {
        let raw = self.take(bytes)?;
        let negative = raw.last().is_some_and(|byte| byte & 0x80 != 0);
        let mut wide = [if negative { 0xff } else { 0 }; 8];
        wide[..bytes].copy_from_slice(raw);
        Ok(i64::from_le_bytes(wide))
    }

    fn unsigned(&mut self, bytes: usize) -> Read<u64> {
        let mut wide = [0; 8];
        wide[..bytes].copy_from_slice(self.take(bytes)?);
        Ok(u64::from_le_bytes(wide))
    }

    fn value(&mut self, data_type: &Type) -> Read<Value> {
        Ok(match data_type {
            Type::Bool => Value::Bool(self.unsigned(1)? != 0),
            Type::Int(bytes @ 0..=8) => Value::I64(self.signed(*bytes)?),
            Type::UInt(bytes @ 0..=8) => Value::I64(i64::try_from(self.unsigned(*bytes)?).map_err(|_| {
                "the unsigned integer is larger than `i64::MAX`; cast it to `String` to read it".to_owned()
            })?),
            // `Value` has no wider integer, so every digit is kept as text.
            Type::Int(bytes) => Value::Text(decimal(self.take(*bytes)?, true, 0)),
            Type::UInt(bytes) => Value::Text(decimal(self.take(*bytes)?, false, 0)),
            Type::Decimal(bytes, scale) => Value::Text(decimal(self.take(*bytes)?, true, *scale)),
            // `BFloat16` is the upper half of a `Float32`.
            Type::Float(2) => {
                let [low, high] = self.array()?;
                Value::F64(f32::from_le_bytes([0, 0, low, high]).into())
            }
            Type::Float(4) => Value::F64(f32::from_le_bytes(self.array()?).into()),
            Type::Float(_) => Value::F64(f64::from_le_bytes(self.array()?)),
            Type::String => string(self.string()?),
            Type::FixedString(length) => string(self.take(*length)?),
            Type::Uuid => {
                // Two little-endian halves, the first one first.
                let mut bytes: [u8; 16] = self.array()?;
                bytes[..8].reverse();
                bytes[8..].reverse();
                uuid(bytes)
            }
            Type::Ipv4 => Value::Text(Ipv4Addr::from(u32::from_le_bytes(self.array()?)).to_string()),
            Type::Ipv6 => Value::Text(Ipv6Addr::from(self.array::<16>()?).to_string()),
            Type::Enum(bytes, names) => {
                let number = self.signed(*bytes)?;
                let name = names.iter().find(|(known, _)| *known == number);
                Value::Text(
                    name.ok_or_else(|| format!("the enum has no name for {number}"))?
                        .1
                        .clone(),
                )
            }
            Type::Date => date(i64::from(u16::from_le_bytes(self.array()?)))?,
            Type::Date32 => date(self.signed(4)?)?,
            Type::DateTime => instant(i64::from(u32::from_le_bytes(self.array()?)), 0)?,
            Type::DateTime64(digits) => instant(self.signed(8)?, *digits)?,
            Type::Time => time(self.signed(4)?, 0)?,
            Type::Time64(digits) => time(self.signed(8)?, *digits)?,
            Type::Json => json(self.string()?)?,
            Type::Nothing => Value::Null,
            Type::Nullable(inner) => match self.array()? {
                [0] => self.value(inner)?,
                [_] => Value::Null,
            },
            Type::Array(_) | Type::Map(..) | Type::Tuple(_) => self.nested(data_type)?,
            Type::Unread(message) => return Err(Stop::Bad(message.clone())),
        })
    }

    #[cfg(not(feature = "json"))]
    fn nested(&mut self, _: &Type) -> Read<Value> {
        Err(Stop::Bad(
            "an array, a map, and a tuple are read as JSON: enable the `json` feature of kiseri-clickhouse, or cast the \
             column to `String` in the query"
                .to_owned(),
        ))
    }

    #[cfg(feature = "json")]
    fn nested(&mut self, data_type: &Type) -> Read<Value> {
        self.json_value(data_type).map(Value::Json)
    }

    /// An array as a JSON array, a map and a tuple with names as an object, and a tuple without
    /// names as an array.
    #[cfg(feature = "json")]
    fn json_value(&mut self, data_type: &Type) -> Read<serde_json::Value> {
        use serde_json::Value as Json;

        Ok(match data_type {
            Type::Array(inner) => {
                let count = self.count()?;
                Json::Array((0..count).map(|_| self.json_value(inner)).collect::<Read<_>>()?)
            }
            Type::Map(key, value) => {
                let mut map = serde_json::Map::new();
                for _ in 0..self.count()? {
                    let key = match self.json_value(key)? {
                        Json::String(key) => key,
                        key => key.to_string(),
                    };
                    map.insert(key, self.json_value(value)?);
                }
                Json::Object(map)
            }
            Type::Tuple(elements) if elements.iter().all(|(name, _)| !name.is_empty()) => {
                let mut map = serde_json::Map::new();
                for (name, inner) in elements {
                    map.insert(name.clone(), self.json_value(inner)?);
                }
                Json::Object(map)
            }
            Type::Tuple(elements) => Json::Array(
                elements
                    .iter()
                    .map(|(_, inner)| self.json_value(inner))
                    .collect::<Read<_>>()?,
            ),
            Type::Nullable(inner) => match self.array()? {
                [0] => self.json_value(inner)?,
                [_] => Json::Null,
            },
            scalar => match self.value(scalar)? {
                Value::Null => Json::Null,
                Value::Bool(value) => value.into(),
                Value::I64(value) => value.into(),
                // JSON has no `nan` and no infinity, so they are `null`.
                Value::F64(value) => value.into(),
                Value::Text(value) => value.into(),
                Value::Json(value) => value,
                #[cfg(feature = "uuid")]
                Value::Uuid(value) => value.to_string().into(),
                #[cfg(feature = "jiff")]
                Value::Date(value) => value.to_string().into(),
                #[cfg(feature = "jiff")]
                Value::Time(value) => value.to_string().into(),
                #[cfg(feature = "jiff")]
                Value::DateTime(value) => value.to_string().into(),
                #[cfg(feature = "jiff")]
                Value::Timestamp(value) => value.to_string().into(),
                Value::Bytes(_) => {
                    return Err(Stop::Bad(
                        "a string inside the value is not UTF-8, which JSON cannot hold".to_owned(),
                    ));
                }
            },
        })
    }
}

/// ClickHouse's `String` holds any bytes: text when they are UTF-8, and bytes otherwise.
fn string(bytes: &[u8]) -> Value {
    match std::str::from_utf8(bytes) {
        Ok(text) => Value::Text(text.to_owned()),
        Err(_) => Value::Bytes(bytes.to_vec()),
    }
}

/// The decimal digits of a little-endian integer, with a point before the last `scale` of them.
fn decimal(bytes: &[u8], signed: bool, scale: usize) -> String {
    let mut limbs: Vec<u32> = bytes
        .as_chunks()
        .0
        .iter()
        .map(|limb| u32::from_le_bytes(*limb))
        .collect();
    let negative = signed && limbs.last().is_some_and(|limb| limb >> 31 == 1);
    if negative {
        let mut carry = true;
        for limb in &mut limbs {
            (*limb, carry) = (!*limb).overflowing_add(u32::from(carry));
        }
    }
    // Digits come out last first, one per division by ten.
    let mut digits = Vec::new();
    while limbs.iter().any(|limb| *limb != 0) {
        let mut rest = 0_u64;
        for limb in limbs.iter_mut().rev() {
            let part = rest << 32 | u64::from(*limb);
            *limb = (part / 10) as u32;
            rest = part % 10;
        }
        digits.push(b'0' + rest as u8);
    }
    while digits.len() <= scale {
        digits.push(b'0');
    }
    let mut text = String::with_capacity(digits.len() + 2);
    if negative {
        text.push('-');
    }
    for (index, digit) in digits.iter().enumerate().rev() {
        text.push(char::from(*digit));
        if index == scale && scale > 0 {
            text.push('.');
        }
    }
    text
}

#[cfg(feature = "uuid")]
fn uuid(bytes: [u8; 16]) -> Value {
    Value::Uuid(uuid::Uuid::from_bytes(bytes))
}

/// Without the feature a UUID is its text.
#[cfg(not(feature = "uuid"))]
fn uuid(bytes: [u8; 16]) -> Value {
    let hex = format!("{:032x}", u128::from_be_bytes(bytes));
    Value::Text(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

#[cfg(feature = "json")]
fn json(bytes: &[u8]) -> Read<Value> {
    serde_json::from_slice(bytes)
        .map(Value::Json)
        .map_err(|error| Stop::Bad(format!("the column holds invalid JSON: {error}")))
}

/// Without the feature a JSON column is its text, as every other string is.
#[cfg(not(feature = "json"))]
fn json(bytes: &[u8]) -> Read<Value> {
    Ok(string(bytes))
}

/// The nanoseconds of `ticks` that each are the last of `digits` digits after the second.
#[cfg(feature = "jiff")]
fn nanoseconds(ticks: i64, digits: u32) -> i128 {
    i128::from(ticks) * 10_i128.pow(9 - digits)
}

#[cfg(feature = "jiff")]
fn date(days: i64) -> Read<Value> {
    let epoch = jiff::civil::date(1970, 1, 1);
    jiff::Span::new()
        .try_days(days)
        .and_then(|span| epoch.checked_add(span))
        .map(Value::Date)
        .map_err(|error| Stop::Bad(error.to_string()))
}

#[cfg(feature = "jiff")]
fn instant(ticks: i64, digits: u32) -> Read<Value> {
    jiff::Timestamp::from_nanosecond(nanoseconds(ticks, digits))
        .map(Value::Timestamp)
        .map_err(|error| Stop::Bad(error.to_string()))
}

#[cfg(feature = "jiff")]
fn time(ticks: i64, digits: u32) -> Read<Value> {
    // A `Time` column holds -999:59:59 to 999:59:59, a duration; `Value::Time` is a time of day.
    u64::try_from(nanoseconds(ticks, digits))
        .ok()
        .map(std::time::Duration::from_nanos)
        .and_then(|duration| jiff::civil::Time::midnight().checked_add(duration).ok())
        .map(Value::Time)
        .ok_or_else(|| Stop::Bad("the `Time` is outside 00:00:00 to 23:59:59, which a time of day is".to_owned()))
}

#[cfg(not(feature = "jiff"))]
fn no_calendar() -> Read<Value> {
    Err(Stop::Bad(
        "a date or a time needs the `jiff` feature of kiseri-clickhouse; enable it, or cast the column to `String` in \
         the query"
            .to_owned(),
    ))
}

#[cfg(not(feature = "jiff"))]
fn date(_: i64) -> Read<Value> {
    no_calendar()
}

#[cfg(not(feature = "jiff"))]
fn instant(_: i64, _: u32) -> Read<Value> {
    no_calendar()
}

#[cfg(not(feature = "jiff"))]
fn time(_: i64, _: u32) -> Read<Value> {
    no_calendar()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(text: &str) -> Vec<u8> {
        let mut out = vec![u8::try_from(text.len()).unwrap()];
        out.extend_from_slice(text.as_bytes());
        out
    }

    /// A result of one column.
    fn result(data_type: &str, values: &[&[u8]]) -> Vec<u8> {
        let mut out = vec![1];
        out.extend(short("v"));
        out.extend(short(data_type));
        for value in values {
            out.extend_from_slice(value);
        }
        out
    }

    fn read(data_type: &str, value: &[u8]) -> Result<Value> {
        let mut decoder = Decoder::new(true);
        decoder.push(&result(data_type, &[value]));
        let row = decoder.last_row()?.expect("one row");
        assert!(decoder.last_row()?.is_none());
        row.get::<Value>("v")
    }

    fn text(value: &str) -> Value {
        Value::from(value)
    }

    #[test]
    fn integers_keep_their_sign_and_an_unsigned_one_past_i64_is_refused() {
        assert_eq!(read("Int8", &[0xff]).unwrap(), Value::I64(-1));
        assert_eq!(read("UInt8", &[0xff]).unwrap(), Value::I64(255));
        assert_eq!(read("Int64", &i64::MIN.to_le_bytes()).unwrap(), Value::I64(i64::MIN));
        let error = read("UInt64", &u64::MAX.to_le_bytes()).unwrap_err();
        assert!(matches!(&error, Error::Decode { column, message } if column == "v" && message.contains("i64::MAX")));
    }

    #[test]
    fn wide_integers_and_decimals_are_their_exact_text() {
        let cases = [i128::MIN, -1, 0, 7, i128::MAX];
        for case in cases {
            assert_eq!(read("Int128", &case.to_le_bytes()).unwrap(), text(&case.to_string()));
        }
        assert_eq!(read("UInt128", &u128::MAX.to_le_bytes()).unwrap(), text(&u128::MAX.to_string()));
        assert_eq!(
            read("Int256", &[&[0; 31][..], &[0x80]].concat()).unwrap(),
            text("-57896044618658097711785492504343953926634992332820282019728792003956564819968")
        );
        assert_eq!(read("Decimal(9, 2)", &1250_i32.to_le_bytes()).unwrap(), text("12.50"));
        assert_eq!(read("Decimal(18, 4)", &(-5_i64).to_le_bytes()).unwrap(), text("-0.0005"));
        assert_eq!(read("Decimal(9, 0)", &0_i32.to_le_bytes()).unwrap(), text("0"));
    }

    #[test]
    fn strings_are_text_when_they_are_utf8_and_bytes_otherwise() {
        assert_eq!(read("String", &short("Hedwig")).unwrap(), text("Hedwig"));
        assert_eq!(read("String", &[2, 0xff, 0]).unwrap(), Value::Bytes(vec![0xff, 0]));
        assert_eq!(read("FixedString(4)", b"ab\0\0").unwrap(), text("ab\0\0"));
        assert_eq!(read("LowCardinality(Nullable(String))", &[1]).unwrap(), Value::Null);
        assert_eq!(read("Enum8('a, (\\'b' = -1, 'c' = 2)", &[0xff]).unwrap(), text("a, ('b"));
        assert_eq!(read("IPv4", &[4, 3, 2, 1]).unwrap(), text("1.2.3.4"));
    }

    #[test]
    fn an_unknown_type_is_an_error_that_names_it() {
        let error = read("AggregateFunction(uniq, UInt64)", &[1]).unwrap_err();
        assert!(error.to_string().contains("AggregateFunction(uniq, UInt64)"), "{error}");
        let mut decoder = Decoder::new(true);
        decoder.push(&result("Dynamic", &[]));
        assert!(decoder.last_row().unwrap().is_none() && decoder.has_columns());
        let mut decoder = Decoder::new(false);
        decoder.push(&result("JSON", &[&short("{}")]));
        assert!(
            decoder
                .next_row()
                .unwrap_err()
                .to_string()
                .contains("write_json_as_string")
        );
    }

    #[test]
    fn rows_read_the_same_however_the_bytes_are_cut() {
        let bytes = result("Nullable(String)", &[&[1], &[&[0][..], &short("Hermione")].concat(), &[0, 0]]);
        for size in 1..bytes.len() {
            let mut decoder = Decoder::new(true);
            let mut rows = Vec::new();
            for chunk in bytes.chunks(size) {
                decoder.push(chunk);
                while let Some(row) = decoder.next_row().unwrap() {
                    rows.push(row.get::<Value>("v").unwrap());
                }
            }
            assert!(decoder.last_row().unwrap().is_none());
            assert_eq!(rows, [Value::Null, text("Hermione"), text("")], "chunks of {size}");
        }
    }

    #[test]
    fn a_row_larger_than_the_reread_limit_arrives_whole() {
        let long = "x".repeat(3 * REREAD_AT);
        let mut value = vec![0x80 | (long.len() & 0x7f) as u8, 0x80 | (long.len() >> 7 & 0x7f) as u8];
        value.extend([0x80 | (long.len() >> 14 & 0x7f) as u8, (long.len() >> 21) as u8]);
        value.extend(long.as_bytes());
        let mut decoder = Decoder::new(true);
        let mut rows = 0;
        for chunk in result("String", &[&value, &short("Dobby")]).chunks(100_000) {
            decoder.push(chunk);
            while decoder.next_row().unwrap().is_some() {
                rows += 1;
            }
        }
        while decoder.last_row().unwrap().is_some() {
            rows += 1;
        }
        assert_eq!(rows, 2);
    }

    #[test]
    fn an_answer_cut_off_inside_a_row_is_an_error() {
        let mut decoder = Decoder::new(true);
        decoder.push(&result("Int64", &[&[1, 2, 3]]));
        assert!(decoder.next_row().unwrap().is_none());
        assert!(decoder.last_row().is_err());
        // A count no answer can hold does not reserve memory for it.
        let mut decoder = Decoder::new(true);
        decoder.push(&result("Array(UInt8)", &[&[0xff, 0xff, 0xff, 0xff, 0x0f]]));
        assert!(decoder.last_row().is_err());
    }

    #[cfg(feature = "json")]
    #[test]
    fn arrays_maps_and_tuples_are_json() {
        use serde_json::json;
        let json = |data_type: &str, value: &[u8]| match read(data_type, value).unwrap() {
            Value::Json(value) => value,
            other => panic!("{other:?}"),
        };
        assert_eq!(json("Array(Nullable(UInt8))", &[2, 0, 7, 1]), json!([7, null]));
        assert_eq!(json("Map(String, UInt8)", &[1, 1, b'a', 5]), json!({"a": 5}));
        assert_eq!(json("Map(UInt8, UInt8)", &[1, 4, 5]), json!({"4": 5}));
        assert_eq!(json("Tuple(UInt8, String)", &[1, 1, b'x']), json!([1, "x"]));
        assert_eq!(
            json("Tuple(a Decimal(9, 1), `b c` Array(Bool))", &[15, 0, 0, 0, 1, 1]),
            json!({"a": "1.5", "b c": [true]})
        );
        assert_eq!(json("Nested(a UInt8)", &[1, 3]), json!([{"a": 3}]));
        assert_eq!(json("JSON(max_dynamic_paths=8)", &short(r#"{"a":1}"#)), json!({"a": 1}));
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn dates_and_times_are_jiff_values() {
        use jiff::civil::date;
        assert_eq!(read("Date", &1_u16.to_le_bytes()).unwrap(), date(1970, 1, 2).into());
        assert_eq!(read("Date32", &(-25_567_i32).to_le_bytes()).unwrap(), date(1900, 1, 1).into());
        let instant: jiff::Timestamp = "1969-12-31T23:59:59.5Z".parse().unwrap();
        assert_eq!(
            read("DateTime64(3, 'Asia/Jakarta')", &(-500_i64).to_le_bytes()).unwrap(),
            instant.into()
        );
        assert_eq!(
            read("DateTime('UTC')", &0_u32.to_le_bytes()).unwrap(),
            jiff::Timestamp::UNIX_EPOCH.into()
        );
        assert_eq!(
            read("Time", &61_i32.to_le_bytes()).unwrap(),
            jiff::civil::time(0, 1, 1, 0).into()
        );
        assert!(read("Time", &(-1_i32).to_le_bytes()).is_err());
        assert!(read("Time64(3)", &86_400_000_i64.to_le_bytes()).is_err());
    }
}
