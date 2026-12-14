//! A migrate binary of the kind a project writes to carry Rust migrations: it hands them to
//! Kiseri's own commands, so `kiseri migration:run` can reach them through `[migrations] runner`.
//! The CLI tests use it as that runner.

use std::process::ExitCode;

use kiseri::driver::BoxFuture;
use kiseri::migration::Migration;
use kiseri::{QueryCreator, Result};

fn create_wizard(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("wizard")
            .add_column("id", "integer")
            .add_column("first_name", "text")
            .execute()
            .await
    })
}

fn drop_wizard(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move { db.schema().drop_table("wizard").execute().await })
}

fn create_house(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.schema()
            .create_table("house")
            .add_column("id", "integer")
            .execute()
            .await
    })
}

fn drop_house(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move { db.schema().drop_table("house").execute().await })
}

/// Fails: the table was never created.
fn drop_azkaban(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move { db.schema().drop_table("azkaban").execute().await })
}

fn main() -> ExitCode {
    let mut migrations = vec![
        Migration::rust("000001_create_wizard_table.rs", "wizard", create_wizard).down(drop_wizard),
        Migration::rust("000002_create_house_table.rs", "house", create_house).down(drop_house),
    ];
    if std::env::var_os("KISERI_EXAMPLE_FAIL").is_some() {
        migrations.push(Migration::rust("000003_escape_azkaban.rs", "azkaban", drop_azkaban));
    }
    kiseri_cli::run(migrations)
}
