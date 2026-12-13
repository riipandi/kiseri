//! DDL against an in-memory SQLite database.

mod common;

use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::dialect::sqlite::SqliteQueryCompiler;
use kiseri::driver::Driver;
use kiseri::operation_node::*;
use kiseri::{Kiseri, QueryCompiler, QueryId, Value};
use kiseri_sqlite::SqliteDriver;

use common::block_on;

fn ident(name: &str) -> IdentifierNode {
    IdentifierNode { name: name.into() }
}

/// A one-column table whose text default holds a quote and a backslash.
fn spell_with_default(default: &str) -> RootNode {
    RootNode::CreateTable(Box::new(CreateTableNode {
        table: TableNode {
            table: SchemableIdentifierNode {
                schema: None,
                identifier: ident("spell_note"),
            },
        },
        columns: vec![ColumnDefinitionNode {
            column: ColumnNode {
                column: ident("incantation"),
            },
            data_type: ExpressionNode::DataType(DataTypeNode::new("text").unwrap()),
            references: None,
            primary_key: false,
            auto_increment: false,
            unique: false,
            not_null: false,
            default_to: Some(DefaultValueNode {
                default_value: ExpressionNode::Value(ValueNode {
                    value: Value::from(default),
                    immediate: true,
                }),
            }),
            check: None,
            generated: None,
            front_modifiers: vec![],
            end_modifiers: vec![],
            nulls_not_distinct: false,
            if_not_exists: false,
        }],
        constraints: vec![],
        temporary: false,
        if_not_exists: false,
        on_commit: None,
        front_modifiers: vec![],
        end_modifiers: vec![],
        select_query: None,
    }))
}

#[test]
fn a_text_default_with_a_quote_and_a_backslash_round_trips() {
    let incantation = r"Expecto \ 'Patronum'; drop table house --";
    let driver = SqliteDriver::in_memory().unwrap();
    let query = SqliteQueryCompiler
        .compile_query(&spell_with_default(incantation), QueryId::new())
        .unwrap();
    block_on(async {
        let mut connection = driver.acquire_connection().await.unwrap();
        connection.execute_query(&query).await.unwrap();
        driver.release_connection(connection).await.unwrap();
    });

    let db = Kiseri::new(SqliteDialect::new(driver));
    block_on(db.insert_into("spell_note").default_values().execute()).unwrap();
    let rows = block_on(db.select_from("spell_note").select("incantation").execute()).unwrap();
    assert_eq!(rows[0].get::<String>("incantation").unwrap(), incantation);
}
