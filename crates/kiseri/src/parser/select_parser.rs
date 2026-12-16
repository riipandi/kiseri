//! Mirrors Kysely's `parser/select-parser.ts`.

use super::reference_parser::parse_aliased_string_reference;
use super::table_parser::parse_table;
use crate::Result;
use crate::operation_node::{ReferenceColumn, ReferenceNode, SelectAllNode, SelectionNode, SelectionNodeChild};

/// Parses one item of a `select` list: `column`, `table.column`, either with ` as alias`.
pub(crate) fn parse_select_expression(selection: &str) -> Result<SelectionNode> {
    Ok(SelectionNode {
        selection: parse_aliased_string_reference(selection)?,
    })
}

/// A bare `*`.
pub(crate) fn parse_select_all() -> SelectionNode {
    SelectionNode {
        selection: SelectionNodeChild::SelectAll(SelectAllNode),
    }
}

/// `table.*`, the table as `table` or `schema.table`.
pub(crate) fn parse_select_all_from(table: &str) -> Result<SelectionNode> {
    Ok(SelectionNode {
        selection: SelectionNodeChild::Reference(parse_table_wildcard(table)?),
    })
}

/// The reference `table.*`, the table as `table` or `schema.table`.
pub(crate) fn parse_table_wildcard(table: &str) -> Result<ReferenceNode> {
    Ok(ReferenceNode {
        column: ReferenceColumn::SelectAll(SelectAllNode),
        table: Some(parse_table(table)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;
    use crate::operation_node::{ColumnNode, IdentifierNode, SchemableIdentifierNode, TableNode};

    fn ident(name: &str) -> IdentifierNode {
        IdentifierNode { name: name.into() }
    }

    #[test]
    fn select_all_is_not_a_column_named_star() {
        assert_eq!(parse_select_all().selection, SelectionNodeChild::SelectAll(SelectAllNode));
        // `select("*")` stays a column named `*`, as in Kysely.
        assert_eq!(
            parse_select_expression("*").unwrap().selection,
            SelectionNodeChild::Reference(ReferenceNode {
                column: ReferenceColumn::Column(ColumnNode { column: ident("*") }),
                table: None,
            })
        );
    }

    #[test]
    fn select_all_from_qualifies_the_star() {
        let expected = |schema: Option<&str>, table: &str| {
            SelectionNodeChild::Reference(ReferenceNode {
                column: ReferenceColumn::SelectAll(SelectAllNode),
                table: Some(TableNode {
                    table: SchemableIdentifierNode {
                        schema: schema.map(ident),
                        identifier: ident(table),
                    },
                }),
            })
        };
        assert_eq!(parse_select_all_from("wizard").unwrap().selection, expected(None, "wizard"));
        assert_eq!(
            parse_select_all_from("hogwarts.wizard").unwrap().selection,
            expected(Some("hogwarts"), "wizard")
        );
        assert!(matches!(
            parse_select_all_from("a.b.c"),
            Err(Error::InvalidReference { reference }) if reference == "a.b.c"
        ));
    }

    #[test]
    fn select_expression_wraps_an_aliased_reference() {
        let selection = parse_select_expression("h.name as house").unwrap();
        let SelectionNodeChild::Alias(alias) = selection.selection else {
            panic!("an aliased selection is an alias node");
        };
        assert_eq!(alias.alias, ident("house"));
        assert!(matches!(
            parse_select_expression("h.name as a as b"),
            Err(Error::InvalidAlias { alias }) if alias == "h.name as a as b"
        ));
    }
}
