//! Mirrors Kysely's `operation-node/data-type-node.ts`.

use crate::{Error, Result};

/// The data types a column may name. The text is written into the SQL as it is, so a node holds
/// only a type from this list or one of the sized forms below; any other type goes through an
/// expression.
const SIMPLE_COLUMN_DATA_TYPES: &[&str] = &[
    "varchar",
    "char",
    "text",
    "integer",
    "int2",
    "int4",
    "int8",
    "smallint",
    "bigint",
    "boolean",
    "real",
    "double precision",
    "float4",
    "float8",
    "decimal",
    "numeric",
    "binary",
    "bytea",
    "date",
    "datetime",
    "time",
    "timetz",
    "timestamp",
    "timestamptz",
    "serial",
    "bigserial",
    "uuid",
    "json",
    "jsonb",
    "datetime2",
    "datetimeoffset",
    "bit",
    "uniqueidentifier",
    "nvarchar(max)",
    "varchar(max)",
    "blob",
    "varbinary",
    "int4range",
    "int4multirange",
    "int8range",
    "int8multirange",
    "numrange",
    "nummultirange",
    "tsrange",
    "tsmultirange",
    "tstzrange",
    "tstzmultirange",
    "daterange",
    "datemultirange",
];

/// The types that take one size in parentheses, as in `varchar(255)`.
const SIZED_COLUMN_DATA_TYPES: &[&str] = &[
    "varchar",
    "char",
    "binary",
    "datetime",
    "time",
    "timetz",
    "timestamp",
    "timestamptz",
    "datetime2",
    "datetimeoffset",
    "nvarchar",
    "varbinary",
];

/// The types that take a precision and a scale, as in `numeric(10, 2)`.
const PRECISION_COLUMN_DATA_TYPES: &[&str] = &["decimal", "numeric"];

/// A column data type from the fixed list.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct DataTypeNode {
    data_type: String,
}

impl DataTypeNode {
    /// Parses one of Kysely's data types: `integer`, `text`, `varchar(255)`, `numeric(10, 2)`,
    /// `timestamptz`, `jsonb`, `uuid`, and the rest of its list. Any other text is an
    /// [`Error::InvalidDataType`]; a type outside the list goes through an
    /// [`Expression`](crate::Expression) such as `sql::raw("int4range")`.
    ///
    /// Since v0.1.0.
    pub fn new(data_type: &str) -> Result<Self> {
        if is_column_data_type(data_type) {
            Ok(Self {
                data_type: data_type.to_owned(),
            })
        } else {
            Err(Error::InvalidDataType {
                data_type: data_type.to_owned(),
            })
        }
    }

    /// The data type as it is written into the SQL.
    ///
    /// Since v0.1.0.
    pub fn data_type(&self) -> &str {
        &self.data_type
    }
}

fn is_column_data_type(data_type: &str) -> bool {
    if SIMPLE_COLUMN_DATA_TYPES.contains(&data_type) {
        return true;
    }
    let Some((name, arguments)) = data_type.split_once('(') else {
        return false;
    };
    let Some(arguments) = arguments.strip_suffix(')') else {
        return false;
    };
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if SIZED_COLUMN_DATA_TYPES.contains(&name) {
        is_number(arguments)
    } else if PRECISION_COLUMN_DATA_TYPES.contains(&name) {
        matches!(arguments.split_once(", "), Some((precision, scale)) if is_number(precision) && is_number(scale))
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_listed_types() {
        for data_type in [
            "integer",
            "text",
            "double precision",
            "varchar(255)",
            "char(4)",
            "numeric(10, 2)",
            "decimal(8, 4)",
            "nvarchar(255)",
            "nvarchar(max)",
            "varchar(max)",
            "datetimeoffset(7)",
            "datetime2(3)",
            "bit",
            "uniqueidentifier",
            "timestamptz(6)",
            "timetz(6)",
            "jsonb",
            "uuid",
            "int4range",
        ] {
            assert_eq!(DataTypeNode::new(data_type).unwrap().data_type(), data_type);
        }
    }

    #[test]
    fn rejects_everything_else() {
        for data_type in [
            "",
            "Integer",
            "text; drop table wizard",
            "varchar(abc)",
            "nvarchar",
            "nvarchar(MAX)",
            "nvarchar(max, 1)",
            "char(max)",
            "bit(1)",
            "varchar()",
            "varchar(1, 2)",
            "varchar(255",
            "numeric(10,2)",
            "numeric(10)",
            "integer(4)",
            "int4range(1)",
            "integer)",
            "varchar(255))",
            "varchar (255)",
            "serial primary key",
            "point",
        ] {
            assert!(
                matches!(DataTypeNode::new(data_type), Err(Error::InvalidDataType { data_type: bad }) if bad == data_type),
                "{data_type:?} was accepted"
            );
        }
    }
}
