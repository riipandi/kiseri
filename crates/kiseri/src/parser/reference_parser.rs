//! Mirrors Kysely's `parser/reference-parser.ts`.

use super::order_by_parser::{OrderByDirection, parse_order_by_item};
use super::{identifier, split_alias};
use crate::operation_node::{
    AliasNode, ColumnNode, ExpressionNode, ReferenceColumn, ReferenceNode, SchemableIdentifierNode, SelectionNodeChild,
    TableNode,
};
use crate::query_builder::SelectQueryBuilder;
use crate::{Error, Expression, Result};

/// Parses `column`, `table.column`, and `schema.table.column`.
///
/// `*` is an ordinary column name here, as in Kysely: `*` and `w.*` become a column named `*`,
/// which the compiler quotes. Selecting every column goes through `parse_select_all`.
pub(crate) fn parse_string_reference(reference: &str) -> Result<ReferenceNode> {
    let parts: Vec<&str> = reference.split('.').map(str::trim).collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err(Error::InvalidReference {
            reference: reference.to_owned(),
        });
    }
    let (table, column) = match parts[..] {
        [column] => (None, column),
        [table, column] => (Some((None, table)), column),
        [schema, table, column] => (Some((Some(schema), table)), column),
        _ => {
            return Err(Error::InvalidReference {
                reference: reference.to_owned(),
            });
        }
    };
    Ok(ReferenceNode {
        column: ReferenceColumn::Column(parse_column_name(column)),
        table: table.map(|(schema, name)| TableNode {
            table: SchemableIdentifierNode {
                schema: schema.map(identifier),
                identifier: identifier(name),
            },
        }),
    })
}

/// Parses a reference followed by an optional ` as alias`.
pub(crate) fn parse_aliased_string_reference(reference: &str) -> Result<SelectionNodeChild> {
    let (reference, alias) = split_alias(reference)?;
    let reference = parse_string_reference(reference)?;
    Ok(match alias {
        Some(alias) => SelectionNodeChild::Alias(AliasNode {
            node: Box::new(ExpressionNode::Reference(reference)),
            alias: identifier(alias),
        }),
        None => SelectionNodeChild::Reference(reference),
    })
}

/// A column name taken as written: a dot is part of the name, and the compiler quotes it.
pub(crate) fn parse_column_name(column: &str) -> ColumnNode {
    ColumnNode {
        column: identifier(column),
    }
}

/// Parses `column`, `column asc`, and `column desc` for an index column; any other word after the
/// name is an [`Error::InvalidOrderDirection`].
pub(crate) fn parse_ordered_column_name(column: &str) -> Result<ExpressionNode> {
    match column.split_once(' ') {
        None => Ok(ExpressionNode::Column(parse_column_name(column))),
        Some((name, direction)) => {
            let direction = OrderByDirection::try_from(direction.trim())?;
            let item = parse_order_by_item(ExpressionNode::Column(parse_column_name(name.trim())), Some(direction));
            Ok(ExpressionNode::OrderByItem(Box::new(item)))
        }
    }
}

/// What may stand where a column is expected: a `column`, `table.column`, or `schema.table.column`
/// string, an [`Expression`], or a subquery.
///
/// A malformed string is an error that `compile()` returns.
///
/// Since v0.1.0.
pub trait IntoReference {
    /// Parses the reference into a node, or returns the error it carries.
    fn into_reference(self) -> Result<ExpressionNode>;
}

impl IntoReference for &str {
    fn into_reference(self) -> Result<ExpressionNode> {
        parse_string_reference(self).map(ExpressionNode::Reference)
    }
}

impl IntoReference for String {
    fn into_reference(self) -> Result<ExpressionNode> {
        self.as_str().into_reference()
    }
}

impl IntoReference for Expression {
    fn into_reference(self) -> Result<ExpressionNode> {
        self.into_node()
    }
}

impl IntoReference for SelectQueryBuilder {
    fn into_reference(self) -> Result<ExpressionNode> {
        self.into_node()
    }
}

/// The arguments of a function call: an array or a `Vec` of one kind of reference, a tuple of
/// mixed kinds, or `()` for none.
///
/// Each item is read as a reference, as in Kysely: a string is a column, so a value goes through
/// `eb.val` and a literal through `eb.lit`. `["first_name"]` and `("first_name", eb.val(""))` are
/// arguments; `eb.val("")` alone is not, so a single argument is `[x]` or `(x,)`.
///
/// Since v0.1.0.
pub trait IntoArguments {
    /// Parses the arguments into nodes, or returns the first error they carry.
    fn into_arguments(self) -> Result<Vec<ExpressionNode>>;
}

impl IntoArguments for () {
    fn into_arguments(self) -> Result<Vec<ExpressionNode>> {
        Ok(Vec::new())
    }
}

impl<R: IntoReference, const N: usize> IntoArguments for [R; N] {
    fn into_arguments(self) -> Result<Vec<ExpressionNode>> {
        self.into_iter().map(IntoReference::into_reference).collect()
    }
}

impl<R: IntoReference> IntoArguments for Vec<R> {
    fn into_arguments(self) -> Result<Vec<ExpressionNode>> {
        self.into_iter().map(IntoReference::into_reference).collect()
    }
}

macro_rules! tuple_arguments {
    ($(($($name:ident),+))+) => {$(
        impl<$($name: IntoReference),+> IntoArguments for ($($name,)+) {
            #[allow(non_snake_case)]
            fn into_arguments(self) -> Result<Vec<ExpressionNode>> {
                let ($($name,)+) = self;
                Ok(vec![$($name.into_reference()?),+])
            }
        }
    )+};
}

tuple_arguments! {
    (A)
    (A, B)
    (A, B, C)
    (A, B, C, D)
    (A, B, C, D, E)
    (A, B, C, D, E, F)
}

/// One name or a list of names: `"first_name"`, `["first_name", "last_name"]`, or a `Vec` of them.
///
/// Used where Kysely takes one selection or an array of them (`select`, `group_by`, `returning`,
/// `columns`).
///
/// Since v0.1.0.
pub trait IntoNames {
    /// The names, in order.
    fn into_names(self) -> Vec<String>;
}

impl IntoNames for &str {
    fn into_names(self) -> Vec<String> {
        vec![self.to_owned()]
    }
}

impl IntoNames for String {
    fn into_names(self) -> Vec<String> {
        vec![self]
    }
}

impl<S: AsRef<str>, const N: usize> IntoNames for [S; N] {
    fn into_names(self) -> Vec<String> {
        self.iter().map(|name| name.as_ref().to_owned()).collect()
    }
}

impl<S: AsRef<str>> IntoNames for Vec<S> {
    fn into_names(self) -> Vec<String> {
        self.iter().map(|name| name.as_ref().to_owned()).collect()
    }
}

impl<S: AsRef<str>> IntoNames for &[S] {
    fn into_names(self) -> Vec<String> {
        self.iter().map(|name| name.as_ref().to_owned()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(schema: Option<&str>, table: Option<&str>, column: &str) -> ReferenceNode {
        ReferenceNode {
            column: ReferenceColumn::Column(parse_column_name(column)),
            table: table.map(|name| TableNode {
                table: SchemableIdentifierNode {
                    schema: schema.map(identifier),
                    identifier: identifier(name),
                },
            }),
        }
    }

    #[test]
    fn parses_references_of_one_to_three_parts() {
        let cases = [
            ("first_name", reference(None, None, "first_name")),
            ("wizard.first_name", reference(None, Some("wizard"), "first_name")),
            (
                "hogwarts.wizard.first_name",
                reference(Some("hogwarts"), Some("wizard"), "first_name"),
            ),
            (" wizard . first_name ", reference(None, Some("wizard"), "first_name")),
            // `*` is a plain column name; `select_all` is the way to select everything.
            ("*", reference(None, None, "*")),
            ("w.*", reference(None, Some("w"), "*")),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_string_reference(input).unwrap(), expected, "input {input:?}");
        }
    }

    #[test]
    fn names_take_one_or_many() {
        assert_eq!("a".into_names(), ["a"]);
        assert_eq!(String::from("a").into_names(), ["a"]);
        assert_eq!(["a", "b"].into_names(), ["a", "b"]);
        assert_eq!(vec![String::from("a")].into_names(), ["a"]);
        assert_eq!((&["a", "b"][..]).into_names(), ["a", "b"]);
    }

    #[test]
    fn rejects_malformed_references() {
        for input in ["", " ", "s.t.c.d", "a.", ".a", "a..b", "wizard.first_name."] {
            assert!(
                matches!(parse_string_reference(input), Err(Error::InvalidReference { reference }) if reference == input),
                "input {input:?}"
            );
        }
    }

    fn alias_of(reference: ReferenceNode, alias: &str) -> SelectionNodeChild {
        SelectionNodeChild::Alias(AliasNode {
            node: Box::new(ExpressionNode::Reference(reference)),
            alias: identifier(alias),
        })
    }

    #[test]
    fn parses_aliased_references() {
        let cases = [
            ("name", SelectionNodeChild::Reference(reference(None, None, "name"))),
            ("h.name", SelectionNodeChild::Reference(reference(None, Some("h"), "name"))),
            ("h.name as house", alias_of(reference(None, Some("h"), "name"), "house")),
            ("name AS house", alias_of(reference(None, None, "name"), "house")),
            (
                "hogwarts.h.name as house",
                alias_of(reference(Some("hogwarts"), Some("h"), "name"), "house"),
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_aliased_string_reference(input).unwrap(), expected, "input {input:?}");
        }
    }

    #[test]
    fn rejects_malformed_aliased_references() {
        let alias = |input: &str| matches!(parse_aliased_string_reference(input), Err(Error::InvalidAlias { alias }) if alias == input);
        let reference = |input: &str, bad: &str| matches!(parse_aliased_string_reference(input), Err(Error::InvalidReference { reference }) if reference == bad);
        assert!(alias("name as a as b"));
        assert!(alias("name as "));
        assert!(reference("s.t.c.d as x", "s.t.c.d"));
        assert!(reference("", ""));
    }
}
