//! Migrations: SQL files read from a folder plus one written inline, applied by the `Migrator` in a
//! batch, inspected with `status`, and rolled back.
//!
//! Run it with `cargo run -p example-sqlite-migrations`.

use kiseri::Kiseri;
use kiseri::migration::{Migration, Migrator, read_sql_dir};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

    // `read_sql_dir` reads the folder when the program runs. The path is anchored to this example crate so
    // the example works from any directory.
    let mut migrations = read_sql_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))?;
    // A migration needs no file: the name carries the version (`3`) and the text the `-- +kiseri-up` and `-- +kiseri-down` sections.
    migrations.push(Migration::sql(
        "00000003_add_wand_column.sql",
        "-- +kiseri-up\nalter table wizard add column wand text;\n\n-- +kiseri-down\nalter table wizard drop column wand;\n",
    ));

    let migrator = Migrator::new(&db, migrations).on_migrated(|result| {
        println!(
            "  ran {} ({:?}) in {} ms",
            result.name,
            result.direction,
            result.duration.as_millis()
        )
    });

    println!("before:");
    for status in migrator.status().await? {
        println!("  {} {:?}", status.name, status.state);
    }

    // Everything pending runs in one transaction per migration and shares one batch number.
    println!("migrate to latest:");
    let applied = migrator.migrate_to_latest().await?;
    println!("{} applied, batch {}", applied.len(), applied[0].batch);

    // The migrated schema is there, and so are the rows the first migration inserted.
    let houses = db
        .select_from("house")
        .select(["name"])
        .order_by("id")
        .execute()
        .await?;
    println!("houses: {}", houses.len());
    for table in db.introspection().get_tables().await? {
        let columns: Vec<_> = table.columns.iter().map(|column| column.name.as_str()).collect();
        println!("table {} {columns:?}", table.name);
    }

    // Running again finds nothing to do.
    println!("again: {} applied", migrator.migrate_to_latest().await?.len());

    // A rollback undoes the newest batch whole, running each `-- +kiseri-down` in reverse order.
    println!("rollback batch:");
    let undone = migrator.rollback_batch().await?;
    println!("{} rolled back", undone.len());
    for status in migrator.status().await? {
        println!("  {} {:?}", status.name, status.state);
    }

    // `migrate_up` applies one migration as a batch of its own.
    println!("migrate up:");
    migrator.migrate_up().await?;
    println!("{} tables", db.introspection().get_tables().await?.len());
    Ok(())
}
