//! Embedded Rust migrations: `kiseri::migrations!` mounts each `.rs` file in `migrations/` as a module
//! and turns its `up` and `down` into migration functions. A `.sql` file in the same folder is
//! embedded alongside them.
//!
//! Run it with `cargo run -p example-sqlite-embedded-rust-migrations`.

use kiseri::Kiseri;
use kiseri::migration::Migrator;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));

    // The migrations are compiled into the binary: the Rust files as code, the SQL file as text. Nothing
    // below reads the `migrations/` folder at run time.
    let migrator = Migrator::new(&db, kiseri::migrations!("migrations")).on_migrated(|result| {
        println!("  ran {} ({:?})", result.name, result.direction);
    });

    println!("migrate to latest:");
    let applied = migrator.migrate_to_latest().await?;
    println!("{} applied, batch {}", applied.len(), applied[0].batch);

    println!("houses:");
    for row in db
        .select_from("house")
        .select(["name"])
        .order_by("id")
        .execute()
        .await?
    {
        let name: String = row.get("name")?;
        println!("  {name}");
    }
    println!("wizards: {}", db.select_from("wizard").select(["id"]).execute().await?.len());

    // Every migration here has a `down`, so the whole batch rolls back, newest first.
    println!("rollback batch:");
    let undone = migrator.rollback_batch().await?;
    println!("{} rolled back", undone.len());
    println!("tables left: {}", db.introspection().get_tables().await?.len());
    Ok(())
}
