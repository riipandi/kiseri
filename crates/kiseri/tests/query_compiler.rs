//! Node-level compile tests, per dialect: the SQL text and parameters each compiler writes.

use kiseri::dialect::DialectAdapter;
use kiseri::operation_node::*;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Clause, CompiledQuery, DefaultQueryCompiler, Error, QueryCompiler, QueryId, Value};
use kiseri_postgres::{PostgresAdapter, PostgresQueryCompiler};
use kiseri_sqlite::{SqliteAdapter, SqliteQueryCompiler};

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

fn table_expr(name: &str) -> ExpressionNode {
    ExpressionNode::Table(table(name))
}

fn aliased(table_name: &str, alias: &str) -> ExpressionNode {
    ExpressionNode::Alias(AliasNode {
        node: Box::new(table_expr(table_name)),
        alias: ident(alias),
    })
}

fn column(name: &str) -> ColumnNode {
    ColumnNode { column: ident(name) }
}

fn reference(table_name: &str, name: &str) -> ReferenceNode {
    ReferenceNode {
        column: ReferenceColumn::Column(column(name)),
        table: Some(table(table_name)),
    }
}

fn select_ref(table_name: &str, name: &str) -> SelectionNode {
    SelectionNode {
        selection: SelectionNodeChild::Reference(reference(table_name, name)),
    }
}

fn select_column(name: &str) -> SelectionNode {
    SelectionNode {
        selection: SelectionNodeChild::Column(column(name)),
    }
}

fn col(name: &str) -> ExpressionNode {
    ExpressionNode::Column(column(name))
}

fn ref_expr(table_name: &str, name: &str) -> ExpressionNode {
    ExpressionNode::Reference(reference(table_name, name))
}

fn val(value: impl Into<Value>) -> ExpressionNode {
    ExpressionNode::Value(ValueNode {
        value: value.into(),
        immediate: false,
    })
}

fn lit(value: impl Into<Value>) -> ExpressionNode {
    ExpressionNode::Value(ValueNode {
        value: value.into(),
        immediate: true,
    })
}

fn op(left: ExpressionNode, operator: Op, right: ExpressionNode) -> ExpressionNode {
    ExpressionNode::BinaryOperation(BinaryOperationNode {
        left_operand: Box::new(left),
        operator: OperatorNode { operator },
        right_operand: Box::new(right),
    })
}

fn and(left: ExpressionNode, right: ExpressionNode) -> ExpressionNode {
    ExpressionNode::And(AndNode {
        left: Box::new(left),
        right: Box::new(right),
    })
}

/// A raw node with text between its parameters. `RawNode::new` takes one fragment, so each later
/// fragment becomes a raw parameter of its own: the compiled text is the same.
fn raw(fragments: &[&str], parameters: Vec<ExpressionNode>) -> RawNode {
    let mut nodes = Vec::new();
    for (index, parameter) in parameters.into_iter().enumerate() {
        nodes.push(parameter);
        if let Some(text) = fragments.get(index + 1).filter(|text| !text.is_empty()) {
            nodes.push(ExpressionNode::Raw(RawNode::new(AssertSqlSafe((*text).to_owned()), vec![])));
        }
    }
    RawNode::new(AssertSqlSafe(fragments[0].to_owned()), nodes)
}

fn select(table_name: &str, selections: Vec<SelectionNode>) -> SelectQueryNode {
    SelectQueryNode {
        with: None,
        distinct_on: vec![],
        from: Some(FromNode {
            froms: vec![table_expr(table_name)],
        }),
        front_modifiers: vec![],
        selections,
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
    }
}

fn where_(condition: ExpressionNode) -> Option<WhereNode> {
    Some(WhereNode { where_: condition })
}

fn select_where(condition: ExpressionNode) -> RootNode {
    let mut node = select("wizard", vec![select_column("id")]);
    node.where_ = where_(condition);
    RootNode::Select(Box::new(node))
}

fn insert(into: &str, columns: &[&str], values: Option<ValuesNode>, default_values: bool) -> InsertQueryNode {
    InsertQueryNode {
        with: None,
        into: Some(table(into)),
        columns: columns.iter().map(|c| column(c)).collect(),
        values,
        expression: None,
        on_conflict: None,
        on_duplicate_key: None,
        or_action: None,
        ignore: false,
        replace: false,
        returning: None,
        default_values,
        end_modifiers: vec![],
        explain: None,
    }
}

fn returning(name: &str) -> Option<ReturningNode> {
    Some(ReturningNode {
        selections: vec![select_column(name)],
    })
}

fn compile_with(compiler: &dyn QueryCompiler, root: &RootNode) -> Result<CompiledQuery, Error> {
    compiler.compile_query(root, QueryId::new())
}

fn compile_both(root: &RootNode) -> (CompiledQuery, CompiledQuery) {
    (
        compile_with(&PostgresQueryCompiler, root).expect("postgres compiles"),
        compile_with(&SqliteQueryCompiler, root).expect("sqlite compiles"),
    )
}

/// Asserts the SQL of both dialects and the one parameter list they share.
fn check(root: &RootNode, postgres: &str, sqlite: &str, parameters: Vec<Value>) {
    let (pg, lite) = compile_both(root);
    assert_eq!(pg.sql, postgres);
    assert_eq!(lite.sql, sqlite);
    assert_eq!(pg.parameters, parameters);
    assert_eq!(lite.parameters, parameters);
}

/// Asserts a query with no placeholders: both dialects write the same SQL.
fn check_same(root: &RootNode, sql: &str) {
    check(root, sql, sql, vec![]);
}

fn text(value: &str) -> Value {
    Value::Text(value.into())
}

#[test]
fn select_all_from_one_table() {
    let mut node = select("wizard", vec![]);
    node.selections = vec![SelectionNode {
        selection: SelectionNodeChild::SelectAll(SelectAllNode),
    }];
    check_same(&RootNode::Select(Box::new(node)), r#"select * from "wizard""#);
}

#[test]
fn select_with_schema_and_qualified_star() {
    let mut node = select("wizard", vec![]);
    node.from = Some(FromNode {
        froms: vec![ExpressionNode::Table(TableNode {
            table: SchemableIdentifierNode {
                schema: Some(ident("hogwarts")),
                identifier: ident("wizard"),
            },
        })],
    });
    node.selections = vec![SelectionNode {
        selection: SelectionNodeChild::Reference(ReferenceNode {
            column: ReferenceColumn::SelectAll(SelectAllNode),
            table: Some(table("wizard")),
        }),
    }];
    check_same(
        &RootNode::Select(Box::new(node)),
        r#"select "wizard".* from "hogwarts"."wizard""#,
    );
}

#[test]
fn parameters_are_numbered_across_join_where_limit_and_offset() {
    let mut node = select(
        "wizard",
        vec![
            select_ref("w", "first_name"),
            SelectionNode {
                selection: SelectionNodeChild::Alias(AliasNode {
                    node: Box::new(ref_expr("h", "name")),
                    alias: ident("house"),
                }),
            },
        ],
    );
    node.from = Some(FromNode {
        froms: vec![aliased("wizard", "w")],
    });
    node.joins = vec![
        JoinNode {
            join_type: JoinType::InnerJoin,
            table: aliased("house", "h"),
            on: Some(OnNode {
                on: and(
                    op(ref_expr("w", "house_id"), Op::Eq, ref_expr("h", "id")),
                    op(ref_expr("h", "name"), Op::Eq, val("Gryffindor")),
                ),
            }),
        },
        JoinNode {
            join_type: JoinType::CrossJoin,
            table: table_expr("spell"),
            on: None,
        },
    ];
    node.where_ = where_(and(
        op(ref_expr("w", "first_name"), Op::Eq, val("Hermione")),
        op(ref_expr("w", "id"), Op::Gt, val(7)),
    ));
    node.group_by = Some(GroupByNode {
        items: vec![GroupByItemNode {
            group_by: ref_expr("w", "last_name"),
        }],
    });
    node.having = Some(HavingNode {
        having: op(ref_expr("w", "id"), Op::Lt, val(100)),
    });
    node.order_by = Some(OrderByNode {
        items: vec![
            OrderByItemNode {
                order_by: ref_expr("w", "last_name"),
                direction: Some(raw(&["asc"], vec![])),
            },
            OrderByItemNode {
                order_by: ref_expr("w", "id"),
                direction: None,
            },
        ],
    });
    node.limit = Some(LimitNode { limit: val(10) });
    node.offset = Some(OffsetNode { offset: val(20) });

    check(
        &RootNode::Select(Box::new(node)),
        concat!(
            r#"select "w"."first_name", "h"."name" as "house" from "wizard" as "w" "#,
            r#"inner join "house" as "h" on "w"."house_id" = "h"."id" and "h"."name" = $1 "#,
            r#"cross join "spell" "#,
            r#"where "w"."first_name" = $2 and "w"."id" > $3 "#,
            r#"group by "w"."last_name" having "w"."id" < $4 "#,
            r#"order by "w"."last_name" asc, "w"."id" limit $5 offset $6"#,
        ),
        concat!(
            r#"select "w"."first_name", "h"."name" as "house" from "wizard" as "w" "#,
            r#"inner join "house" as "h" on "w"."house_id" = "h"."id" and "h"."name" = ? "#,
            r#"cross join "spell" "#,
            r#"where "w"."first_name" = ? and "w"."id" > ? "#,
            r#"group by "w"."last_name" having "w"."id" < ? "#,
            r#"order by "w"."last_name" asc, "w"."id" limit ? offset ?"#,
        ),
        vec![
            text("Gryffindor"),
            text("Hermione"),
            Value::I64(7),
            Value::I64(100),
            Value::I64(10),
            Value::I64(20),
        ],
    );
}

#[test]
fn left_right_and_full_joins() {
    let mut node = select("wizard", vec![select_column("id")]);
    node.joins = [JoinType::LeftJoin, JoinType::RightJoin, JoinType::FullJoin]
        .into_iter()
        .map(|join_type| JoinNode {
            join_type,
            table: table_expr("house"),
            on: None,
        })
        .collect();
    check_same(
        &RootNode::Select(Box::new(node)),
        r#"select "id" from "wizard" left join "house" right join "house" full join "house""#,
    );
}

#[test]
fn hostile_identifier_stays_one_quoted_identifier() {
    let hostile = r#"wizard"; drop table house; --"#;
    let mut node = select(hostile, vec![select_ref(hostile, hostile)]);
    node.where_ = where_(op(ref_expr(hostile, hostile), Op::Eq, val(1)));
    let quoted = r#""wizard""; drop table house; --""#;
    check(
        &RootNode::Select(Box::new(node)),
        &format!("select {quoted}.{quoted} from {quoted} where {quoted}.{quoted} = $1"),
        &format!("select {quoted}.{quoted} from {quoted} where {quoted}.{quoted} = ?"),
        vec![Value::I64(1)],
    );
}

#[test]
fn hostile_alias_and_column_update_names_are_escaped() {
    let hostile = r#"a" or "1"="1"#;
    let node = UpdateQueryNode {
        with: None,
        tables: vec![aliased("wizard", hostile)],
        from: None,
        joins: vec![],
        where_: None,
        updates: vec![ColumnUpdateNode {
            column: col(hostile),
            value: val("Harry"),
        }],
        returning: None,
        order_by: None,
        limit: None,
        end_modifiers: vec![],
        explain: None,
    };
    let quoted = r#""a"" or ""1""=""1""#;
    check(
        &RootNode::Update(Box::new(node)),
        &format!(r#"update "wizard" as {quoted} set {quoted} = $1"#),
        &format!(r#"update "wizard" as {quoted} set {quoted} = ?"#),
        vec![text("Harry")],
    );
}

#[test]
fn values_are_bound_never_inlined() {
    let hostile = "Harry'; drop table wizard; --";
    let root = select_where(op(col("first_name"), Op::Eq, val(hostile)));
    check(
        &root,
        r#"select "id" from "wizard" where "first_name" = $1"#,
        r#"select "id" from "wizard" where "first_name" = ?"#,
        vec![text(hostile)],
    );
}

#[test]
fn empty_in_lists_compile_to_constants() {
    let empty = ExpressionNode::ValueList(ValueListNode { values: vec![] });
    let empty_primitive = ExpressionNode::PrimitiveValueList(PrimitiveValueListNode { values: vec![] });
    for list in [empty, empty_primitive] {
        check_same(
            &select_where(op(col("id"), Op::In, list.clone())),
            r#"select "id" from "wizard" where 1 = 0"#,
        );
        check_same(
            &select_where(op(col("id"), Op::NotIn, list)),
            r#"select "id" from "wizard" where 1 = 1"#,
        );
    }
}

#[test]
fn empty_in_keeps_the_rest_of_the_condition() {
    let root = select_where(and(
        op(col("first_name"), Op::Eq, val("Ron")),
        op(
            col("id"),
            Op::In,
            ExpressionNode::PrimitiveValueList(PrimitiveValueListNode { values: vec![] }),
        ),
    ));
    check(
        &root,
        r#"select "id" from "wizard" where "first_name" = $1 and 1 = 0"#,
        r#"select "id" from "wizard" where "first_name" = ? and 1 = 0"#,
        vec![text("Ron")],
    );
}

#[test]
fn rewriting_leaves_the_tree_as_written() {
    let root = select_where(op(
        col("id"),
        Op::In,
        ExpressionNode::PrimitiveValueList(PrimitiveValueListNode { values: vec![] }),
    ));
    let (pg, _) = compile_both(&root);
    assert_eq!(pg.query, root);
}

#[test]
fn non_empty_in_list_binds_each_value() {
    let list = ExpressionNode::PrimitiveValueList(PrimitiveValueListNode {
        values: vec![Value::I64(1), Value::I64(2)],
    });
    check(
        &select_where(op(col("id"), Op::In, list)),
        r#"select "id" from "wizard" where "id" in ($1, $2)"#,
        r#"select "id" from "wizard" where "id" in (?, ?)"#,
        vec![Value::I64(1), Value::I64(2)],
    );
}

#[test]
fn equality_against_null_compiles_to_is_null() {
    for (operator, sql) in [
        (Op::Eq, r#"select "id" from "wizard" where "house_id" is null"#),
        (Op::DoubleEq, r#"select "id" from "wizard" where "house_id" is null"#),
        (Op::NotEq, r#"select "id" from "wizard" where "house_id" is not null"#),
        (Op::LtGt, r#"select "id" from "wizard" where "house_id" is not null"#),
    ] {
        check_same(&select_where(op(col("house_id"), operator, val(Value::Null))), sql);
    }
}

#[test]
fn other_comparisons_against_null_still_bind() {
    check(
        &select_where(op(col("house_id"), Op::Gt, val(Value::Null))),
        r#"select "id" from "wizard" where "house_id" > $1"#,
        r#"select "id" from "wizard" where "house_id" > ?"#,
        vec![Value::Null],
    );
}

#[test]
fn is_null_with_an_immediate_value_is_written_as_is() {
    check_same(
        &select_where(op(col("house_id"), Op::Is, lit(Value::Null))),
        r#"select "id" from "wizard" where "house_id" is null"#,
    );
    check_same(
        &select_where(op(col("house_id"), Op::IsNot, lit(Value::Null))),
        r#"select "id" from "wizard" where "house_id" is not null"#,
    );
}

#[test]
fn custom_operator_with_parameters() {
    let operator = Op::Custom(raw(&["@@ plainto_tsquery(", ")"], vec![val("lumos")]));
    let root = select_where(and(
        op(col("first_name"), Op::Eq, val("Luna")),
        op(col("bio"), operator, lit(true)),
    ));
    check(
        &root,
        r#"select "id" from "wizard" where "first_name" = $1 and "bio" @@ plainto_tsquery($2) true"#,
        r#"select "id" from "wizard" where "first_name" = ? and "bio" @@ plainto_tsquery(?) true"#,
        vec![text("Luna"), text("lumos")],
    );
}

#[test]
fn subqueries_get_parentheses() {
    let sub = SelectQueryNode {
        where_: where_(op(ref_expr("spell", "name"), Op::Eq, val("Lumos"))),
        ..select("spell", vec![select_column("wizard_id")])
    };
    let in_sub = op(col("id"), Op::In, ExpressionNode::SelectQuery(Box::new(sub.clone())));
    check(
        &select_where(in_sub),
        r#"select "id" from "wizard" where "id" in (select "wizard_id" from "spell" where "spell"."name" = $1)"#,
        r#"select "id" from "wizard" where "id" in (select "wizard_id" from "spell" where "spell"."name" = ?)"#,
        vec![text("Lumos")],
    );
    let exists = ExpressionNode::UnaryOperation(UnaryOperationNode {
        operator: OperatorNode { operator: Op::Exists },
        operand: Box::new(ExpressionNode::SelectQuery(Box::new(sub.clone()))),
    });
    check(
        &select_where(exists),
        r#"select "id" from "wizard" where exists (select "wizard_id" from "spell" where "spell"."name" = $1)"#,
        r#"select "id" from "wizard" where exists (select "wizard_id" from "spell" where "spell"."name" = ?)"#,
        vec![text("Lumos")],
    );
}

#[test]
fn subquery_in_parens_is_not_wrapped_twice() {
    let sub = select("spell", vec![select_column("wizard_id")]);
    let parens = ExpressionNode::Parens(ParensNode {
        node: Box::new(ExpressionNode::SelectQuery(Box::new(sub))),
    });
    check_same(
        &select_where(op(col("id"), Op::In, parens)),
        r#"select "id" from "wizard" where "id" in (select "wizard_id" from "spell")"#,
    );
}

#[test]
fn aliased_subquery_and_parenthesized_condition() {
    let sub = select("spell", vec![select_column("id")]);
    let mut node = select("wizard", vec![select_column("id")]);
    node.from = Some(FromNode {
        froms: vec![ExpressionNode::Alias(AliasNode {
            node: Box::new(ExpressionNode::SelectQuery(Box::new(sub))),
            alias: ident("s"),
        })],
    });
    node.where_ = where_(ExpressionNode::Parens(ParensNode {
        node: Box::new(ExpressionNode::Or(OrNode {
            left: Box::new(op(col("id"), Op::Eq, val(1))),
            right: Box::new(op(col("id"), Op::Eq, val(2))),
        })),
    }));
    check(
        &RootNode::Select(Box::new(node)),
        r#"select "id" from (select "id" from "spell") as "s" where ("id" = $1 or "id" = $2)"#,
        r#"select "id" from (select "id" from "spell") as "s" where ("id" = ? or "id" = ?)"#,
        vec![Value::I64(1), Value::I64(2)],
    );
}

#[test]
fn unary_operators() {
    let not = ExpressionNode::UnaryOperation(UnaryOperationNode {
        operator: OperatorNode { operator: Op::Not },
        operand: Box::new(op(col("id"), Op::Eq, val(1))),
    });
    check(
        &select_where(not),
        r#"select "id" from "wizard" where not "id" = $1"#,
        r#"select "id" from "wizard" where not "id" = ?"#,
        vec![Value::I64(1)],
    );
    let minus = ExpressionNode::UnaryOperation(UnaryOperationNode {
        operator: OperatorNode { operator: Op::Minus },
        operand: Box::new(col("id")),
    });
    check_same(
        &select_where(op(minus, Op::Lt, lit(0))),
        r#"select "id" from "wizard" where -"id" < 0"#,
    );
}

#[test]
fn unary_minus_over_a_negative_immediate_is_spaced() {
    let minus = |operand| {
        ExpressionNode::UnaryOperation(UnaryOperationNode {
            operator: OperatorNode { operator: Op::Minus },
            operand: Box::new(operand),
        })
    };
    // `--1` would be a line comment on both dialects.
    check_same(
        &select_where(op(col("id"), Op::Eq, minus(lit(-1)))),
        r#"select "id" from "wizard" where "id" = - -1"#,
    );
    check(
        &select_where(op(col("id"), Op::Eq, minus(val(-1)))),
        r#"select "id" from "wizard" where "id" = -$1"#,
        r#"select "id" from "wizard" where "id" = -?"#,
        vec![Value::I64(-1)],
    );
    check_same(
        &select_where(op(minus(minus(col("id"))), Op::Lt, lit(0))),
        r#"select "id" from "wizard" where - -"id" < 0"#,
    );
}

#[test]
fn insert_with_columns_and_primitive_rows() {
    let values = ValuesNode {
        values: vec![
            ValuesItemNode::PrimitiveValueList(PrimitiveValueListNode {
                values: vec![text("Harry"), text("Potter")],
            }),
            ValuesItemNode::PrimitiveValueList(PrimitiveValueListNode {
                values: vec![text("Hermione"), text("Granger")],
            }),
        ],
    };
    let mut node = insert("wizard", &["first_name", "last_name"], Some(values), false);
    node.returning = returning("id");
    check(
        &RootNode::Insert(Box::new(node)),
        r#"insert into "wizard" ("first_name", "last_name") values ($1, $2), ($3, $4) returning "id""#,
        r#"insert into "wizard" ("first_name", "last_name") values (?, ?), (?, ?) returning "id""#,
        vec![text("Harry"), text("Potter"), text("Hermione"), text("Granger")],
    );
}

#[test]
fn insert_row_with_the_default_keyword() {
    let values = ValuesNode {
        values: vec![ValuesItemNode::ValueList(ValueListNode {
            values: vec![
                ExpressionNode::DefaultInsertValue(DefaultInsertValueNode),
                val("Hogwarts"),
            ],
        })],
    };
    check(
        &RootNode::Insert(Box::new(insert("house", &["id", "name"], Some(values), false))),
        r#"insert into "house" ("id", "name") values (default, $1)"#,
        r#"insert into "house" ("id", "name") values (null, ?)"#,
        vec![text("Hogwarts")],
    );
}

#[test]
fn insert_default_values() {
    check_same(
        &RootNode::Insert(Box::new(insert("wizard", &[], None, true))),
        r#"insert into "wizard" default values"#,
    );
}

#[test]
fn update_with_where_and_returning() {
    let node = UpdateQueryNode {
        with: None,
        tables: vec![table_expr("wizard")],
        from: None,
        joins: vec![],
        where_: where_(op(col("id"), Op::Eq, val(7))),
        updates: vec![
            ColumnUpdateNode {
                column: col("first_name"),
                value: val("Neville"),
            },
            ColumnUpdateNode {
                column: col("house_id"),
                value: val(Value::Null),
            },
        ],
        returning: returning("id"),
        order_by: None,
        limit: None,
        end_modifiers: vec![],
        explain: None,
    };
    check(
        &RootNode::Update(Box::new(node)),
        r#"update "wizard" set "first_name" = $1, "house_id" = $2 where "id" = $3 returning "id""#,
        r#"update "wizard" set "first_name" = ?, "house_id" = ? where "id" = ? returning "id""#,
        vec![text("Neville"), Value::Null, Value::I64(7)],
    );
}

#[test]
fn delete_with_where_and_returning() {
    let node = DeleteQueryNode {
        with: None,
        from: FromNode {
            froms: vec![table_expr("spell")],
        },
        using: None,
        joins: vec![],
        where_: where_(op(col("wizard_id"), Op::Eq, val(3))),
        returning: Some(ReturningNode {
            selections: vec![SelectionNode {
                selection: SelectionNodeChild::SelectAll(SelectAllNode),
            }],
        }),
        order_by: None,
        limit: None,
        end_modifiers: vec![],
        explain: None,
    };
    check(
        &RootNode::Delete(Box::new(node)),
        r#"delete from "spell" where "wizard_id" = $1 returning *"#,
        r#"delete from "spell" where "wizard_id" = ? returning *"#,
        vec![Value::I64(3)],
    );
}

#[test]
fn raw_root_with_nested_nodes() {
    let node = raw(
        &["select ", " from ", " where ", " > ", ""],
        vec![
            ExpressionNode::Reference(reference("wizard", "id")),
            table_expr("wizard"),
            col("id"),
            val(4),
        ],
    );
    check(
        &RootNode::Raw(node),
        r#"select "wizard"."id" from "wizard" where "id" > $1"#,
        r#"select "wizard"."id" from "wizard" where "id" > ?"#,
        vec![Value::I64(4)],
    );
}

#[test]
fn immediate_values_are_written_into_the_sql() {
    let root = select_where(and(
        and(op(col("a"), Op::Eq, lit(Value::Null)), op(col("b"), Op::Eq, lit(false))),
        and(
            and(op(col("c"), Op::Eq, lit(-12)), op(col("d"), Op::Eq, lit(1.5))),
            op(col("e"), Op::Eq, lit("Hermione's wand")),
        ),
    ));
    // `= null` is the one comparison the compiler rewrites even when the null is immediate.
    // Postgres writes text as an `E'...'` string.
    check(
        &root,
        r#"select "id" from "wizard" where "a" is null and "b" = false and "c" = -12 and "d" = 1.5 and "e" = E'Hermione''s wand'"#,
        r#"select "id" from "wizard" where "a" is null and "b" = false and "c" = -12 and "d" = 1.5 and "e" = 'Hermione''s wand'"#,
        vec![],
    );
}

#[test]
fn immediate_values_without_a_literal_form_are_errors() {
    for value in [
        Value::Bytes(vec![1, 2]),
        Value::F64(f64::NAN),
        Value::F64(f64::INFINITY),
    ] {
        let root = select_where(op(col("id"), Op::Eq, lit(value)));
        assert!(matches!(
            compile_with(&PostgresQueryCompiler, &root),
            Err(Error::InvalidImmediateValue { .. })
        ));
        assert!(matches!(
            compile_with(&SqliteQueryCompiler, &root),
            Err(Error::InvalidImmediateValue { .. })
        ));
    }
}

#[test]
fn select_without_selections_is_an_error() {
    let mut node = select("wizard", vec![]);
    node.selections.clear();
    let root = RootNode::Select(Box::new(node));
    assert!(matches!(
        compile_with(&PostgresQueryCompiler, &root),
        Err(Error::EmptySelection { table }) if table == "wizard"
    ));
    assert!(matches!(
        compile_with(&SqliteQueryCompiler, &root),
        Err(Error::EmptySelection { table }) if table == "wizard"
    ));
}

#[test]
fn select_without_selections_names_an_aliased_table_and_no_table() {
    let mut node = select("wizard", vec![]);
    node.from = Some(FromNode {
        froms: vec![aliased("wizard", "w")],
    });
    assert!(matches!(
        compile_with(&SqliteQueryCompiler, &RootNode::Select(Box::new(node.clone()))),
        Err(Error::EmptySelection { table }) if table == "wizard"
    ));
    node.from = None;
    assert!(matches!(
        compile_with(&SqliteQueryCompiler, &RootNode::Select(Box::new(node))),
        Err(Error::EmptySelection { table }) if table.is_empty()
    ));
}

#[test]
fn empty_subquery_selection_is_an_error() {
    let sub = select("spell", vec![]);
    let root = select_where(op(col("id"), Op::In, ExpressionNode::SelectQuery(Box::new(sub))));
    assert!(matches!(
        compile_with(&PostgresQueryCompiler, &root),
        Err(Error::EmptySelection { table }) if table == "spell"
    ));
}

#[test]
fn insert_without_values_or_default_values_is_an_error() {
    let no_values = RootNode::Insert(Box::new(insert("wizard", &["first_name"], None, false)));
    let no_rows = RootNode::Insert(Box::new(insert("wizard", &[], Some(ValuesNode { values: vec![] }), false)));
    for root in [no_values, no_rows] {
        for compiler in [&PostgresQueryCompiler as &dyn QueryCompiler, &SqliteQueryCompiler] {
            assert!(matches!(
                compile_with(compiler, &root),
                Err(Error::EmptyInsert { table }) if table == "wizard"
            ));
        }
    }
}

#[test]
fn update_without_column_updates_is_an_error() {
    let node = UpdateQueryNode {
        with: None,
        tables: vec![table_expr("wizard")],
        from: None,
        joins: vec![],
        where_: None,
        updates: vec![],
        returning: None,
        order_by: None,
        limit: None,
        end_modifiers: vec![],
        explain: None,
    };
    let root = RootNode::Update(Box::new(node));
    for compiler in [&PostgresQueryCompiler as &dyn QueryCompiler, &SqliteQueryCompiler] {
        assert!(matches!(
            compile_with(compiler, &root),
            Err(Error::EmptyUpdate { table }) if table == "wizard"
        ));
    }
}

#[test]
fn every_compile_starts_from_fresh_state() {
    let root = select_where(op(col("id"), Op::Eq, val(1)));
    let first = compile_with(&PostgresQueryCompiler, &root).expect("compiles");
    let second = compile_with(&PostgresQueryCompiler, &root).expect("compiles");
    assert_eq!(first.sql, r#"select "id" from "wizard" where "id" = $1"#);
    assert_eq!(first.sql, second.sql);
    assert_eq!(first.parameters, second.parameters);
    assert_ne!(first.query_id, QueryId::new());
}

#[test]
fn compiled_query_carries_the_tree_and_the_id() {
    let root = select_where(op(col("id"), Op::Eq, val(1)));
    let id = QueryId::new();
    let compiled = SqliteQueryCompiler.compile_query(&root, id).expect("compiles");
    assert_eq!(compiled.query, root);
    assert_eq!(compiled.query_id, id);
}

#[test]
fn hooks_are_overridable() {
    struct Backticks;
    impl DefaultQueryCompiler for Backticks {
        fn get_left_identifier_wrapper(&self) -> &'static str {
            "`"
        }
        fn get_right_identifier_wrapper(&self) -> &'static str {
            "`"
        }
    }
    let root = select_where(op(col("a`b"), Op::Eq, val(1)));
    let compiled = compile_with(&Backticks, &root).expect("compiles");
    assert_eq!(compiled.sql, "select `id` from `wizard` where `a``b` = $1");
}

#[test]
fn a_json_path_member_cannot_end_the_string_or_the_literal() {
    struct Plain;
    impl DefaultQueryCompiler for Plain {}
    let path = |member: &str| {
        let mut node = select("wizard", vec![select_column("id")]);
        node.selections = vec![SelectionNode {
            selection: SelectionNodeChild::Alias(AliasNode {
                node: Box::new(ExpressionNode::JsonReference(Box::new(JsonReferenceNode {
                    reference: reference("wizard", "profile"),
                    traversal: JsonTraversal::Path(JsonPathNode {
                        in_operator: Some(OperatorNode {
                            operator: Op::ArrowText,
                        }),
                        path_legs: vec![JsonPathLegNode {
                            kind: JsonPathLegKind::Member,
                            value: member.into(),
                        }],
                    }),
                }))),
                alias: ident("x"),
            }),
        }];
        compile_with(&Plain, &RootNode::Select(Box::new(node)))
            .expect("compiles")
            .sql
    };
    assert_eq!(
        path(r#"a"b'c\d"#),
        r#"select "wizard"."profile"->>'$."a\"b''c\\d"' as "x" from "wizard""#
    );
    // A trailing `\` would otherwise turn the quote after it into an escaped one.
    assert_eq!(
        path(r"\' or 1 = 1 --"),
        r#"select "wizard"."profile"->>'$."\\'' or 1 = 1 --"' as "x" from "wizard""#
    );
}

#[test]
fn a_dialect_refuses_a_clause_through_the_check_hook() {
    struct NoDeleteUsing;
    impl DefaultQueryCompiler for NoDeleteUsing {
        fn check_clause(&self, clause: Clause) -> kiseri::Result<()> {
            match clause {
                Clause::DeleteUsing => Err(clause.unsupported_by("Owl DB")),
                _ => Ok(()),
            }
        }
    }
    let delete = |using: Option<UsingNode>| {
        RootNode::Delete(Box::new(DeleteQueryNode {
            with: None,
            from: FromNode {
                froms: vec![table_expr("wizard")],
            },
            using,
            joins: vec![],
            where_: None,
            returning: None,
            order_by: None,
            limit: None,
            end_modifiers: vec![],
            explain: None,
        }))
    };
    let using = || {
        Some(UsingNode {
            tables: vec![table_expr("house")],
        })
    };
    let compiled = compile_with(&PostgresQueryCompiler, &delete(using())).expect("the default accepts it");
    assert_eq!(compiled.sql, r#"delete from "wizard" using "house""#);
    assert!(compile_with(&NoDeleteUsing, &delete(None)).is_ok());
    let error = compile_with(&NoDeleteUsing, &delete(using())).unwrap_err();
    assert!(matches!(error, Error::UnsupportedClause { dialect: "Owl DB", .. }), "{error:?}");
    assert_eq!(error.to_string(), "Owl DB cannot run `using` in a delete");
}

#[test]
fn compilers_and_adapters_are_object_safe() {
    let compilers: Vec<Box<dyn QueryCompiler>> = vec![Box::new(PostgresQueryCompiler), Box::new(SqliteQueryCompiler)];
    assert_eq!(compilers.len(), 2);
    let adapters: Vec<Box<dyn DialectAdapter>> = vec![Box::new(PostgresAdapter), Box::new(SqliteAdapter)];
    assert!(adapters.iter().all(|a| a.supports_returning()));
    assert!(adapters[0].supports_transactional_ddl());
    assert!(adapters[1].supports_transactional_ddl());
}

#[test]
fn distinct_follows_select() {
    let mut node = select("wizard", vec![select_column("first_name")]);
    node.front_modifiers.push(SelectModifierNode {
        modifier: SelectModifier::Distinct,
    });
    let root = RootNode::Select(Box::new(node));
    check_same(&root, r#"select distinct "first_name" from "wizard""#);
}

fn selecting(expression: ExpressionNode) -> RootNode {
    let mut node = select("wizard", vec![]);
    node.selections.push(SelectionNode {
        selection: SelectionNodeChild::Alias(AliasNode {
            node: Box::new(expression),
            alias: ident("n"),
        }),
    });
    RootNode::Select(Box::new(node))
}

#[test]
fn a_function_node_with_a_name_that_could_carry_sql_does_not_compile() {
    let function = |name: &str| {
        selecting(ExpressionNode::Function(FunctionNode {
            func: name.to_owned(),
            arguments: vec![ref_expr("wizard", "first_name")],
        }))
    };
    let aggregate = |name: &str| {
        selecting(ExpressionNode::AggregateFunction(Box::new(AggregateFunctionNode {
            func: name.to_owned(),
            aggregated: vec![],
            distinct: false,
            order_by: None,
            within_group: None,
            filter: None,
            over: None,
        })))
    };
    check_same(
        &function("pg_catalog.upper"),
        r#"select pg_catalog.upper("wizard"."first_name") as "n" from "wizard""#,
    );
    for name in ["upper(1) from wizard; --", "a.b.c", "", "1x", "x y"] {
        for root in [function(name), aggregate(name)] {
            for result in [
                compile_with(&PostgresQueryCompiler, &root),
                compile_with(&SqliteQueryCompiler, &root),
            ] {
                let error = result.unwrap_err();
                assert!(
                    matches!(&error, Error::InvalidFunctionName { name: bad } if bad == name),
                    "{error:?}"
                );
            }
        }
    }
}

#[test]
fn a_case_node_needs_a_when_with_a_then() {
    let case = |when: Vec<WhenNode>| {
        selecting(ExpressionNode::Case(Box::new(CaseNode {
            value: None,
            when,
            else_: None,
            is_statement: false,
        })))
    };
    let when = |result: Option<ExpressionNode>| WhenNode {
        condition: Box::new(op(ref_expr("wizard", "year"), Op::Gt, val(5))),
        result: result.map(Box::new),
    };
    for root in [case(vec![]), case(vec![when(None)])] {
        let error = compile_with(&PostgresQueryCompiler, &root).unwrap_err();
        assert!(matches!(error, Error::InvalidCase { .. }), "{error:?}");
    }
    let compiled = compile_with(&SqliteQueryCompiler, &case(vec![when(Some(lit(1)))])).unwrap();
    assert_eq!(
        compiled.sql,
        r#"select case when "wizard"."year" > ? then 1 end as "n" from "wizard""#
    );
}

#[test]
fn sqlite_refuses_within_group_and_a_table_wildcard_argument() {
    let aggregate = |aggregated: Vec<ExpressionNode>, within_group: Option<OrderByNode>| {
        selecting(ExpressionNode::AggregateFunction(Box::new(AggregateFunctionNode {
            func: "count".to_owned(),
            aggregated,
            distinct: false,
            order_by: None,
            within_group,
            filter: None,
            over: None,
        })))
    };
    let wildcard = || {
        ExpressionNode::Reference(ReferenceNode {
            column: ReferenceColumn::SelectAll(SelectAllNode),
            table: Some(table("wizard")),
        })
    };
    let within_group = || OrderByNode {
        items: vec![OrderByItemNode {
            order_by: ref_expr("wizard", "year"),
            direction: None,
        }],
    };
    let postgres = compile_with(&PostgresQueryCompiler, &aggregate(vec![wildcard()], Some(within_group()))).unwrap();
    assert_eq!(
        postgres.sql,
        r#"select count("wizard".*) within group (order by "wizard"."year") as "n" from "wizard""#
    );
    for root in [
        aggregate(vec![wildcard()], None),
        aggregate(vec![], Some(within_group())),
    ] {
        let error = compile_with(&SqliteQueryCompiler, &root).unwrap_err();
        assert!(matches!(error, Error::UnsupportedClause { dialect: "SQLite", .. }), "{error:?}");
    }
}
