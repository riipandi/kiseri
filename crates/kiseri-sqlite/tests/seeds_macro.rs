//! `kiseri::seeds!` over a folder with two SQL and two Rust seeds, run on an in-memory SQLite
//! database.

#![cfg(feature = "driver")]

mod common;

use kiseri::Kiseri;
use kiseri::migration::Seed;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

use common::block_on;

fn database() -> Kiseri {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory().unwrap()));
    block_on(async {
        db.schema()
            .create_table("house")
            .add_column_with("id", "integer", |column| column.primary_key())
            .add_column_with("name", "text", |column| column.not_null())
            .execute()
            .await?;
        db.schema()
            .create_table("wizard")
            .add_column_with("id", "integer", |column| column.primary_key())
            .add_column_with("first_name", "text", |column| column.not_null())
            .add_column("house_id", "integer")
            .execute()
            .await
    })
    .unwrap();
    db
}

fn names(table: &str, column: &str, db: &Kiseri) -> Vec<String> {
    block_on(db.select_from(table).select([column]).order_by("id").execute())
        .unwrap()
        .iter()
        .map(|row| row.get::<String>(column).unwrap())
        .collect()
}

#[test]
fn the_folder_becomes_seeds_in_file_name_order() {
    let seeds = kiseri::seeds!("tests/seeds");
    let files: Vec<_> = seeds.iter().map(Seed::file).collect();
    assert_eq!(files, ["a_houses.sql", "b_wizards.rs", "c_fails.rs", "d_never_runs.sql"]);
    assert!(seeds.iter().all(|seed| seed.validate().is_ok()));
}

#[test]
fn sql_and_rust_seeds_run_in_order() {
    let db = database();
    for seed in kiseri::seeds!("tests/seeds").iter().take(2) {
        block_on(seed.run(&db)).unwrap();
    }
    assert_eq!(names("house", "name", &db), ["Gryffindor", "Ravenclaw"]);
    assert_eq!(names("wizard", "first_name", &db), ["Harry", "Luna"]);
}

#[test]
fn a_failing_rust_seed_rolls_back_and_the_seeds_before_it_stay() {
    let db = database();
    let seeds = kiseri::seeds!("tests/seeds");
    let mut failed = None;
    for seed in &seeds {
        if let Err(error) = block_on(seed.run(&db)) {
            failed = Some((seed.name().to_owned(), error));
            break;
        }
    }
    let (name, error) = failed.expect("the third seed fails");
    assert_eq!(name, "c_fails");
    assert!(matches!(error, kiseri::Error::Database(_)), "{error}");
    // Draco was inserted before the failure and rolled back with it; the seeds before it stay.
    assert_eq!(names("wizard", "first_name", &db), ["Harry", "Luna"]);
    // The seed after the failure never ran.
    assert_eq!(names("house", "name", &db), ["Gryffindor", "Ravenclaw"]);
}

#[test]
fn a_sql_seed_that_fails_rolls_back_all_of_its_statements() {
    let db = database();
    let seed = Seed::sql(
        "bad_houses.sql",
        "insert into house (name) values ('Slytherin');\ninsert into house (name, nope) values ('Gryffindor', 1);\n",
    );
    assert!(block_on(seed.run(&db)).is_err());
    assert!(names("house", "name", &db).is_empty());
}
