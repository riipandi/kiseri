use super::*;
use crate::value::Value;

fn ident(name: &str) -> IdentifierNode {
    IdentifierNode { name: name.into() }
}

fn table(name: &str) -> TableNode {
    TableNode {
        table: SchemableIdentifierNode {
            schema: None,
            identifier: ident(name),
        },
    }
}

fn column_of(table_name: &str, column: &str) -> ReferenceNode {
    ReferenceNode {
        column: ReferenceColumn::Column(ColumnNode { column: ident(column) }),
        table: Some(table(table_name)),
    }
}

fn aliased(table_name: &str, alias: &str) -> ExpressionNode {
    ExpressionNode::Alias(AliasNode {
        node: Box::new(ExpressionNode::Table(table(table_name))),
        alias: ident(alias),
    })
}

fn compare(left: ReferenceNode, operator: &str, right: ExpressionNode) -> ExpressionNode {
    ExpressionNode::BinaryOperation(BinaryOperationNode {
        left_operand: Box::new(ExpressionNode::Reference(left)),
        operator: OperatorNode {
            operator: operator.into(),
        },
        right_operand: Box::new(right),
    })
}

fn value(value: impl Into<Value>) -> ExpressionNode {
    ExpressionNode::Value(ValueNode {
        value: value.into(),
        immediate: false,
    })
}

/// ```sql
/// select "w"."first_name", "h"."name" as "house"
/// from "wizard" as "w"
/// inner join "house" as "h" on "w"."house_id" = "h"."id"
/// where "w"."first_name" = ? and "w"."id" > ?
/// order by "w"."last_name" asc
/// ```
fn wizard_and_house() -> RootNode {
    RootNode::Select(Box::new(SelectQueryNode {
        from: Some(FromNode {
            froms: vec![aliased("wizard", "w")],
        }),
        selections: vec![
            SelectionNode {
                selection: SelectionNodeChild::Reference(column_of("w", "first_name")),
            },
            SelectionNode {
                selection: SelectionNodeChild::Alias(AliasNode {
                    node: Box::new(ExpressionNode::Reference(column_of("h", "name"))),
                    alias: ident("house"),
                }),
            },
        ],
        joins: vec![JoinNode {
            join_type: JoinType::InnerJoin,
            table: aliased("house", "h"),
            on: Some(OnNode {
                on: compare(column_of("w", "house_id"), "=", ExpressionNode::Reference(column_of("h", "id"))),
            }),
        }],
        group_by: None,
        order_by: Some(OrderByNode {
            items: vec![OrderByItemNode {
                order_by: ExpressionNode::Reference(column_of("w", "last_name")),
                direction: Some(RawNode {
                    sql_fragments: vec!["asc".into()],
                    parameters: vec![],
                }),
            }],
        }),
        where_: Some(WhereNode {
            where_: ExpressionNode::And(AndNode {
                left: Box::new(compare(column_of("w", "first_name"), "=", value("Harry"))),
                right: Box::new(compare(column_of("w", "id"), ">", value(1_i64))),
            }),
        }),
        limit: None,
        offset: None,
        having: None,
    }))
}

struct Identity;
impl OperationNodeTransformer for Identity {}

#[test]
fn identity_transformer_returns_an_equal_tree() {
    let tree = wizard_and_house();
    assert_eq!(Identity.transform_root(tree.clone()), tree);
}

#[derive(Default)]
struct Shout;
impl OperationNodeTransformer for Shout {
    fn transform_identifier(&mut self, node: IdentifierNode) -> IdentifierNode {
        IdentifierNode {
            name: node.name.to_uppercase(),
        }
    }
}

#[test]
fn transformer_overrides_reach_nested_children() {
    let RootNode::Select(select) = Shout.transform_root(wizard_and_house()) else {
        panic!("a select stays a select");
    };
    let join = &select.joins[0];
    let ExpressionNode::Alias(alias) = &join.table else {
        panic!("join table is aliased")
    };
    assert_eq!(alias.alias.name, "H");
    let ExpressionNode::Table(table) = &*alias.node else {
        panic!("aliased node is a table")
    };
    assert_eq!(table.table.identifier.name, "HOUSE");
}

#[derive(Default)]
struct Counter {
    identifiers: Vec<String>,
    values: Vec<Value>,
    operators: Vec<String>,
    raw: Vec<String>,
}

impl OperationNodeVisitor for Counter {
    fn visit_identifier(&mut self, node: &IdentifierNode) {
        self.identifiers.push(node.name.clone());
    }
    fn visit_value(&mut self, node: &ValueNode) {
        self.values.push(node.value.clone());
    }
    fn visit_operator(&mut self, node: &OperatorNode) {
        self.operators.push(node.operator.clone());
    }
    fn visit_raw(&mut self, node: &RawNode) {
        self.raw.extend(node.sql_fragments.iter().cloned());
    }
}

#[test]
fn visitor_reaches_every_clause_of_a_select() {
    let mut counter = Counter::default();
    counter.visit_root(&wizard_and_house());

    // The visitor follows field order, so `from` comes before `selections`.
    let expected = [
        // from
        "wizard",
        "w", //
        // selections
        "first_name",
        "w",
        "name",
        "h",
        "house", //
        // join table, then its on
        "house",
        "h",
        "house_id",
        "w",
        "id",
        "h", //
        // order by
        "last_name",
        "w", //
        // where
        "first_name",
        "w",
        "id",
        "w",
    ];
    assert_eq!(counter.identifiers, expected);
    assert_eq!(counter.operators, ["=", "=", ">"]);
    assert_eq!(counter.values, [Value::Text("Harry".into()), Value::I64(1)]);
    assert_eq!(counter.raw, ["asc"]);
}
