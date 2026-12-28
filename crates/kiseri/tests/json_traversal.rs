//! Kysely's `json-traversal.test.ts`, for SQLite and Postgres: `ported 16 / skipped 7 of 23`.
//!
//! Kysely's operator column picks `->` for Postgres and `->>` for SQLite (one operator per
//! dialect, `JsonOp::Arrow` and `JsonOp::ArrowText` here), and the `$` path forms run on SQLite
//! only; Postgres refuses them with `UnsupportedClause`. A text step on Postgres is an `E'..'`
//! literal, as every text the compiler writes into the SQL is.
//!
//! Skipped:
//!
//! - MySQL only: "should execute a query with column->$[last] in select clause"
//! - a standalone path (`eb.jsonPath()`, used with `json_set`): "should execute a query with
//!   json_set function"
//! - ordering by a traversal: "should execute a query with column->>$.key.key in order by clause"
//!   and its operator-chain twin; `order_by` takes no closure over the expression builder, so the
//!   own tests order by the traversal's alias
//! - they assert results and no SQL: the three "non-string properties" and "a missing optional
//!   key" cases, which the driver tests cover instead

#[macro_use]
mod common;

use common::{expected, test_sql_mysql, test_sql_postgres, test_sql_postgres_error, test_sql_sqlite, with_backticks};
use kiseri::query_builder::JsonPathBuilder;
use kiseri::{Error, JsonOp};

type Steps = fn(JsonPathBuilder) -> JsonPathBuilder;

/// A select of one traversal for Postgres (`->`) and SQLite (`->>`).
fn operator_chain(column: &'static str, alias: &'static str, steps: Steps, postgres: &str, sqlite: &str) {
    for (postgres_side, op, sql) in [(true, JsonOp::Arrow, postgres), (false, JsonOp::ArrowText, sqlite)] {
        let build = move |db: &kiseri::Kiseri| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [steps(eb.ref_json(column, op)).as_(alias)])
                .compile()
        };
        if postgres_side {
            test_sql_postgres(build, expected(sql, params![]));
        } else {
            test_sql_sqlite(build, expected(sql, params![]));
        }
    }
}

/// A select of one `->>$` path: SQLite writes it, Postgres refuses it.
fn path(column: &'static str, alias: &'static str, steps: Steps, sqlite: &str) {
    let build = move |db: &kiseri::Kiseri| {
        db.select_from("wizard_metadata")
            .select_expr(|eb| [steps(eb.ref_json(column, JsonOp::ArrowTextPath)).as_(alias)])
            .compile()
    };
    test_sql_sqlite(build, expected(sqlite, params![]));
    test_sql_postgres_error(build, |e| {
        matches!(
            e,
            Error::UnsupportedClause {
                dialect: "Postgres",
                ..
            }
        )
    });
    // MySQL's `->` takes the path and returns JSON, where SQLite's `->>` returns text.
    test_sql_mysql(
        move |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [steps(eb.ref_json(column, JsonOp::ArrowPath)).as_(alias)])
                .compile()
        },
        expected(with_backticks(sqlite).replace("->>", "->"), params![]),
    );
}

#[test]
fn a_path_key_in_the_select_list() {
    path(
        "website",
        "website_url",
        |p| p.key("url"),
        r#"select "website"->>'$."url"' as "website_url" from "wizard_metadata""#,
    );
}

#[test]
fn a_path_index_in_the_select_list() {
    path(
        "nicknames",
        "nickname",
        |p| p.at(0),
        r#"select "nicknames"->>'$[0]' as "nickname" from "wizard_metadata""#,
    );
}

#[test]
fn a_path_of_two_keys_in_the_select_list() {
    path(
        "profile",
        "roles",
        |p| p.key("auth").key("roles"),
        r#"select "profile"->>'$."auth"."roles"' as "roles" from "wizard_metadata""#,
    );
}

#[test]
fn a_path_key_then_index() {
    path(
        "profile",
        "main_tag",
        |p| p.key("tags").at(0),
        r#"select "profile"->>'$."tags"[0]' as "main_tag" from "wizard_metadata""#,
    );
}

#[test]
fn a_path_index_then_key() {
    path(
        "experience",
        "establishment",
        |p| p.at(0).key("establishment"),
        r#"select "experience"->>'$[0]."establishment"' as "establishment" from "wizard_metadata""#,
    );
}

#[test]
fn a_path_of_two_indexes() {
    path(
        "schedule",
        "january_1st_schedule",
        |p| p.at(0).at(0),
        r#"select "schedule"->>'$[0][0]' as "january_1st_schedule" from "wizard_metadata""#,
    );
}

#[test]
fn a_path_index_from_the_end() {
    path(
        "nicknames",
        "nickname",
        |p| p.at_from_end(1),
        r#"select "nicknames"->>'$[#-1]' as "nickname" from "wizard_metadata""#,
    );
}

#[test]
fn a_path_in_where() {
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard_metadata")
            .select_all()
            .and_where_expr(|eb| {
                eb.cmp(
                    eb.ref_json("profile", JsonOp::ArrowTextPath)
                        .key("auth")
                        .key("login_count"),
                    "=",
                    1,
                )
            })
            .compile()
    };
    test_sql_sqlite(
        build,
        expected(
            r#"select * from "wizard_metadata" where "profile"->>'$."auth"."login_count"' = ?"#,
            params![1],
        ),
    );
    test_sql_postgres_error(build, |e| matches!(e, Error::UnsupportedClause { .. }));
}

#[test]
fn a_chain_key_in_the_select_list() {
    operator_chain(
        "website",
        "website_url",
        |p| p.key("url"),
        r#"select "website"->E'url' as "website_url" from "wizard_metadata""#,
        r#"select "website"->>'url' as "website_url" from "wizard_metadata""#,
    );
}

#[test]
fn a_chain_index_in_the_select_list() {
    operator_chain(
        "nicknames",
        "nickname",
        |p| p.at(0),
        r#"select "nicknames"->0 as "nickname" from "wizard_metadata""#,
        r#"select "nicknames"->>0 as "nickname" from "wizard_metadata""#,
    );
}

#[test]
fn a_chain_of_two_keys() {
    operator_chain(
        "profile",
        "roles",
        |p| p.key("auth").key("roles"),
        r#"select "profile"->E'auth'->E'roles' as "roles" from "wizard_metadata""#,
        r#"select "profile"->'auth'->>'roles' as "roles" from "wizard_metadata""#,
    );
}

#[test]
fn a_chain_key_then_index() {
    operator_chain(
        "profile",
        "main_tag",
        |p| p.key("tags").at(0),
        r#"select "profile"->E'tags'->0 as "main_tag" from "wizard_metadata""#,
        r#"select "profile"->'tags'->>0 as "main_tag" from "wizard_metadata""#,
    );
}

#[test]
fn a_chain_index_then_key() {
    operator_chain(
        "experience",
        "establishment",
        |p| p.at(0).key("establishment"),
        r#"select "experience"->0->E'establishment' as "establishment" from "wizard_metadata""#,
        r#"select "experience"->0->>'establishment' as "establishment" from "wizard_metadata""#,
    );
}

#[test]
fn a_chain_of_two_indexes() {
    operator_chain(
        "schedule",
        "january_1st_schedule",
        |p| p.at(0).at(0),
        r#"select "schedule"->0->0 as "january_1st_schedule" from "wizard_metadata""#,
        r#"select "schedule"->0->>0 as "january_1st_schedule" from "wizard_metadata""#,
    );
}

#[test]
fn a_negative_chain_index_on_postgres() {
    test_sql_postgres(
        |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [eb.ref_json("nicknames", JsonOp::Arrow).at(-1).as_("nickname")])
                .compile()
        },
        expected(r#"select "nicknames"->-1 as "nickname" from "wizard_metadata""#, params![]),
    );
}

#[test]
fn a_chain_in_where() {
    for (postgres_side, op, sql) in [
        (
            true,
            JsonOp::Arrow,
            r#"select * from "wizard_metadata" where "profile"->E'auth'->E'login_count' = $1"#,
        ),
        (
            false,
            JsonOp::ArrowText,
            r#"select * from "wizard_metadata" where "profile"->'auth'->>'login_count' = ?"#,
        ),
    ] {
        let build = move |db: &kiseri::Kiseri| {
            db.select_from("wizard_metadata")
                .select_all()
                .and_where_expr(|eb| eb.cmp(eb.ref_json("profile", op).key("auth").key("login_count"), "=", 1))
                .compile()
        };
        if postgres_side {
            test_sql_postgres(build, expected(sql, params![1]));
        } else {
            test_sql_sqlite(build, expected(sql, params![1]));
        }
    }
}

#[test]
fn a_traversal_orders_by_its_alias() {
    test_sql_sqlite(
        |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| {
                    [eb.ref_json("profile", JsonOp::ArrowTextPath)
                        .key("auth")
                        .key("login_count")
                        .as_("logins")]
                })
                .order_by(("logins", "desc"))
                .compile()
        },
        expected(
            r#"select "profile"->>'$."auth"."login_count"' as "logins" from "wizard_metadata" order by "logins" desc"#,
            params![],
        ),
    );
}

#[test]
fn a_member_is_escaped_not_written() {
    // Postgres reads `\` in `E'..'` as an escape, so it is doubled; SQLite's literals have none.
    let chain = |op| {
        move |db: &kiseri::Kiseri| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| {
                    [eb.ref_json("profile", op)
                        .key("it's \\ \"; drop table wizard; --")
                        .as_("x")]
                })
                .compile()
        }
    };
    test_sql_postgres(
        chain(JsonOp::Arrow),
        expected(
            r#"select "profile"->E'it''s \\ "; drop table wizard; --' as "x" from "wizard_metadata""#,
            params![],
        ),
    );
    test_sql_sqlite(
        chain(JsonOp::ArrowText),
        expected(
            r#"select "profile"->>'it''s \ "; drop table wizard; --' as "x" from "wizard_metadata""#,
            params![],
        ),
    );

    // A path member is a JSON string inside a SQL string: `'` is doubled, `"` and (on SQLite) `\`
    // get a backslash, so the member cannot end either one.
    test_sql_sqlite(
        |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowTextPath).key(r#"a"b'c\d"#).as_("x")])
                .compile()
        },
        expected(
            r#"select "profile"->>'$."a\"b''c\\d"' as "x" from "wizard_metadata""#,
            params![],
        ),
    );
}

#[test]
fn a_column_is_quoted_and_a_malformed_one_is_an_error() {
    test_sql_sqlite(
        |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| {
                    [eb.ref_json("wizard_metadata.profile", JsonOp::ArrowText)
                        .key("a")
                        .as_("x")]
                })
                .compile()
        },
        expected(
            r#"select "wizard_metadata"."profile"->>'a' as "x" from "wizard_metadata""#,
            params![],
        ),
    );
    common::test_error(
        |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [eb.ref_json("a.b.c.d", JsonOp::Arrow).key("a").as_("x")])
                .compile()
        },
        |e| matches!(e, Error::InvalidReference { .. }),
    );
}

#[test]
fn a_traversal_with_no_step_is_the_column() {
    test_sql_postgres(
        |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [eb.ref_json("profile", JsonOp::Arrow).as_("x")])
                .compile()
        },
        expected(r#"select "profile" as "x" from "wizard_metadata""#, params![]),
    );
    test_sql_sqlite(
        |db| {
            db.select_from("wizard_metadata")
                .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowTextPath).as_("x")])
                .compile()
        },
        expected(r#"select "profile"->>'$' as "x" from "wizard_metadata""#, params![]),
    );
}

#[test]
fn a_hand_built_array_location_must_be_an_integer_or_from_end() {
    use kiseri::operation_node::{
        AliasNode, ColumnNode, ExpressionNode, FromNode, IdentifierNode, JsonPathLegKind, JsonPathLegNode,
        JsonPathNode, JsonReferenceNode, JsonTraversal, Op, OperatorNode, ReferenceColumn, ReferenceNode, RootNode,
        SchemableIdentifierNode, SelectQueryNode, SelectionNode, SelectionNodeChild, TableNode,
    };
    use kiseri::{QueryCompiler, QueryId};
    use kiseri_sqlite::SqliteQueryCompiler;

    let ident = |name: &str| IdentifierNode { name: name.into() };
    let table = |name: &str| TableNode {
        table: SchemableIdentifierNode {
            schema: None,
            identifier: ident(name),
        },
    };
    let compile = |value: &str| {
        let root = RootNode::Select(Box::new(SelectQueryNode {
            with: None,
            from: Some(FromNode {
                froms: vec![ExpressionNode::Table(table("wizard_metadata"))],
            }),
            distinct_on: vec![],
            front_modifiers: vec![],
            selections: vec![SelectionNode {
                selection: SelectionNodeChild::Alias(AliasNode {
                    node: Box::new(ExpressionNode::JsonReference(Box::new(JsonReferenceNode {
                        reference: ReferenceNode {
                            column: ReferenceColumn::Column(ColumnNode {
                                column: ident("nicknames"),
                            }),
                            table: Some(table("wizard_metadata")),
                        },
                        traversal: JsonTraversal::Path(JsonPathNode {
                            in_operator: Some(OperatorNode {
                                operator: Op::ArrowText,
                            }),
                            path_legs: vec![JsonPathLegNode {
                                kind: JsonPathLegKind::ArrayLocation,
                                value: value.into(),
                            }],
                        }),
                    }))),
                    alias: ident("x"),
                }),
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
        }));
        SqliteQueryCompiler.compile_query(&root, QueryId::new())
    };

    assert_eq!(
        compile("0").unwrap().sql,
        r#"select "wizard_metadata"."nicknames"->>'$[0]' as "x" from "wizard_metadata""#
    );
    assert_eq!(
        compile("-1").unwrap().sql,
        r#"select "wizard_metadata"."nicknames"->>'$[-1]' as "x" from "wizard_metadata""#
    );
    assert_eq!(
        compile("#-1").unwrap().sql,
        r#"select "wizard_metadata"."nicknames"->>'$[#-1]' as "x" from "wizard_metadata""#
    );
    for value in ["0]' or '1'='1", "last", "#-", "-", "", "1.0", "+1"] {
        match compile(value) {
            Err(Error::InvalidJsonArrayLocation { value: found }) => assert_eq!(found, value),
            other => panic!("{value:?}: expected InvalidJsonArrayLocation, got {other:?}"),
        }
    }
}
