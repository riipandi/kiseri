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

fn compare(left: ReferenceNode, operator: Op, right: ExpressionNode) -> ExpressionNode {
    ExpressionNode::BinaryOperation(BinaryOperationNode {
        left_operand: Box::new(ExpressionNode::Reference(left)),
        operator: OperatorNode { operator },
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
        front_modifiers: vec![],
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
                on: compare(
                    column_of("w", "house_id"),
                    Op::Eq,
                    ExpressionNode::Reference(column_of("h", "id")),
                ),
            }),
        }],
        group_by: None,
        order_by: Some(OrderByNode {
            items: vec![OrderByItemNode {
                order_by: ExpressionNode::Reference(column_of("w", "last_name")),
                direction: Some(RawNode::new("asc", vec![])),
            }],
        }),
        where_: Some(WhereNode {
            where_: ExpressionNode::And(AndNode {
                left: Box::new(compare(column_of("w", "first_name"), Op::Eq, value("Harry"))),
                right: Box::new(compare(column_of("w", "id"), Op::Gt, value(1_i64))),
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
    operators: Vec<Op>,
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
        self.raw.extend(node.sql_fragments().iter().cloned());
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
    assert_eq!(counter.operators, [Op::Eq, Op::Eq, Op::Gt]);
    assert_eq!(counter.values, [Value::Text("Harry".into()), Value::I64(1)]);
    assert_eq!(counter.raw, ["asc"]);
}

fn custom_operator_comparison() -> ExpressionNode {
    ExpressionNode::BinaryOperation(BinaryOperationNode {
        left_operand: Box::new(ExpressionNode::Reference(column_of("w", "first_name"))),
        operator: OperatorNode {
            operator: Op::Custom(RawNode::from_fragments(
                vec!["sounds like ".into(), "".into()],
                vec![value("Potter")],
            )),
        },
        right_operand: Box::new(value("Harry")),
    })
}

#[test]
fn visitor_and_transformer_reach_the_raw_sql_of_a_custom_operator() {
    #[derive(Default)]
    struct RawAndValues {
        raw: Vec<String>,
        values: Vec<Value>,
    }
    impl OperationNodeVisitor for RawAndValues {
        fn visit_raw(&mut self, node: &RawNode) {
            self.raw.extend(node.sql_fragments().iter().cloned());
            for parameter in node.parameters() {
                self.visit_expression(parameter);
            }
        }
        fn visit_value(&mut self, node: &ValueNode) {
            self.values.push(node.value.clone());
        }
    }
    let mut seen = RawAndValues::default();
    seen.visit_expression(&custom_operator_comparison());
    assert_eq!(seen.raw, ["sounds like ", ""]);
    assert_eq!(seen.values, [Value::Text("Potter".into()), Value::Text("Harry".into())]);

    struct Replace;
    impl OperationNodeTransformer for Replace {
        fn transform_raw(&mut self, node: RawNode) -> RawNode {
            RawNode::new("soundex ", node.parameters().to_vec())
        }
    }
    let ExpressionNode::BinaryOperation(node) = Replace.transform_expression(custom_operator_comparison()) else {
        panic!("a binary operation stays one");
    };
    let Op::Custom(raw) = node.operator.operator else {
        panic!("a custom operator stays custom");
    };
    assert_eq!(raw.sql_fragments(), ["soundex ", ""]);
}

fn cast_of_a_reference() -> ExpressionNode {
    ExpressionNode::Cast(CastNode {
        node: Box::new(ExpressionNode::Reference(column_of("w", "first_name"))),
        data_type: Box::new(ExpressionNode::DataType(DataTypeNode::new("varchar(20)").unwrap())),
    })
}

#[test]
fn visitor_and_transformer_reach_both_sides_of_a_cast() {
    let mut counter = Counter::default();
    counter.visit_expression(&cast_of_a_reference());
    assert_eq!(counter.identifiers, ["first_name", "w"]);

    let ExpressionNode::Cast(cast) = Shout.transform_expression(cast_of_a_reference()) else {
        panic!("a cast stays a cast");
    };
    let ExpressionNode::Reference(reference) = *cast.node else {
        panic!("the cast keeps its expression");
    };
    assert_eq!(reference.table.unwrap().table.identifier.name, "W");
    assert!(matches!(*cast.data_type, ExpressionNode::DataType(_)));
}
