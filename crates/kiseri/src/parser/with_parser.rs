//! Mirrors Kysely's `parser/with-parser.ts`, for the name of a common table expression.

use super::identifier;
use super::reference_parser::parse_column_name;
use crate::operation_node::{CommonTableExpressionNameNode, SchemableIdentifierNode, TableNode};
use crate::{Error, Result};

/// Parses `name` or `name(column, column)`.
///
/// Kysely splits the text at the first parentheses and reads what it finds there; here the name
/// and each column must be non-empty, the parentheses must close at the end, and a name or a
/// column holds no parenthesis or comma. A dot is part of the name: a CTE has no schema.
pub(crate) fn parse_common_table_expression_name(name: &str) -> Result<CommonTableExpressionNameNode> {
    let invalid = || Error::InvalidReference {
        reference: name.to_owned(),
    };
    let name = name.trim();
    let (table, columns) = match name.split_once('(') {
        None => (name, Vec::new()),
        Some((table, rest)) => {
            let inside = rest.strip_suffix(')').ok_or_else(invalid)?;
            let columns = inside.split(',').map(str::trim).collect::<Vec<_>>();
            (table.trim(), columns)
        }
    };
    let plain = |part: &str| !part.is_empty() && !part.contains(['(', ')', ',']);
    if !plain(table) || !columns.iter().all(|column| plain(column)) {
        return Err(invalid());
    }
    Ok(CommonTableExpressionNameNode {
        table: TableNode {
            table: SchemableIdentifierNode {
                schema: None,
                identifier: identifier(table),
            },
        },
        columns: columns.into_iter().map(parse_column_name).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(name: &str) -> (String, Vec<String>) {
        let node = parse_common_table_expression_name(name).unwrap();
        (
            node.table.table.identifier.name,
            node.columns.into_iter().map(|c| c.column.name).collect(),
        )
    }

    #[test]
    fn parses_a_name_with_and_without_columns() {
        assert_eq!(parts("arnold"), ("arnold".to_owned(), vec![]));
        assert_eq!(
            parts(" ancestors ( name , parent ) "),
            ("ancestors".to_owned(), vec!["name".to_owned(), "parent".to_owned()])
        );
        assert_eq!(parts("a.b"), ("a.b".to_owned(), vec![]));
    }

    #[test]
    fn rejects_a_malformed_name() {
        for name in [
            "", " ", "(a)", "a(", "a(b", "a()", "a(b,)", "a(,b)", "a(b))", "a(b)c", "a(b(c))", "a)b(c)",
        ] {
            assert!(
                matches!(parse_common_table_expression_name(name), Err(Error::InvalidReference { reference }) if reference == name),
                "name {name:?}"
            );
        }
    }
}
