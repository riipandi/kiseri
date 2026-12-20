//! Node-level compile tests for the DDL statements, per dialect.

use kiseri::operation_node::*;
use kiseri::{Error, QueryCompiler, QueryId, Value};
use kiseri_postgres::PostgresQueryCompiler;
use kiseri_sqlite::SqliteQueryCompiler;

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

fn column(name: &str) -> ColumnNode {
    ColumnNode { column: ident(name) }
}

fn data_type(name: &str) -> ExpressionNode {
    ExpressionNode::DataType(DataTypeNode::new(name).expect("a listed data type"))
}

fn definition(name: &str, type_name: &str) -> ColumnDefinitionNode {
    ColumnDefinitionNode {
        column: column(name),
        data_type: data_type(type_name),
        references: None,
        primary_key: false,
        auto_increment: false,
        unique: false,
        not_null: false,
        default_to: None,
        check: None,
        generated: None,
        front_modifiers: vec![],
        end_modifiers: vec![],
        nulls_not_distinct: false,
        if_not_exists: false,
        unsigned: false,
    }
}

fn immediate(value: impl Into<Value>) -> ExpressionNode {
    ExpressionNode::Value(ValueNode {
        value: value.into(),
        immediate: true,
    })
}

fn create_table(name: &str, columns: Vec<ColumnDefinitionNode>) -> CreateTableNode {
    CreateTableNode {
        table: table(name),
        columns,
        constraints: vec![],
        temporary: false,
        if_not_exists: false,
        on_commit: None,
        front_modifiers: vec![],
        end_modifiers: vec![],
        select_query: None,
    }
}

fn alter_table(name: &str) -> AlterTableNode {
    AlterTableNode {
        table: table(name),
        rename_to: None,
        set_schema: None,
        column_alterations: vec![],
        add_constraint: None,
        drop_constraint: None,
        rename_constraint: None,
        add_index: None,
    }
}

fn compile(compiler: &dyn QueryCompiler, root: RootNode) -> Result<String, Error> {
    let query = compiler.compile_query(&root, QueryId::new())?;
    assert!(query.parameters.is_empty(), "DDL binds no parameter");
    Ok(query.sql)
}

fn check(root: RootNode, postgres: &str, sqlite: &str) {
    assert_eq!(compile(&PostgresQueryCompiler, root.clone()).unwrap(), postgres);
    assert_eq!(compile(&SqliteQueryCompiler, root).unwrap(), sqlite);
}

fn check_same(root: RootNode, sql: &str) {
    check(root, sql, sql);
}

#[test]
fn create_table_writes_columns_in_kysely_order() {
    let mut id = definition("id", "integer");
    id.primary_key = true;
    id.auto_increment = true;
    id.not_null = true;
    let mut house_id = definition("house_id", "integer");
    house_id.references = Some(ReferencesNode {
        table: table("house"),
        columns: vec![column("id")],
        on_delete: Some(OnModifyForeignAction::Cascade),
        on_update: Some(OnModifyForeignAction::Restrict),
    });
    let mut name = definition("first_name", "varchar(255)");
    name.default_to = Some(DefaultValueNode {
        default_value: immediate(5),
    });
    name.unique = true;
    name.not_null = true;
    name.check = Some(CheckConstraintNode {
        expression: ExpressionNode::Raw(RawNode::new("length(first_name) > 1", vec![])),
        name: None,
    });
    let root = RootNode::CreateTable(Box::new(create_table("wizard", vec![id, house_id, name])));
    check(
        root,
        r#"create table "wizard" ("id" integer not null primary key auto_increment, "house_id" integer references "house" ("id") on delete cascade on update restrict, "first_name" varchar(255) default 5 not null unique check (length(first_name) > 1))"#,
        r#"create table "wizard" ("id" integer not null primary key autoincrement, "house_id" integer references "house" ("id") on delete cascade on update restrict, "first_name" varchar(255) default 5 not null unique check (length(first_name) > 1))"#,
    );
}

#[test]
fn create_table_writes_constraints_after_columns() {
    let mut node = create_table("wizard", vec![definition("a", "integer"), definition("b", "integer")]);
    node.temporary = true;
    node.if_not_exists = true;
    node.constraints = vec![
        ConstraintNode::PrimaryKey(PrimaryKeyConstraintNode {
            columns: vec![column("a"), column("b")],
            name: Some(ident("pk")),
            deferrable: Some(true),
            initially_deferred: Some(false),
        }),
        ConstraintNode::Unique(UniqueConstraintNode {
            columns: vec![column("a")],
            name: None,
            nulls_not_distinct: true,
            deferrable: Some(false),
            initially_deferred: Some(true),
        }),
        ConstraintNode::ForeignKey(ForeignKeyConstraintNode {
            columns: vec![column("b")],
            references: ReferencesNode {
                table: table("house"),
                columns: vec![column("id")],
                on_delete: None,
                on_update: None,
            },
            on_delete: Some(OnModifyForeignAction::SetNull),
            on_update: Some(OnModifyForeignAction::NoAction),
            name: Some(ident("fk")),
            deferrable: None,
            initially_deferred: None,
        }),
    ];
    node.on_commit = Some(OnCommitAction::DeleteRows);
    node.end_modifiers = vec![ExpressionNode::Raw(RawNode::new("strict", vec![]))];
    check_same(
        RootNode::CreateTable(Box::new(node)),
        r#"create temporary table if not exists "wizard" ("a" integer, "b" integer, constraint "pk" primary key ("a", "b") deferrable initially immediate, unique nulls not distinct ("a") not deferrable initially deferred, constraint "fk" foreign key ("b") references "house" ("id") on delete set null on update no action) on commit delete rows strict"#,
    );
}

#[test]
fn create_table_as_a_query_has_no_column_list_and_no_parentheses() {
    let mut node = create_table("hufflepuff", vec![definition("ignored", "integer")]);
    node.select_query = Some(ExpressionNode::SelectQuery(Box::new(SelectQueryNode {
        with: None,
        distinct_on: vec![],
        from: Some(FromNode {
            froms: vec![ExpressionNode::Table(table("wizard"))],
        }),
        front_modifiers: vec![],
        selections: vec![SelectionNode {
            selection: SelectionNodeChild::SelectAll(SelectAllNode),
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
    })));
    check_same(
        RootNode::CreateTable(Box::new(node)),
        r#"create table "hufflepuff" as select * from "wizard""#,
    );
}

#[test]
fn text_defaults_are_escaped_per_dialect() {
    let mut spell = definition("incantation", "text");
    spell.default_to = Some(DefaultValueNode {
        default_value: immediate(r"Expecto \ 'Patronum'"),
    });
    check(
        RootNode::CreateTable(Box::new(create_table("spell", vec![spell]))),
        r#"create table "spell" ("incantation" text default E'Expecto \\ ''Patronum''')"#,
        r#"create table "spell" ("incantation" text default 'Expecto \ ''Patronum''')"#,
    );
}

#[test]
fn defaults_without_a_literal_form_are_errors() {
    let mut spell = definition("incantation", "text");
    spell.default_to = Some(DefaultValueNode {
        default_value: immediate(Value::Bytes(vec![1])),
    });
    let root = RootNode::CreateTable(Box::new(create_table("spell", vec![spell])));
    assert!(matches!(
        compile(&PostgresQueryCompiler, root.clone()),
        Err(Error::InvalidImmediateValue { .. })
    ));
    assert!(matches!(
        compile(&SqliteQueryCompiler, root),
        Err(Error::InvalidImmediateValue { .. })
    ));
}

#[test]
fn generated_columns_and_identity() {
    let mut total = definition("total", "integer");
    total.generated = Some(GeneratedNode {
        by_default: false,
        always: true,
        identity: false,
        stored: true,
        expression: Some(ExpressionNode::Raw(RawNode::new("a + b", vec![]))),
    });
    let mut id = definition("id", "bigint");
    id.generated = Some(GeneratedNode {
        by_default: true,
        always: false,
        identity: true,
        stored: false,
        expression: None,
    });
    check_same(
        RootNode::CreateTable(Box::new(create_table("artifact", vec![total, id]))),
        r#"create table "artifact" ("total" integer generated always as (a + b) stored, "id" bigint generated by default as identity)"#,
    );
}

#[test]
fn drop_table() {
    check_same(
        RootNode::DropTable(Box::new(DropTableNode {
            table: table("wizard"),
            temporary: true,
            if_exists: true,
            cascade: true,
        })),
        r#"drop temporary table if exists "wizard" cascade"#,
    );
}

#[test]
fn alter_table_column_alterations_are_a_comma_list() {
    let mut node = alter_table("wizard");
    let mut patronus = definition("patronus", "text");
    patronus.if_not_exists = true;
    node.column_alterations = vec![
        AlterTableColumnAlterationNode::AddColumn(Box::new(AddColumnNode { column: patronus })),
        AlterTableColumnAlterationNode::DropColumn(DropColumnNode {
            column: column("wand"),
            if_exists: true,
        }),
        AlterTableColumnAlterationNode::RenameColumn(RenameColumnNode {
            column: column("first_name"),
            rename_to: column("given_name"),
        }),
    ];
    check_same(
        RootNode::AlterTable(Box::new(node)),
        r#"alter table "wizard" add column if not exists "patronus" text, drop column if exists "wand", rename column "first_name" to "given_name""#,
    );
}

#[test]
fn alter_column_variants() {
    let alter = |change: fn(&mut AlterColumnNode)| {
        let mut alteration = AlterColumnNode {
            column: column("wand"),
            data_type: None,
            set_default: None,
            drop_default: false,
            set_not_null: false,
            drop_not_null: false,
        };
        change(&mut alteration);
        let mut node = alter_table("wizard");
        node.column_alterations = vec![AlterTableColumnAlterationNode::AlterColumn(alteration)];
        RootNode::AlterTable(Box::new(node))
    };
    check_same(
        alter(|a| a.data_type = Some(data_type("bigint"))),
        r#"alter table "wizard" alter column "wand" type bigint"#,
    );
    check(
        alter(|a| a.set_default = Some(immediate("Holly"))),
        r#"alter table "wizard" alter column "wand" set default E'Holly'"#,
        r#"alter table "wizard" alter column "wand" set default 'Holly'"#,
    );
    check_same(
        alter(|a| a.drop_default = true),
        r#"alter table "wizard" alter column "wand" drop default"#,
    );
    check_same(
        alter(|a| a.set_not_null = true),
        r#"alter table "wizard" alter column "wand" set not null"#,
    );
    check_same(
        alter(|a| a.drop_not_null = true),
        r#"alter table "wizard" alter column "wand" drop not null"#,
    );
}

#[test]
fn alter_table_renames_and_constraints() {
    let mut rename = alter_table("wizard");
    rename.rename_to = Some(table("witch"));
    check_same(
        RootNode::AlterTable(Box::new(rename)),
        r#"alter table "wizard" rename to "witch""#,
    );

    let mut set_schema = alter_table("wizard");
    set_schema.set_schema = Some(ident("hogwarts"));
    check_same(
        RootNode::AlterTable(Box::new(set_schema)),
        r#"alter table "wizard" set schema "hogwarts""#,
    );

    let mut add = alter_table("wizard");
    add.add_constraint = Some(AddConstraintNode {
        constraint: ConstraintNode::Check(CheckConstraintNode {
            expression: ExpressionNode::Raw(RawNode::new("age > 10", vec![])),
            name: Some(ident("check_age")),
        }),
    });
    check_same(
        RootNode::AlterTable(Box::new(add)),
        r#"alter table "wizard" add constraint "check_age" check (age > 10)"#,
    );

    let mut drop = alter_table("wizard");
    drop.drop_constraint = Some(DropConstraintNode {
        constraint_name: ident("fk_house"),
        if_exists: true,
        modifier: Some(DropConstraintModifier::Cascade),
    });
    check_same(
        RootNode::AlterTable(Box::new(drop)),
        r#"alter table "wizard" drop constraint if exists "fk_house" cascade"#,
    );

    let mut rename_constraint = alter_table("wizard");
    rename_constraint.rename_constraint = Some(RenameConstraintNode {
        old_name: ident("fk_house"),
        new_name: ident("fk_hogwarts_house"),
    });
    check_same(
        RootNode::AlterTable(Box::new(rename_constraint)),
        r#"alter table "wizard" rename constraint "fk_house" to "fk_hogwarts_house""#,
    );
}

#[test]
fn create_index_with_columns_expression_and_condition() {
    let root = RootNode::CreateIndex(Box::new(CreateIndexNode {
        name: ident("wizard_name_idx"),
        table: Some(table("wizard")),
        columns: vec![
            ExpressionNode::Column(column("first_name")),
            ExpressionNode::OrderByItem(Box::new(OrderByItemNode {
                order_by: ExpressionNode::Column(column("last_name")),
                direction: Some(RawNode::new("desc", vec![])),
            })),
            ExpressionNode::Raw(RawNode::new("(lower(house))", vec![])),
        ],
        unique: true,
        using: Some(RawNode::new("btree", vec![])),
        if_not_exists: true,
        where_: Some(WhereNode {
            where_: ExpressionNode::BinaryOperation(BinaryOperationNode {
                left_operand: Box::new(ExpressionNode::Column(column("house"))),
                operator: OperatorNode { operator: Op::Eq },
                right_operand: Box::new(immediate("Gryffindor")),
            }),
        }),
        nulls_not_distinct: true,
    }));
    check(
        root,
        r#"create unique index if not exists "wizard_name_idx" on "wizard" using btree ("first_name", "last_name" desc, (lower(house))) nulls not distinct where "house" = E'Gryffindor'"#,
        r#"create unique index if not exists "wizard_name_idx" on "wizard" using btree ("first_name", "last_name" desc, (lower(house))) nulls not distinct where "house" = 'Gryffindor'"#,
    );
}

#[test]
fn drop_index() {
    check_same(
        RootNode::DropIndex(Box::new(DropIndexNode {
            name: SchemableIdentifierNode {
                schema: Some(ident("hogwarts")),
                identifier: ident("wizard_name_idx"),
            },
            table: Some(table("wizard")),
            if_exists: true,
            cascade: true,
        })),
        r#"drop index if exists "hogwarts"."wizard_name_idx" on "wizard" cascade"#,
    );
}
