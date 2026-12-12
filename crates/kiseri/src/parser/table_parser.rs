//! Mirrors Kysely's `parser/table-parser.ts`.

use super::{identifier, split_alias};
use crate::operation_node::{AliasNode, ExpressionNode, SchemableIdentifierNode, TableNode};
use crate::{Error, Result};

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
            assert_eq!(parse_aliased_table(input), Ok(expected), "input {input:?}");
        }
    }

    #[test]
    fn rejects_malformed_tables() {
        let reference = |input: &str| Error::InvalidReference {
            reference: input.to_owned(),
        };
        let alias = |input: &str| Error::InvalidAlias {
            alias: input.to_owned(),
        };
        let cases = [
            ("a.b.c", reference("a.b.c")),
            ("a.b.c as w", reference("a.b.c")),
            ("", reference("")),
            (" ", reference("")),
            ("hogwarts.", reference("hogwarts.")),
            (".wizard", reference(".wizard")),
            ("hogwarts..wizard", reference("hogwarts..wizard")),
            (" as w", reference("")),
            ("a as b as c", alias("a as b as c")),
            ("a AS b As c", alias("a AS b As c")),
            ("wizard as ", alias("wizard as ")),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_aliased_table(input), Err(expected), "input {input:?}");
        }
    }
}
