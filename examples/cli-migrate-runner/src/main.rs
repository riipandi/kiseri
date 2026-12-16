//! A migrate binary of the kind a project writes to carry Rust migrations and seeds: it hands them
//! to Kiseri's own commands, so `kiseri migration:run` and `kiseri seed:run` can reach them through
//! `[migrations] runner`.
//! The CLI tests use it as that runner.

use std::process::ExitCode;

use kiseri::driver::BoxFuture;
use kiseri::migration::{Migration, Seed};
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

/// A seed that fails after its insert, to show the rollback of its own transaction.
fn fail_after_insert(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.insert_into("wizard")
            .values([("first_name", "Draco".into())])
            .execute()
            .await?;
        db.schema().drop_table("azkaban").execute().await
    })
}

fn sort_wizards(db: &QueryCreator) -> BoxFuture<'_, Result<()>> {
    Box::pin(async move {
        db.insert_into("wizard")
            .values([("first_name", "Hermione".into())])
            .execute()
            .await
            .map(drop)
    })
}

fn main() -> ExitCode {
    let mut migrations = vec![
        Migration::rust("00000001_create_wizard_table.rs", "wizard", create_wizard).down(drop_wizard),
        Migration::rust("00000002_create_house_table.rs", "house", create_house).down(drop_house),
    ];
    if std::env::var_os("KISERI_EXAMPLE_FAIL").is_some() {
        migrations.push(Migration::rust("00000003_escape_azkaban.rs", "azkaban", drop_azkaban));
    }
    let mut seeds = vec![
        Seed::sql("a_harry.sql", "insert into wizard (first_name) values ('Harry');\n"),
        Seed::rust("b_hermione.rs", sort_wizards),
    ];
    if std::env::var_os("KISERI_EXAMPLE_FAIL_SEED").is_some() {
        seeds.push(Seed::rust("c_draco.rs", fail_after_insert));
        seeds.push(Seed::sql(
            "d_never_runs.sql",
            "insert into wizard (first_name) values ('Neville');\n",
        ));
    }
    kiseri_cli::run(migrations, seeds)
}
