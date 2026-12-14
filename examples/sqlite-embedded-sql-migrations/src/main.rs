//! Embedded SQL migrations: `kiseri::migrations!` reads the `migrations/` folder when the crate is
//! compiled, so the binary carries its migrations and needs no files at run time.
//!
//! Run it with `cargo run -p example-sqlite-embedded-sql-migrations`.

use kiseri::Kiseri;
use kiseri::migration::Migrator;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

    // Each `.sql` file in `migrations/` became `Migration::sql(name, include_str!(file))` at compile time.
    // Nothing below touches the file system: delete the folder after building and this still runs.
    let migrator = Migrator::new(&db, kiseri::migrations!("migrations"));

    let applied = migrator.migrate_to_latest().await?;
    println!("{} applied, batch {}", applied.len(), applied[0].batch);
    print_status(&migrator).await?;

    println!("wizards:");
    let wizards = db
        .select_from("wizard")
        .select(["first_name", "last_name", "wand"])
        .order_by("id")
        .execute()
        .await?;
    for row in wizards {
        let first_name: String = row.get("first_name")?;
        let last_name: String = row.get("last_name")?;
        let wand: Option<String> = row.get("wand")?;
        println!("  {first_name} {last_name}: {}", wand.as_deref().unwrap_or("no wand yet"));
    }

    // A rollback undoes the newest batch whole, running each `-- +kiseri-down` section in reverse order.
    let undone = migrator.rollback_batch().await?;
    println!("{} rolled back", undone.len());
    print_status(&migrator).await?;
    Ok(())
}

async fn print_status(migrator: &Migrator) -> kiseri::Result<()> {
    println!("status:");
    for status in migrator.status().await? {
        println!("  {} {:?}", status.name, status.state);
    }
    Ok(())
}
