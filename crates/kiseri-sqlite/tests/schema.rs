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

fn memory() -> Kiseri {
    Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory().unwrap()))
}

fn table_names(db: &Kiseri) -> Vec<String> {
    block_on(
        db.select_from("sqlite_master")
            .select("name")
            .where_("type", "=", "table")
            .order_by("name")
            .execute(),
    )
    .unwrap()
    .iter()
    .map(|row| row.get::<String>("name").unwrap())
    .collect()
}

#[test]
fn create_table_runs_with_columns_defaults_and_constraints() {
    let db = memory();
    block_on(
        db.schema()
            .create_table("house")
            .add_column_with("id", "integer", |col| col.primary_key().auto_increment().not_null())
            .add_column_with("name", "text", |col| col.not_null().unique())
            .add_column_with("founder", "text", |col| col.default_to("Godric 'Gryffindor'"))
            .execute(),
    )
    .unwrap();
    block_on(
        db.schema()
            .create_table("wizard")
            .add_column_with("id", "integer", |col| col.primary_key())
            .add_column("first_name", "text")
            .add_column("year", "integer")
            .add_column_with("house_id", "integer", |col| {
                col.references("house.id")
                    .on_delete(kiseri::operation_node::OnModifyForeignAction::Cascade)
            })
            .add_check_constraint("year_is_positive", kiseri::sql::raw("year > 0"))
            .add_unique_constraint("wizard_name_unique", ["first_name"])
            .execute(),
    )
    .unwrap();
    assert_eq!(table_names(&db), ["house", "sqlite_sequence", "wizard"]);

    block_on(
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .execute(),
    )
    .unwrap();
    let rows = block_on(db.select_from("house").select(["name", "founder"]).execute()).unwrap();
    assert_eq!(rows[0].get::<String>("founder").unwrap(), "Godric 'Gryffindor'");

    let error = block_on(
        db.insert_into("wizard")
            .values([("first_name", "Peter".into()), ("year", (-1).into())])
            .execute(),
    )
    .unwrap_err();
    assert!(matches!(error, kiseri::Error::Database(e) if e.kind() == kiseri::DatabaseErrorKind::CheckViolation));
}

#[test]
fn create_table_as_and_drop_table_run() {
    let db = memory();
    block_on(db.schema().create_table("house").add_column("name", "text").execute()).unwrap();
    block_on(db.insert_into("house").values([("name", "Slytherin".into())]).execute()).unwrap();
    block_on(
        db.schema()
            .create_table("snake_house")
            .as_(db.select_from("house").select("name").where_("name", "=", "Slytherin"))
            .execute(),
    )
    .unwrap();
    let rows = block_on(db.select_from("snake_house").select("name").execute()).unwrap();
    assert_eq!(rows.len(), 1);

    block_on(db.schema().drop_table("snake_house").if_exists().execute()).unwrap();
    block_on(db.schema().drop_table("snake_house").if_exists().execute()).unwrap();
    assert_eq!(table_names(&db), ["house"]);
    assert!(block_on(db.schema().drop_table("snake_house").execute()).is_err());
}

#[test]
fn alter_table_runs_what_sqlite_supports() {
    let db = memory();
    block_on(
        db.schema()
            .create_table("wizard")
            .add_column("first_name", "text")
            .add_column("wand", "text")
            .execute(),
    )
    .unwrap();
    block_on(
        db.schema()
            .alter_table("wizard")
            .add_column_with("patronus", "text", |col| col.default_to("Stag"))
            .execute(),
    )
    .unwrap();
    block_on(
        db.schema()
            .alter_table("wizard")
            .rename_column("first_name", "given_name")
            .execute(),
    )
    .unwrap();
    block_on(db.schema().alter_table("wizard").drop_column("wand").execute()).unwrap();
    block_on(db.schema().alter_table("wizard").rename_to("witch").execute()).unwrap();
    block_on(
        db.insert_into("witch")
            .values([("given_name", "Hermione".into())])
            .execute(),
    )
    .unwrap();
    let rows = block_on(db.select_from("witch").select(["given_name", "patronus"]).execute()).unwrap();
    assert_eq!(rows[0].get::<String>("patronus").unwrap(), "Stag");
    assert_eq!(table_names(&db), ["witch"]);
}

#[test]
fn indexes_run_and_enforce_uniqueness() {
    let db = memory();
    block_on(
        db.schema()
            .create_table("wizard")
            .add_column("first_name", "text")
            .add_column("last_name", "text")
            .add_column("year", "integer")
            .execute(),
    )
    .unwrap();
    block_on(
        db.schema()
            .create_index("wizard_name_index")
            .unique()
            .if_not_exists()
            .on("wizard")
            .columns(["first_name", "last_name desc"])
            .where_("year", ">", 0)
            .execute(),
    )
    .unwrap();
    block_on(
        db.schema()
            .create_index("wizard_lower_name_index")
            .on("wizard")
            .column_expr(kiseri::sql::raw("(lower(last_name))"))
            .execute(),
    )
    .unwrap();
    let rows = block_on(
        db.select_from("sqlite_master")
            .select("name")
            .where_("type", "=", "index")
            .order_by("name")
            .execute(),
    )
    .unwrap();
    assert_eq!(rows.len(), 2);

    let insert = || {
        block_on(
            db.insert_into("wizard")
                .values([
                    ("first_name", "Harry".into()),
                    ("last_name", "Potter".into()),
                    ("year", 5.into()),
                ])
                .execute(),
        )
    };
    insert().unwrap();
    assert!(matches!(
        insert().unwrap_err(),
        kiseri::Error::Database(e) if e.kind() == kiseri::DatabaseErrorKind::UniqueViolation
    ));

    block_on(db.schema().drop_index("wizard_name_index").execute()).unwrap();
    insert().unwrap();
    block_on(db.schema().drop_index("wizard_name_index").if_exists().execute()).unwrap();
}

#[test]
fn schema_runs_inside_a_transaction() {
    let db = memory();
    block_on(db.transaction(async |trx| {
        trx.schema()
            .create_table("spell")
            .add_column("name", "text")
            .execute()
            .await
    }))
    .unwrap();
    assert_eq!(table_names(&db), ["spell"]);
}
