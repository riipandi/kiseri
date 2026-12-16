//! Mirrors Kysely's `parser/insert-values-parser.ts`, for rows of plain values.
//!
//! Kysely reads each row as an object: its keys are the columns, and a key missing from a row is
//! `default` in that row. A row here is a list of `(column, value)` pairs with the same rules.

use std::collections::HashMap;

use super::value_parser::parse_value;
use crate::Value;
use crate::operation_node::{
    ColumnNode, DefaultInsertValueNode, ExpressionNode, PrimitiveValueListNode, ValueListNode, ValuesItemNode,
    ValuesNode,
};
use crate::parser::reference_parser::parse_column_name;

type Row = Vec<(String, Value)>;

/// One row or several rows of `(column, value)` pairs.
///
/// A row is an array or `Vec` of pairs, and several rows are an array or `Vec` of rows. The
/// columns of the insert are every column named in any row, in order of first appearance; a row
/// that leaves one out writes `default` for it, and a column repeated within a row keeps its last
/// value.
///
/// Since v0.1.0.
pub trait IntoRows {
    /// The rows as `(column, value)` pairs.
    fn into_rows(self) -> Vec<Vec<(String, Value)>>;
}

/// One row of an insert, for a type that is a row by itself: the `New<Name>` struct that
/// `#[derive(Table)]` writes. A `Vec` or an array of such rows is [`IntoRows`], and so is one row
/// of the type, which the type implements itself.
///
/// Since v0.1.0.
pub trait IntoRow {
    /// The row as `(column, value)` pairs; a column the row leaves out is `default`.
    fn into_row(self) -> Vec<(String, Value)>;
}

impl<R: IntoRow> IntoRows for Vec<R> {
    fn into_rows(self) -> Vec<Row> {
        self.into_iter().map(IntoRow::into_row).collect()
    }
}

impl<R: IntoRow, const N: usize> IntoRows for [R; N] {
    fn into_rows(self) -> Vec<Row> {
        self.into_iter().map(IntoRow::into_row).collect()
    }
}

fn row<C: AsRef<str>>(pairs: impl IntoIterator<Item = (C, Value)>) -> Row {
    pairs
        .into_iter()
        .map(|(column, value)| (column.as_ref().to_owned(), value))
        .collect()
}

impl<C: AsRef<str>, const N: usize> IntoRows for [(C, Value); N] {
    fn into_rows(self) -> Vec<Row> {
        vec![row(self)]
    }
}

impl<C: AsRef<str>> IntoRows for Vec<(C, Value)> {
    fn into_rows(self) -> Vec<Row> {
        vec![row(self)]
    }
}

impl<C: AsRef<str>, const N: usize, const M: usize> IntoRows for [[(C, Value); N]; M] {
    fn into_rows(self) -> Vec<Row> {
        self.into_iter().map(row).collect()
    }
}

impl<C: AsRef<str>, const N: usize> IntoRows for Vec<[(C, Value); N]> {
    fn into_rows(self) -> Vec<Row> {
        self.into_iter().map(row).collect()
    }
}

impl<C: AsRef<str>> IntoRows for Vec<Vec<(C, Value)>> {
    fn into_rows(self) -> Vec<Row> {
        self.into_iter().map(row).collect()
    }
}

/// The columns and the rows of an insert.
///
/// Rows with no column at all give no values, so the compiler reports an empty insert.
pub(crate) fn parse_insert_expression(rows: Vec<Row>) -> (Vec<ColumnNode>, ValuesNode) {
    let mut indexes: HashMap<&str, usize> = HashMap::new();
    let mut columns: Vec<&str> = Vec::new();
    for (column, _) in rows.iter().flatten() {
        indexes.entry(column).or_insert_with(|| {
            columns.push(column);
            columns.len() - 1
        });
    }
    if columns.is_empty() {
        return (Vec::new(), ValuesNode { values: Vec::new() });
    }

    let items = rows
        .iter()
        .map(|row| {
            let mut cells: Vec<Option<&Value>> = vec![None; columns.len()];
            for (column, value) in row {
                cells[indexes[column.as_str()]] = Some(value);
            }
            if cells.iter().all(Option::is_some) {
                ValuesItemNode::PrimitiveValueList(PrimitiveValueListNode {
                    values: cells.into_iter().flatten().cloned().collect(),
                })
            } else {
                ValuesItemNode::ValueList(ValueListNode {
                    values: cells
                        .into_iter()
                        .map(|cell| match cell {
                            Some(value) => parse_value(value.clone()),
                            None => ExpressionNode::DefaultInsertValue(DefaultInsertValueNode),
                        })
                        .collect(),
                })
            }
        })
        .collect();
    let nodes = columns.into_iter().map(parse_column_name).collect();
    (nodes, ValuesNode { values: items })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Value {
        Value::Text(value.into())
    }

    fn names(columns: &[ColumnNode]) -> Vec<&str> {
        columns.iter().map(|c| c.column.name.as_str()).collect()
    }

    #[test]
    fn one_row_is_a_primitive_list() {
        let rows = [("first_name", text("Hermione")), ("house_id", Value::I64(1))].into_rows();
        let (columns, values) = parse_insert_expression(rows);
        assert_eq!(names(&columns), ["first_name", "house_id"]);
        assert_eq!(
            values.values,
            [ValuesItemNode::PrimitiveValueList(PrimitiveValueListNode {
                values: vec![text("Hermione"), Value::I64(1)]
            })]
        );
    }

    #[test]
    fn a_missing_column_is_default() {
        let rows = vec![
            vec![("first_name", text("Harry"))],
            vec![("house_id", Value::I64(1)), ("first_name", text("Ron"))],
        ]
        .into_rows();
        let (columns, values) = parse_insert_expression(rows);
        assert_eq!(names(&columns), ["first_name", "house_id"]);
        assert_eq!(
            values.values,
            [
                ValuesItemNode::ValueList(ValueListNode {
                    values: vec![
                        parse_value(text("Harry")),
                        ExpressionNode::DefaultInsertValue(DefaultInsertValueNode)
                    ]
                }),
                ValuesItemNode::PrimitiveValueList(PrimitiveValueListNode {
                    values: vec![text("Ron"), Value::I64(1)]
                }),
            ]
        );
    }

    #[test]
    fn a_repeated_column_keeps_the_last_value() {
        let (columns, values) =
            parse_insert_expression([("name", text("Tom")), ("name", text("Voldemort"))].into_rows());
        assert_eq!(names(&columns), ["name"]);
        assert_eq!(
            values.values,
            [ValuesItemNode::PrimitiveValueList(PrimitiveValueListNode {
                values: vec![text("Voldemort")]
            })]
        );
    }

    #[test]
    fn no_columns_gives_no_rows() {
        for rows in [
            Vec::<Vec<(&str, Value)>>::new().into_rows(),
            vec![Vec::<(&str, Value)>::new(); 2].into_rows(),
        ] {
            let (columns, values) = parse_insert_expression(rows);
            assert!(columns.is_empty());
            assert!(values.values.is_empty());
        }
    }
}
