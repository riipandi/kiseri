//! DDL against a real Postgres (`DATABASE_URL`), in the per-test schema.

#![cfg(feature = "driver")]

mod common;

use kiseri::driver::Driver;
use kiseri::operation_node::*;
use kiseri::operation_node::{OnCommitAction, OnModifyForeignAction};
use kiseri::{Error, QueryCompiler, QueryId, Value};
use kiseri_postgres::PostgresQueryCompiler;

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

async fn table_names(fixture: &Fixture) -> Vec<String> {
    fixture
        .db
        .select_from("information_schema.tables")
        .select("table_name")
        .where_("table_schema", "=", fixture.schema.as_str())
        .order_by("table_name")
        .execute()
        .await
        .unwrap()
        .iter()
        .map(|row| row.get::<String>("table_name").unwrap())
        .collect()
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn create_table_runs_with_columns_defaults_and_constraints() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    db.schema()
        .create_table("artifact")
        .add_column_with("id", "bigint", |col| col.generated_always_as_identity().primary_key())
        .add_column_with("name", "varchar(80)", |col| col.not_null().default_to("Chalice 'of' Fire"))
        .add_column_with("owner_id", "integer", |col| {
            col.references("wizard.id").on_delete(OnModifyForeignAction::Cascade)
        })
        .add_column_with("weight", "numeric(6, 2)", |col| col.default_to(1.5))
        .add_column_with("double_weight", "numeric(6, 2)", |col| {
            col.generated_always_as(kiseri::sql::raw("weight * 2")).stored()
        })
        .add_column_with("location", "text", |col| col.unique().nulls_not_distinct())
        .add_check_constraint("weight_is_positive", kiseri::sql::raw("weight > 0"))
        .add_unique_constraint_with("artifact_name_unique", ["name"], |uc| uc.deferrable().initially_deferred())
        .execute()
        .await
        .unwrap();
    assert!(table_names(&fixture).await.contains(&"artifact".to_owned()));

    db.insert_into("artifact")
        .values([("owner_id", 1.into())])
        .execute()
        .await
        .unwrap();
    let row = db
        .select_from("artifact")
        .select(["name", "double_weight"])
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<String>("name").unwrap(), "Chalice 'of' Fire");
    assert_eq!(row.get::<String>("double_weight").unwrap(), "3.00");

    let error = db
        .insert_into("artifact")
        .values([("name", "Sword".into()), ("weight", (-1).into())])
        .execute()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Database(e) if e.kind() == kiseri::DatabaseErrorKind::CheckViolation));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn a_text_default_round_trips_through_the_builders() {
    let incantation = r"Expecto \ 'Patronum'; drop table house --";
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    db.schema()
        .create_table("spell_note")
        .add_column_with("incantation", "text", |col| col.default_to(incantation))
        .execute()
        .await
        .unwrap();
    db.insert_into("spell_note").default_values().execute().await.unwrap();
    let rows = db
        .select_from("spell_note")
        .select("incantation")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows[0].get::<String>("incantation").unwrap(), incantation);
    assert!(table_names(&fixture).await.contains(&"house".to_owned()));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn create_table_as_temporary_and_drop_table_run() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    db.schema()
        .create_table("slytherin")
        .as_(
            db.select_from("wizard")
                .select(["first_name", "house_id"])
                .where_("house_id", "=", 2),
        )
        .execute()
        .await
        .unwrap();
    let rows = db
        .select_from("slytherin")
        .select("first_name")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows[0].get::<String>("first_name").unwrap(), "Draco");

    db.transaction(async |trx| {
        trx.schema()
            .create_table("scratch")
            .temporary()
            .on_commit(OnCommitAction::Drop)
            .add_column("name", "text")
            .execute()
            .await?;
        trx.insert_into("scratch")
            .values([("name", "Lumos".into())])
            .execute()
            .await
    })
    .await
    .unwrap();

    db.schema().drop_table("slytherin").cascade().execute().await.unwrap();
    db.schema().drop_table("slytherin").if_exists().execute().await.unwrap();
    assert!(db.schema().drop_table("slytherin").execute().await.is_err());
    assert!(!table_names(&fixture).await.contains(&"slytherin".to_owned()));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn alter_table_runs_columns_and_constraints() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    db.schema()
        .create_table("patronus")
        .add_column_with("id", "integer", |col| col.not_null())
        .add_column("wizard_id", "integer")
        .add_column("form", "varchar(40)")
        .add_column("gone", "text")
        .execute()
        .await
        .unwrap();

    db.schema()
        .alter_table("patronus")
        .add_column_with("note", "text", |col| col.if_not_exists().default_to("none"))
        .alter_column("form", |ac| ac.set_data_type("text"))
        .alter_column("form", |ac| ac.set_default("Stag"))
        .alter_column("form", |ac| ac.set_not_null())
        .drop_column_with("gone", |col| col.if_exists())
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .rename_column("form", "shape")
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .alter_column("shape", |ac| ac.drop_default())
        .alter_column("shape", |ac| ac.drop_not_null())
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .add_primary_key_constraint("patronus_pkey", ["id"])
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .add_unique_constraint_with("patronus_wizard_unique", ["wizard_id"], |uc| uc.deferrable())
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .add_check_constraint("id_is_positive", kiseri::sql::raw("id > 0"))
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .add_foreign_key_constraint("patronus_wizard_fk", ["wizard_id"], "wizard", ["id"])
        .on_delete(OnModifyForeignAction::SetNull)
        .on_update(OnModifyForeignAction::Cascade)
        .deferrable()
        .initially_deferred()
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .rename_constraint("patronus_wizard_fk", "patronus_owner_fk")
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .drop_constraint("patronus_owner_fk")
        .if_exists()
        .cascade()
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .rename_to("charm")
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("charm")
        .set_schema(fixture.schema.as_str())
        .execute()
        .await
        .unwrap();

    db.insert_into("charm")
        .values([("id", 1.into()), ("wizard_id", 1.into()), ("shape", "Stag".into())])
        .execute()
        .await
        .unwrap();
    let row = db
        .select_from("charm")
        .select(["note", "shape"])
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<String>("note").unwrap(), "none");
    assert_eq!(row.get::<String>("shape").unwrap(), "Stag");
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn indexes_run_and_enforce_uniqueness() {
    let fixture = Fixture::new().await;
    let db = &fixture.db;
    db.schema()
        .create_index("wizard_name_index")
        .unique()
        .if_not_exists()
        .on("wizard")
        .using("btree")
        .columns(["first_name", "last_name desc"])
        .where_("age", ">", 0)
        .execute()
        .await
        .unwrap();
    db.schema()
        .create_index("wizard_lower_name_index")
        .on("wizard")
        .column_expr(kiseri::sql::raw("(lower(last_name))"))
        .execute()
        .await
        .unwrap();

    let duplicate = db
        .insert_into("wizard")
        .values([
            ("first_name", "Harry".into()),
            ("last_name", "Potter".into()),
            ("age", 17.into()),
        ])
        .execute()
        .await
        .unwrap_err();
    assert!(matches!(duplicate, Error::Database(e) if e.kind() == kiseri::DatabaseErrorKind::UniqueViolation));

    db.schema().drop_index("wizard_name_index").execute().await.unwrap();
    db.schema()
        .drop_index("wizard_lower_name_index")
        .if_exists()
        .cascade()
        .execute()
        .await
        .unwrap();
    db.schema()
        .drop_index("wizard_lower_name_index")
        .if_exists()
        .execute()
        .await
        .unwrap();
}
