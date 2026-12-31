//! The contracts of `OperationNodeTransformer` and `OperationNodeVisitor`, over one statement or more
//! for each kind of root node with a builder.
//!
//! A default method that forgets a child leaves that child as it was, and nothing else notices. So the
//! tests change every name and every bound value through the transformer and expect the change at each
//! place in the SQL and in the parameters, and nowhere else.

#[macro_use]
mod common;

use common::{mssql_db, mysql_db};
use kiseri::operation_node::{
    ColumnUpdateNode, IdentifierNode, OnModifyForeignAction, OperationNodeTransformer, OperationNodeVisitor,
    PrimitiveValueListNode, RootNode, TableNode, ValueNode,
};
use kiseri::plugin::Plugin;
use kiseri::query_builder::JsonOp;
use kiseri::{CompiledQuery, Kiseri, QueryId, Result, Value, sql};
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;

type Build = fn(&Kiseri) -> Result<CompiledQuery>;

fn postgres() -> Kiseri {
    Kiseri::new(PostgresDialect::compile_only())
}

fn sqlite() -> Kiseri {
    Kiseri::new(SqliteDialect::compile_only())
}

/// Every statement with the dialects that write it.
fn statements() -> Vec<(&'static str, Vec<Kiseri>, Build)> {
    let all = || vec![postgres(), sqlite(), mysql_db()];
    vec![
        ("select with nested expressions", all(), |db| {
            db.with("pupil", db.select_from("wizard").select("id").and_where("house_id", "=", 1))
                .select_from("wizard as w")
                .inner_join("house as h", "h.id", "w.house_id")
                .select(["w.first_name as name", "h.name as house"])
                .select_expr(|eb| {
                    [
                        eb.case()
                            .when("w.age", ">", 17)
                            .then("adult")
                            .else_("minor")
                            .end()
                            .as_("stage"),
                        eb.fn_()
                            .count("w.id")
                            .over(|over| over.partition_by("w.house_id").order_by("w.age"))
                            .as_("rank"),
                        eb.select_from("spell as s")
                            .select("s.name")
                            .and_where_ref("s.wizard_id", "=", "w.id")
                            .limit(1)
                            .as_("spell"),
                    ]
                })
                .and_where_expr(|eb| {
                    eb.or([
                        eb.cmp("w.first_name", "=", "Harry"),
                        eb.and([
                            eb.cmp("w.last_name", "in", ["Granger", "Weasley"]),
                            eb.not(eb.exists(eb.select_from("owl").select("owl.id").and_where_ref(
                                "owl.wizard_id",
                                "=",
                                "w.id",
                            ))),
                        ]),
                    ])
                })
                .group_by(["w.id", "h.name"])
                .having("w.age", ">", 11)
                .order_by("w.first_name")
                .limit(7)
                .offset(3)
                .compile()
        }),
        ("select with a set operation", all(), |db| {
            db.select_from("wizard")
                .select("first_name")
                .union(db.select_from("house").select("founder").and_where("id", "=", 4))
                .compile()
        }),
        ("select with raw sql", all(), |db| {
            db.select_from("wizard")
                .select_all()
                .and_where("id", "=", sql::val(7))
                .compile()
        }),
        ("select distinct on", vec![postgres()], |db| {
            db.select_from("wizard")
                .distinct_on(["house_id"])
                .select("first_name")
                .compile()
        }),
        ("select with a json path", vec![sqlite(), mysql_db()], |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.ref_json("profile", JsonOp::ArrowTextPath)
                        .key("patronus")
                        .at(0)
                        .as_("p")]
                })
                .compile()
        }),
        ("select with a json operator chain", vec![postgres()], |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.ref_json("profile", JsonOp::ArrowText)
                        .key("patronus")
                        .key("form")
                        .as_("p")]
                })
                .compile()
        }),
        ("insert on conflict", vec![postgres(), sqlite()], |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into()), ("founder", "Godric".into())])
                .on_conflict(|oc| oc.columns(["name"]).do_update_set().set("founder", "Godric Gryffindor"))
                .returning("id")
                .compile()
        }),
        ("insert on duplicate key", vec![mysql_db()], |db| {
            db.insert_into("house")
                .values([("name", "Gryffindor".into())])
                .on_duplicate_key_update("founder", "Godric")
                .compile()
        }),
        ("insert from a select", all(), |db| {
            db.insert_into("house")
                .columns(["name"])
                .expression(db.select_from("wizard").select("last_name").and_where("id", "=", 1))
                .compile()
        }),
        ("update from another table", vec![postgres(), sqlite()], |db| {
            db.update_table("wizard as w")
                .from("house as h")
                .set("last_name", "Potter")
                .and_where_ref("w.house_id", "=", "h.id")
                .and_where("h.name", "=", "Gryffindor")
                .returning("w.id")
                .compile()
        }),
        ("update with order and limit", vec![mysql_db()], |db| {
            db.update_table("wizard")
                .set("last_name", "Potter")
                .order_by("id")
                .limit(2)
                .compile()
        }),
        ("delete using another table", vec![postgres()], |db| {
            db.delete_from("wizard")
                .using("house")
                .and_where_ref("wizard.house_id", "=", "house.id")
                .and_where("house.name", "=", "Slytherin")
                .returning("wizard.id")
                .compile()
        }),
        ("delete with order and limit", vec![mysql_db()], |db| {
            db.delete_from("wizard").order_by("id").limit(2).compile()
        }),
        ("merge", vec![postgres(), mssql_db()], |db| {
            db.merge_into("wizard")
                .using("owl", "owl.wizard_id", "wizard.id")
                .when_matched_and("wizard.house", "=", "Gryffindor")
                .then_update_set(|set| set.set("house", "Ravenclaw"))
                .when_matched()
                .then_delete()
                .when_not_matched()
                .then_insert_values(|set| set.set("house", "Hufflepuff"))
                .compile()
        }),
        ("create table", vec![postgres(), sqlite()], |db| {
            db.schema()
                .create_table("spell")
                .if_not_exists()
                .add_column_with("id", "integer", |col| col.primary_key())
                .add_column_with("wizard_id", "integer", |col| {
                    col.references("wizard.id").on_delete(OnModifyForeignAction::Cascade)
                })
                .add_column_with("power", "integer", |col| {
                    col.not_null()
                        .default_to(1)
                        .check(sql::join([sql::ref_("power"), sql::ref_("cost")], sql::raw(" > ")))
                })
                .add_column_with("cost", "integer", |col| col.generated_always_as(sql::ref_("power")).stored())
                .add_primary_key_constraint("spell_pk", ["id", "wizard_id"])
                .add_unique_constraint("spell_unique", ["power"])
                .add_check_constraint("spell_check", sql::ref_("cost"))
                .add_foreign_key_constraint("spell_fk", ["wizard_id"], "wizard", ["id"])
                .compile()
        }),
        ("create table from a select", all(), |db| {
            db.schema()
                .create_table("graduate")
                .as_(db.select_from("wizard").select("first_name"))
                .compile()
        }),
        ("alter table columns", vec![postgres()], |db| {
            db.schema()
                .alter_table("wizard")
                .add_column("wand", "text")
                .drop_column("owl")
                .rename_column("house", "house_id")
                .alter_column("age", |col| col.set_data_type("bigint"))
                .alter_column("name", |col| col.set_default(sql::ref_("nickname")))
                .compile()
        }),
        ("alter table modify column", vec![mysql_db()], |db| {
            db.schema()
                .alter_table("wizard")
                .modify_column("wand", "text")
                .compile()
        }),
        ("alter table rename", all(), |db| {
            db.schema().alter_table("wizard").rename_to("witch").compile()
        }),
        ("alter table set schema", vec![postgres()], |db| {
            db.schema().alter_table("wizard").set_schema("hogwarts").compile()
        }),
        ("alter table add constraint", vec![postgres()], |db| {
            db.schema()
                .alter_table("wizard")
                .add_foreign_key_constraint("wizard_fk", ["house_id"], "house", ["id"])
                .compile()
        }),
        ("alter table drop constraint", vec![postgres()], |db| {
            db.schema().alter_table("wizard").drop_constraint("wizard_fk").compile()
        }),
        ("alter table rename constraint", vec![postgres()], |db| {
            db.schema()
                .alter_table("wizard")
                .rename_constraint("wizard_fk", "wizard_house_fk")
                .compile()
        }),
        ("alter table add index", vec![mysql_db()], |db| {
            db.schema()
                .alter_table("wizard")
                .add_index("wizard_name_index")
                .column("first_name")
                .compile()
        }),
        ("drop table", all(), |db| db.schema().drop_table("wizard").if_exists().compile()),
        ("create index", vec![postgres(), sqlite()], |db| {
            db.schema()
                .create_index("wizard_name_index")
                .on("wizard")
                .columns(["first_name", "last_name"])
                .and_where("house_id", "=", sql::ref_("id"))
                .compile()
        }),
        ("drop index", vec![postgres(), sqlite()], |db| {
            db.schema().drop_index("wizard_name_index").if_exists().compile()
        }),
    ]
}

struct Identity;

impl OperationNodeTransformer for Identity {}

fn changed(value: Value) -> Value {
    match value {
        Value::Text(text) => Value::Text(format!("{text}!")),
        Value::I64(number) => Value::I64(number + 1_000),
        other => panic!("the statements bind only text and integers, not {other:?}"),
    }
}

/// Appends `_x` to every name and changes every bound value. An immediate is SQL text, so it stays.
struct ChangeEverything;

impl OperationNodeTransformer for ChangeEverything {
    fn transform_identifier(&mut self, node: IdentifierNode) -> IdentifierNode {
        IdentifierNode {
            name: format!("{}_x", node.name),
        }
    }

    fn transform_value(&mut self, node: ValueNode) -> ValueNode {
        match node.immediate {
            true => node,
            false => ValueNode {
                value: changed(node.value),
                ..node
            },
        }
    }

    fn transform_primitive_value_list(&mut self, node: PrimitiveValueListNode) -> PrimitiveValueListNode {
        PrimitiveValueListNode {
            values: node.values.into_iter().map(changed).collect(),
        }
    }
}

impl Plugin for ChangeEverything {
    fn transform_query(&self, _query_id: QueryId, node: RootNode) -> RootNode {
        Self.transform_root(node)
    }
}

/// The names and bound values in the order the visitor meets them.
#[derive(Default)]
struct Seen {
    names: Vec<String>,
    values: Vec<Value>,
}

impl OperationNodeVisitor for Seen {
    fn visit_identifier(&mut self, node: &IdentifierNode) {
        self.names.push(node.name.clone());
    }

    fn visit_value(&mut self, node: &ValueNode) {
        if !node.immediate {
            self.values.push(node.value.clone());
        }
    }

    fn visit_primitive_value_list(&mut self, node: &PrimitiveValueListNode) {
        self.values.extend(node.values.iter().cloned());
    }
}

/// The quoted names of `sql`, and `sql` with `_x` at the end of each. A quote inside a string literal,
/// as in a JSON path, starts no name.
fn quoted_names(sql: &str) -> (Vec<String>, String) {
    let (mut names, mut changed) = (Vec::new(), String::new());
    let (mut name, mut in_string) = (None::<String>, false);
    for c in sql.chars() {
        in_string ^= c == '\'' && name.is_none();
        match (c, name.take()) {
            ('"' | '`' | '[' | ']', Some(done)) => {
                changed.push_str("_x");
                names.push(done);
            }
            ('"' | '`' | '[', None) if !in_string => name = Some(String::new()),
            (_, Some(mut open)) => {
                open.push(c);
                name = Some(open);
            }
            (_, None) => {}
        }
        changed.push(c);
    }
    (names, changed)
}

fn sorted<T: std::fmt::Debug>(items: &[T]) -> Vec<String> {
    let mut items: Vec<_> = items.iter().map(|item| format!("{item:?}")).collect();
    items.sort();
    items
}

fn each_statement(check: impl Fn(&str, &Kiseri, Build, CompiledQuery)) {
    for (name, dialects, build) in statements() {
        for db in dialects {
            let compiled = build(&db).unwrap_or_else(|error| panic!("{name}: {error}"));
            check(&format!("{name}: {}", compiled.sql), &db, build, compiled);
        }
    }
}

#[test]
fn the_default_transformer_returns_the_same_tree() {
    each_statement(|name, _, _, compiled| {
        assert_eq!(Identity.transform_root(compiled.query.clone()), compiled.query, "{name}");
    });
}

#[test]
fn a_transformer_reaches_every_name_and_value_and_changes_nothing_else() {
    each_statement(|name, db, build, before| {
        let after = build(&db.with_plugin(ChangeEverything)).unwrap();
        assert_eq!(after.sql, quoted_names(&before.sql).1, "{name}");
        let expected: Vec<_> = before.parameters.into_iter().map(changed).collect();
        assert_eq!(after.parameters, expected, "{name}");
    });
}

#[test]
fn a_visitor_meets_every_name_and_value_once() {
    each_statement(|name, _, _, compiled| {
        let mut seen = Seen::default();
        seen.visit_root(&compiled.query);
        assert_eq!(sorted(&seen.names), sorted(&quoted_names(&compiled.sql).0), "{name}");
        assert_eq!(sorted(&seen.values), sorted(&compiled.parameters), "{name}");
    });
}

#[test]
fn a_visitor_follows_the_fields_of_a_node_not_the_order_of_the_sql() {
    let compiled = postgres()
        .select_from("wizard")
        .select("first_name")
        .and_where("house_id", "=", 1)
        .order_by("last_name")
        .limit(2)
        .compile()
        .unwrap();
    assert_eq!(
        compiled.sql,
        r#"select "first_name" from "wizard" where "house_id" = $1 order by "last_name" limit $2"#
    );
    let mut seen = Seen::default();
    seen.visit_root(&compiled.query);
    assert_eq!(seen.names, ["wizard", "first_name", "last_name", "house_id"]);
    assert_eq!(seen.values, params![1, 2]);
}

#[test]
fn a_transformer_of_one_kind_leaves_the_others_alone() {
    /// Moves `wizard` to the schema `hogwarts`. A reference such as `w.first_name` holds its alias as a
    /// table too, so the name is what tells them apart.
    struct Move;
    impl OperationNodeTransformer for Move {
        fn transform_table(&mut self, mut node: TableNode) -> TableNode {
            if node.table.schema.is_none() && node.table.identifier.name == "wizard" {
                node.table.schema = Some(IdentifierNode {
                    name: "hogwarts".to_owned(),
                });
            }
            node
        }
    }
    let query = postgres()
        .select_from("wizard as w")
        .select("w.first_name as name")
        .and_where_expr(|eb| {
            eb.exists(
                eb.select_from("azkaban.wizard")
                    .select("id")
                    .and_where("name", "=", "Sirius"),
            )
        })
        .compile()
        .unwrap();
    let moved = postgres()
        .select_from("hogwarts.wizard as w")
        .select("w.first_name as name")
        .and_where_expr(|eb| {
            eb.exists(
                eb.select_from("azkaban.wizard")
                    .select("id")
                    .and_where("name", "=", "Sirius"),
            )
        })
        .compile()
        .unwrap();
    assert_eq!(Move.transform_root(query.query), moved.query);
}

#[test]
fn an_overriding_method_decides_whether_its_children_are_visited() {
    /// Stops at each assignment of an update.
    #[derive(Default)]
    struct SkipAssignments(Seen);
    impl OperationNodeVisitor for SkipAssignments {
        fn visit_column_update(&mut self, _: &ColumnUpdateNode) {}

        fn visit_identifier(&mut self, node: &IdentifierNode) {
            self.0.visit_identifier(node);
        }
    }
    let compiled = postgres()
        .update_table("wizard")
        .set("last_name", "Potter")
        .and_where("id", "=", 1)
        .compile()
        .unwrap();
    let mut seen = SkipAssignments::default();
    seen.visit_root(&compiled.query);
    assert_eq!(seen.0.names, ["wizard", "id"]);
}
