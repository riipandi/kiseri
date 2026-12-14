//! Raw SQL when the builder has no method for it, and which helper to pick: `sql::raw` for text
//! you wrote, `AssertSqlSafe` for text you built, a plain bound value for anything that comes from
//! outside, and `sql::id` for an identifier that does.
//!
//! Run it with `cargo run -p kiseri-sqlite --example 07_raw_sql`.

use kiseri::dialect::sqlite::SqliteDialect;
use kiseri::sql::{self, AssertSqlSafe};
use kiseri::{Kiseri, Row};
use kiseri_sqlite::SqliteDriver;

fn names(rows: &[Row]) -> kiseri::Result<Vec<String>> {
    rows.iter().map(|row| row.get("name")).collect()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("spell")
        .add_column_with("id", "integer", |column| column.primary_key())
        .add_column_with("name", "text", |column| column.not_null())
        .add_column("incantation", "text")
        .execute()
        .await?;
    db.insert_into("spell")
        .values([
            [
                ("name", "Patronus Charm".into()),
                ("incantation", "Expecto Patronum".into()),
            ],
            [
                ("name", "Disarming Charm".into()),
                ("incantation", "Expelliarmus".into()),
            ],
            [
                ("name", "Levitation Charm".into()),
                ("incantation", "Wingardium Leviosa".into()),
            ],
        ])
        .execute()
        .await?;

    // `sql::raw` takes a string literal and writes it as is. A `String` does not compile, so a
    // runtime value cannot reach the SQL by accident.
    let rows = db
        .select_from("spell")
        .select(["name"])
        .where_(sql::raw("length(incantation)"), ">", 12)
        .order_by(sql::raw("length(name)"))
        .execute()
        .await?;
    println!("long incantations, shortest name first: {:?}", names(&rows)?);

    // Text you assemble in code needs `AssertSqlSafe`: your statement that it holds no user input.
    // Here the column name is fixed by the program, not read from a request.
    let column = String::from("incantation");
    let query = db
        .select_from("spell")
        .select(["name"])
        .order_by(sql::raw(AssertSqlSafe(format!("lower({column})"))));
    println!("{}", query.compile()?.sql);
    println!("by incantation: {:?}", names(&query.execute().await?)?);

    // Input from a user is never raw SQL. A value given to `where_` is bound as a parameter, so
    // this hostile string is only ever compared as text. `sql::val` does the same inside an expression.
    let input = "x'; drop table spell; --";
    let query = db.select_from("spell").select(["name"]).where_("name", "=", input);
    let compiled = query.compile()?;
    println!("{} with {:?}", compiled.sql, compiled.parameters);
    println!("matches: {}", query.execute().await?.len());

    // An identifier that comes from outside is quoted with `sql::id`, never pasted in: a name with
    // a quote or a semicolon in it stays one identifier.
    let sort_column = String::from("name");
    let rows = db
        .select_from("spell")
        .select(["name"])
        .order_by((sql::id(sort_column.as_str()), "desc"))
        .execute()
        .await?;
    println!("quoted identifier, descending: {:?}", names(&rows)?);
    Ok(())
}
