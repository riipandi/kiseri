//! DDL against a real Postgres (`DATABASE_URL`), in the per-test schema.

mod common;

use kiseri::dialect::postgres::PostgresQueryCompiler;
use kiseri::driver::Driver;
use kiseri::operation_node::*;
use kiseri::{QueryCompiler, QueryId, Value};

use common::Fixture;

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

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_text_default_with_a_quote_and_a_backslash_round_trips() {
    let incantation = r"Expecto \ 'Patronum'; drop table house --";
    let fixture = Fixture::new().await;
    let query = PostgresQueryCompiler
        .compile_query(&spell_with_default(incantation), QueryId::new())
        .unwrap();
    let mut connection = fixture.driver.acquire_connection().await.unwrap();
    connection.execute_query(&query).await.unwrap();
    fixture.driver.release_connection(connection).await.unwrap();

    let db = &fixture.db;
    db.insert_into("spell_note").default_values().execute().await.unwrap();
    let rows = db
        .select_from("spell_note")
        .select("incantation")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows[0].get::<String>("incantation").unwrap(), incantation);
}
