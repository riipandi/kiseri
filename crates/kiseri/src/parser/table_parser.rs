//! Mirrors Kysely's `parser/table-parser.ts`.

use super::{identifier, split_alias};
use crate::operation_node::{AliasNode, ExpressionNode, SchemableIdentifierNode, TableNode};
use crate::{AliasedExpression, Error, Result};

/// What may stand where a table is expected: `table`, `schema.table`, or either followed by
/// ` as alias`, or an [`AliasedExpression`] (a subquery or raw SQL with its alias).
///
/// A malformed string is an error that `compile()` returns.
///
/// Since v0.1.0.
pub trait IntoTable {
    /// Parses the table into a node, or returns the error it carries.
    fn into_table(self) -> Result<ExpressionNode>;
}

impl IntoTable for &str {
    fn into_table(self) -> Result<ExpressionNode> {
        parse_aliased_table(self)
    }
}

impl IntoTable for String {
    fn into_table(self) -> Result<ExpressionNode> {
        parse_aliased_table(&self)
    }
}

impl IntoTable for AliasedExpression {
    fn into_table(self) -> Result<ExpressionNode> {
        self.into_alias_node().map(ExpressionNode::Alias)
    }
}

/// What may stand where a write statement names its table (`insert_into`, `update_table`,
/// `delete_from`, `merge_into`): a `table` or `schema.table` string, or a
/// [`TableRef`](crate::table::TableRef) handle. An [`AliasedExpression`] does not fit: a write
/// targets a table, not a subquery.
///
/// A malformed string is an error that `compile()` returns.
///
/// Since v0.1.0.
pub trait IntoWriteTable {
    /// Parses the table, with the ` as alias` a string may carry (`update`, `delete`, and `merge`
    /// take one), or returns the error it carries.
    fn into_aliased_table(self) -> Result<ExpressionNode>;

    /// Parses the table where an alias is not read (`insert into`): the string is one table name,
    /// or `schema.table`.
    fn into_plain_table(self) -> Result<TableNode>;
}

impl IntoWriteTable for &str {
    fn into_aliased_table(self) -> Result<ExpressionNode> {
        parse_aliased_table(self)
    }

    fn into_plain_table(self) -> Result<TableNode> {
        parse_table(self)
    }
}

/// What may stand where `update_table` and `delete_from` name their tables: anything
/// [`IntoWriteTable`] takes, or an array or a `Vec` of them, for MySQL and MariaDB's
/// `update a, b set ..` and `delete from a, b using ..`. An empty list is an error that `compile()`
/// returns.
///
/// Since v0.5.0.
pub trait IntoWriteTables {
    /// Parses the tables, in order, or returns the first error.
    fn into_aliased_tables(self) -> Result<Vec<ExpressionNode>>;
}

impl<T: IntoWriteTable> IntoWriteTables for T {
    fn into_aliased_tables(self) -> Result<Vec<ExpressionNode>> {
        Ok(vec![self.into_aliased_table()?])
    }
}

impl<T: IntoWriteTable, const N: usize> IntoWriteTables for [T; N] {
    fn into_aliased_tables(self) -> Result<Vec<ExpressionNode>> {
        write_tables(self)
    }
}

impl<T: IntoWriteTable> IntoWriteTables for Vec<T> {
    fn into_aliased_tables(self) -> Result<Vec<ExpressionNode>> {
        write_tables(self)
    }
}

fn write_tables<T: IntoWriteTable>(tables: impl IntoIterator<Item = T>) -> Result<Vec<ExpressionNode>> {
    let tables: Vec<_> = tables
        .into_iter()
        .map(IntoWriteTable::into_aliased_table)
        .collect::<Result<_>>()?;
    if tables.is_empty() {
        return Err(Error::InvalidReference {
            reference: String::new(),
        });
    }
    Ok(tables)
}

/// Parses `table`, `schema.table`, and either followed by ` as alias`.
///
/// Kysely keeps the first two dot parts and drops the rest, and treats `AS` as part of the name;
/// here a third dot part, an empty part, a second ` as `, and an empty alias are errors.
pub(crate) fn parse_aliased_table(from: &str) -> Result<ExpressionNode> {
    let (table, alias) = split_alias(from)?;
    let table = parse_table(table)?;
    Ok(match alias {
        Some(alias) => ExpressionNode::Alias(AliasNode {
            node: Box::new(ExpressionNode::Table(table)),
            alias: identifier(alias),
        }),
        None => ExpressionNode::Table(table),
    })
}

/// Parses `table` or `schema.table`.
pub(crate) fn parse_table(from: &str) -> Result<TableNode> {
    let invalid = || Error::InvalidReference {
        reference: from.to_owned(),
    };
    let parts: Vec<&str> = from.split('.').map(str::trim).collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err(invalid());
    }
    let (schema, name) = match parts[..] {
        [name] => (None, name),
        [schema, name] => (Some(identifier(schema)), name),
        _ => return Err(invalid()),
    };
    Ok(TableNode {
        table: SchemableIdentifierNode {
            schema,
            identifier: identifier(name),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(schema: Option<&str>, name: &str) -> TableNode {
        TableNode {
            table: SchemableIdentifierNode {
                schema: schema.map(identifier),
                identifier: identifier(name),
            },
        }
    }

    fn aliased(schema: Option<&str>, name: &str, alias: &str) -> ExpressionNode {
        ExpressionNode::Alias(AliasNode {
            node: Box::new(ExpressionNode::Table(table(schema, name))),
            alias: identifier(alias),
        })
    }

    #[test]
    fn parses_tables_and_aliases() {
        let cases = [
            ("wizard", ExpressionNode::Table(table(None, "wizard"))),
            ("hogwarts.wizard", ExpressionNode::Table(table(Some("hogwarts"), "wizard"))),
            (" hogwarts . wizard ", ExpressionNode::Table(table(Some("hogwarts"), "wizard"))),
            ("wizard as w", aliased(None, "wizard", "w")),
            ("hogwarts.wizard as w", aliased(Some("hogwarts"), "wizard", "w")),
            ("wizard AS w", aliased(None, "wizard", "w")),
            ("wizard As w", aliased(None, "wizard", "w")),
            ("  wizard   as   w  ", aliased(None, "wizard", "w")),
            // `as` inside a name is part of the name.
            ("class", ExpressionNode::Table(table(None, "class"))),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_aliased_table(input).unwrap(), expected, "input {input:?}");
        }
    }

    #[test]
    fn rejects_malformed_tables() {
        let reference = |input: &str, bad: &str| matches!(parse_aliased_table(input), Err(Error::InvalidReference { reference }) if reference == bad);
        let alias =
            |input: &str| matches!(parse_aliased_table(input), Err(Error::InvalidAlias { alias }) if alias == input);
        assert!(reference("a.b.c", "a.b.c"));
        assert!(reference("a.b.c as w", "a.b.c"));
        assert!(reference("", ""));
        assert!(reference(" ", ""));
        assert!(reference("hogwarts.", "hogwarts."));
        assert!(reference(".wizard", ".wizard"));
        assert!(reference("hogwarts..wizard", "hogwarts..wizard"));
        assert!(reference(" as w", ""));
        assert!(alias("a as b as c"));
        assert!(alias("a AS b As c"));
        assert!(alias("wizard as "));
    }
}
