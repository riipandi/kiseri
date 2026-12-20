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
        with: None,
        distinct_on: vec![],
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
        set_operations: vec![],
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
        end_modifiers: vec![],
        raw_end_modifiers: vec![],
        explain: None,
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

/// ```sql
/// count(distinct "w"."id" order by "w"."last_name") filter(where "w"."id" > 1)
///   over(partition by "w"."house_id" order by "w"."year")
/// ```
fn windowed_count() -> ExpressionNode {
    let ordered = |name: &str| OrderByNode {
        items: vec![OrderByItemNode {
            order_by: ExpressionNode::Reference(column_of("w", name)),
            direction: None,
        }],
    };
    ExpressionNode::AggregateFunction(Box::new(AggregateFunctionNode {
        func: "count".into(),
        aggregated: vec![ExpressionNode::Reference(column_of("w", "id"))],
        distinct: true,
        order_by: Some(ordered("last_name")),
        within_group: None,
        filter: Some(WhereNode {
            where_: compare(column_of("w", "id"), Op::Gt, value(1)),
        }),
        over: Some(OverNode {
            partition_by: Some(PartitionByNode {
                items: vec![PartitionByItemNode {
                    partition_by: ExpressionNode::Reference(column_of("w", "house_id")),
                }],
            }),
            order_by: Some(ordered("year")),
        }),
    }))
}

fn case_over_a_function() -> ExpressionNode {
    ExpressionNode::Case(Box::new(CaseNode {
        value: Some(Box::new(ExpressionNode::Reference(column_of("w", "house_id")))),
        when: vec![WhenNode {
            condition: Box::new(value(1)),
            result: Some(Box::new(ExpressionNode::Function(FunctionNode {
                func: "upper".into(),
                arguments: vec![ExpressionNode::Reference(column_of("w", "first_name"))],
            }))),
        }],
        else_: Some(Box::new(value("Muggle"))),
        is_statement: false,
    }))
}

#[test]
fn visitor_and_transformer_reach_every_part_of_an_aggregate_function() {
    let mut counter = Counter::default();
    counter.visit_expression(&windowed_count());
    // The arguments, the inner order by, the filter, then the window.
    assert_eq!(
        counter.identifiers,
        ["id", "w", "last_name", "w", "id", "w", "house_id", "w", "year", "w"]
    );
    assert_eq!(counter.values, [Value::I64(1)]);

    let ExpressionNode::AggregateFunction(node) = Shout.transform_expression(windowed_count()) else {
        panic!("an aggregate function stays one");
    };
    assert_eq!(node.func, "count");
    assert!(node.distinct);
    let over = node.over.expect("the window is kept");
    let ExpressionNode::Reference(partition) = &over.partition_by.expect("partition by is kept").items[0].partition_by
    else {
        panic!("a partition key stays a reference");
    };
    assert_eq!(partition.table.as_ref().unwrap().table.identifier.name, "W");
    assert!(over.order_by.is_some() && node.order_by.is_some() && node.filter.is_some());
}

#[test]
fn visitor_and_transformer_reach_a_case_and_the_function_in_it() {
    let mut counter = Counter::default();
    counter.visit_expression(&case_over_a_function());
    assert_eq!(counter.identifiers, ["house_id", "w", "first_name", "w"]);
    assert_eq!(counter.values, [Value::I64(1), Value::Text("Muggle".into())]);

    let ExpressionNode::Case(node) = Shout.transform_expression(case_over_a_function()) else {
        panic!("a case stays one");
    };
    let ExpressionNode::Function(function) = node.when[0].result.as_deref().expect("the result is kept") else {
        panic!("a function stays one");
    };
    assert_eq!(function.func, "upper");
    assert!(node.else_.is_some());
}

/// ```sql
/// with "ancestors"("name") as (select "name" from "mentor" union all select "name" from "founder")
/// insert into "alumnus" ("name") select "name" from "ancestors"
/// ```
fn insert_from_a_recursive_cte() -> RootNode {
    let select = |from: &str| SelectQueryNode {
        with: None,
        distinct_on: vec![],
        from: Some(FromNode {
            froms: vec![ExpressionNode::Table(table(from))],
        }),
        front_modifiers: vec![],
        selections: vec![SelectionNode {
            selection: SelectionNodeChild::Column(ColumnNode { column: ident("name") }),
        }],
        joins: vec![],
        group_by: None,
        set_operations: vec![],
        order_by: None,
        where_: None,
        limit: None,
        offset: None,
        having: None,
        end_modifiers: vec![],
        raw_end_modifiers: vec![],
        explain: None,
    };
    let body = SelectQueryNode {
        set_operations: vec![SetOperationNode {
            operator: SetOperator::Union,
            expression: ExpressionNode::SelectQuery(Box::new(select("founder"))),
            all: true,
        }],
        ..select("mentor")
    };
    RootNode::Insert(Box::new(InsertQueryNode {
        with: Some(WithNode {
            expressions: vec![CommonTableExpressionNode {
                name: CommonTableExpressionNameNode {
                    table: table("ancestors"),
                    columns: vec![ColumnNode { column: ident("name") }],
                },
                materialized: Some(true),
                expression: ExpressionNode::SelectQuery(Box::new(body)),
            }],
            recursive: true,
        }),
        into: Some(table("alumnus")),
        columns: vec![ColumnNode { column: ident("name") }],
        values: None,
        expression: Some(ExpressionNode::SelectQuery(Box::new(select("ancestors")))),
        on_conflict: None,
        on_duplicate_key: None,
        or_action: None,
        ignore: false,
        replace: false,
        returning: None,
        default_values: false,
        end_modifiers: vec![],
        explain: None,
    }))
}

#[test]
fn visitor_and_transformer_reach_the_with_clause_the_set_operations_and_the_insert_query() {
    let mut counter = Counter::default();
    counter.visit_root(&insert_from_a_recursive_cte());
    assert_eq!(
        counter.identifiers,
        // The with clause (name, columns, query, set operation), then the insert's own parts.
        [
            "ancestors",
            "name",
            "mentor",
            "name",
            "founder",
            "name",
            "alumnus",
            "name",
            "ancestors",
            "name"
        ]
    );

    let RootNode::Insert(insert) = Shout.transform_root(insert_from_a_recursive_cte()) else {
        panic!("an insert stays one");
    };
    let with = insert.with.expect("the with clause is kept");
    assert!(with.recursive);
    let cte = &with.expressions[0];
    assert_eq!(cte.name.table.table.identifier.name, "ANCESTORS");
    assert_eq!(cte.name.columns[0].column.name, "NAME");
    assert_eq!(cte.materialized, Some(true));
    let ExpressionNode::SelectQuery(body) = &cte.expression else {
        panic!("the body stays a select");
    };
    let ExpressionNode::SelectQuery(operand) = &body.set_operations[0].expression else {
        panic!("the operand stays a select");
    };
    assert!(body.set_operations[0].all);
    let Some(from) = &operand.from else {
        panic!("the operand keeps its from");
    };
    assert_eq!(from.froms[0], ExpressionNode::Table(table("FOUNDER")));
    assert!(matches!(insert.expression, Some(ExpressionNode::SelectQuery(_))));
}

/// ```sql
/// insert or ignore into "house" ("name") values (?)
///   on conflict ("name") where "name" = ? do update set "founder" = ? where "founder" is null
/// ```
fn upsert() -> RootNode {
    let on_conflict = OnConflictNode {
        columns: vec![ColumnNode { column: ident("name") }],
        constraint: Some(ident("house_name_key")),
        index_expression: Some(ExpressionNode::Reference(column_of("h", "lower_name"))),
        index_where: Some(WhereNode {
            where_: compare(column_of("h", "name"), Op::Eq, value("Gryffindor")),
        }),
        updates: Some(vec![ColumnUpdateNode {
            column: ExpressionNode::Column(ColumnNode {
                column: ident("founder"),
            }),
            value: value("Godric"),
        }]),
        update_where: Some(WhereNode {
            where_: compare(column_of("excluded", "founder"), Op::NotEq, value("Salazar")),
        }),
        do_nothing: false,
    };
    RootNode::Insert(Box::new(InsertQueryNode {
        with: None,
        into: Some(table("house")),
        columns: vec![ColumnNode { column: ident("name") }],
        values: None,
        expression: None,
        on_conflict: Some(on_conflict),
        on_duplicate_key: None,
        or_action: Some(OrActionNode {
            action: OrAction::Ignore,
        }),
        ignore: false,
        replace: false,
        returning: None,
        default_values: false,
        end_modifiers: vec![],
        explain: None,
    }))
}

#[test]
fn visitor_and_transformer_reach_every_part_of_an_on_conflict() {
    let mut counter = Counter::default();
    counter.visit_root(&upsert());
    assert_eq!(
        counter.identifiers,
        [
            "house",
            "name", // the insert
            "name",
            "house_name_key",
            "lower_name",
            "h", // target
            "name",
            "h",       // index where
            "founder", // update
            "founder",
            "excluded", // update where
        ]
    );
    assert_eq!(
        counter.values,
        [
            Value::Text("Gryffindor".into()),
            Value::Text("Godric".into()),
            Value::Text("Salazar".into())
        ]
    );

    let RootNode::Insert(insert) = Shout.transform_root(upsert()) else {
        panic!("an insert stays one");
    };
    let on_conflict = insert.on_conflict.expect("the clause is kept");
    assert_eq!(on_conflict.columns[0].column.name, "NAME");
    assert_eq!(on_conflict.constraint.unwrap().name, "HOUSE_NAME_KEY");
    assert_eq!(on_conflict.updates.unwrap().len(), 1);
    assert!(on_conflict.update_where.is_some() && on_conflict.index_where.is_some());
    assert_eq!(
        insert.or_action,
        Some(OrActionNode {
            action: OrAction::Ignore
        })
    );
}

#[test]
fn visitor_and_transformer_reach_distinct_on_and_end_modifiers() {
    let RootNode::Select(mut select) = wizard_and_house() else {
        panic!("a select");
    };
    select.distinct_on = vec![ExpressionNode::Reference(column_of("w", "house_id"))];
    select.end_modifiers = vec![SelectModifierNode {
        modifier: SelectModifier::ForUpdate,
    }];
    let tree = RootNode::Select(select);

    let mut counter = Counter::default();
    counter.visit_root(&tree);
    assert_eq!(&counter.identifiers[..4], ["wizard", "w", "house_id", "w"]);

    let RootNode::Select(select) = Shout.transform_root(tree) else {
        panic!("a select stays one");
    };
    let ExpressionNode::Reference(reference) = &select.distinct_on[0] else {
        panic!("the distinct on stays a reference");
    };
    assert_eq!(reference.table.as_ref().unwrap().table.identifier.name, "W");
    assert_eq!(select.end_modifiers[0].modifier, SelectModifier::ForUpdate);
}

fn json_reference(traversal: JsonTraversal) -> ExpressionNode {
    ExpressionNode::JsonReference(Box::new(JsonReferenceNode {
        reference: column_of("w", "profile"),
        traversal,
    }))
}

fn leg_value(text: &str) -> ValueNode {
    ValueNode {
        value: Value::Text(text.into()),
        immediate: true,
    }
}

#[test]
fn visitor_and_transformer_reach_a_json_reference() {
    let chain = json_reference(JsonTraversal::OperatorChain(JsonOperatorChainNode {
        operator: OperatorNode {
            operator: Op::ArrowText,
        },
        values: vec![leg_value("auth"), leg_value("roles")],
    }));
    let path = json_reference(JsonTraversal::Path(JsonPathNode {
        in_operator: Some(OperatorNode { operator: Op::Arrow }),
        path_legs: vec![JsonPathLegNode {
            kind: JsonPathLegKind::Member,
            value: "auth".into(),
        }],
    }));

    let mut counter = Counter::default();
    counter.visit_expression(&chain);
    counter.visit_expression(&path);
    assert_eq!(counter.identifiers, ["profile", "w", "profile", "w"]);
    assert_eq!(counter.values, [Value::Text("auth".into()), Value::Text("roles".into())]);
    assert_eq!(counter.operators, [Op::ArrowText, Op::Arrow]);

    let ExpressionNode::JsonReference(shouted) = Shout.transform_expression(chain) else {
        panic!("a json reference stays one");
    };
    let ReferenceColumn::Column(column) = &shouted.reference.column else {
        panic!("a column");
    };
    assert_eq!(column.column.name, "PROFILE");
    assert!(matches!(&shouted.traversal, JsonTraversal::OperatorChain(c) if c.values.len() == 2));
}
