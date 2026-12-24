//! Compiles and runs every Rust snippet the video shows, and prints the real output as JSON.
//! `build-samples.mjs` cuts the snippets out of this file by their `// show:` markers.

use kiseri::sql::{self, AssertSqlSafe};
use kiseri::{Error, FromRow, Kiseri};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};
use serde_json::json;

fn compile(db: &Kiseri) -> kiseri::Result<(String, String)> {
    // show: query
    let query = db
        .select_from("wizard as w")
        .inner_join("house as h", "h.id", "w.house_id")
        .select(["w.first_name", "h.name as house"])
        .and_where("h.name", "=", "Gryffindor")
        .order_by("w.first_name")
        .compile()?;
    // end
    Ok((query.sql.to_string(), format!("{:?}", query.parameters)))
}

// show: struct
#[derive(Debug, FromRow)]
struct Wizard {
    id: i64,
    name: String,
}
// end

// Laid out to fit the window in the video.
#[rustfmt::skip]
async fn glue(db: &Kiseri) -> kiseri::Result<()> {
    db.schema().create_table("shop").add_column("name", "text").execute().await?;
    // show: concat
    let name = "Zonko's";
    let sql = format!(
        "select * from shop where name = '{name}'"
    );
    // end
    sql::raw(AssertSqlSafe(sql)).execute(db).await.map(|_| ())
}

// Laid out to fit the window in the video.
#[rustfmt::skip]
async fn adopt(db: &Kiseri) -> kiseri::Result<i64> {
    // show: transaction
    let id = db.transaction().execute(async |trx| {
        let wizard = trx.insert_into("wizard")
            .values([("name", "Harry Potter".into())])
            .returning("id")
            .execute_take_first_or_throw().await?;
        let id: i64 = wizard.get("id")?;
        trx.insert_into("owl")
            .values([("name", "Hedwig".into()), ("wizard_id", id.into())])
            .execute_result().await?;
        Ok::<_, Error>(id)
    })
    .await?;
    // end
    Ok(id)
}

async fn count(db: &Kiseri, table: &'static str) -> kiseri::Result<usize> {
    Ok(db.select_from(table).select_all().execute().await?.len())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let compiled = [
        ("postgres", Kiseri::new(kiseri_postgres::PostgresDialect::compile_only())),
        ("sqlite", Kiseri::new(SqliteDialect::compile_only())),
        ("mysql", Kiseri::new(kiseri_mysql::MysqlDialect::compile_only())),
        ("mariadb", Kiseri::new(kiseri_mysql::MariadbDialect::compile_only())),
        ("mssql", Kiseri::new(kiseri_mssql::MssqlDialect::compile_only())),
        ("duckdb", Kiseri::new(kiseri_duckdb::DuckdbDialect::compile_only())),
        ("clickhouse", Kiseri::new(kiseri_clickhouse::ClickhouseDialect::compile_only())),
    ];
    let mut sql = serde_json::Map::new();
    for (name, db) in &compiled {
        let (text, parameters) = compile(db)?;
        sql.insert((*name).into(), json!({ "sql": text, "parameters": parameters }));
    }

    // show: driver
    let driver = SqliteDriver::in_memory()?;
    let db = Kiseri::new(SqliteDialect::new(driver));
    // end
    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |col| col.primary_key())
        .add_column_with("name", "text", |col| col.not_null())
        .execute()
        .await?;
    db.schema()
        .create_table("owl")
        .add_column_with("name", "text", |col| col.not_null().unique())
        .add_column_with("wizard_id", "integer", |col| col.not_null())
        .execute()
        .await?;

    let glued = glue(&db).await.unwrap_err().to_string();
    adopt(&db).await?;
    let committed = [count(&db, "wizard").await?, count(&db, "owl").await?];
    // A second Hedwig breaks the unique constraint after the second wizard is already inserted.
    let error = adopt(&db).await.unwrap_err().to_string();
    let rolled_back = [count(&db, "wizard").await?, count(&db, "owl").await?];
    assert_eq!(committed, [1, 1]);
    assert_eq!(rolled_back, committed);

    // show: decode
    let wizards = db
        .select_from("wizard")
        .select(["id", "name"])
        .execute_as::<Wizard>()
        .await?;
    // end
    let first = &wizards[0];
    assert_eq!((first.id, first.name.as_str()), (1, "Harry Potter"));

    let report = json!({
        "sql": sql,
        "gluedError": glued,
        "rollbackError": error,
        "decoded": format!("{:?}", wizards[0]),
    });
    println!("{report:#}");
    Ok(())
}
