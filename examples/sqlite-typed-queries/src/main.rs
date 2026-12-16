//! Typed queries with `#[derive(Table)]`: table and column handles in place of strings, a filter that
//! checks the value's type, joins over handles, and inserts and updates through generated structs.
//!
//! Run it with `cargo run -p example-sqlite-typed-queries`.

use kiseri::Kiseri;
use kiseri::table::Table;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

/// One struct per table. The derive writes `House::TABLE`, one handle per field (`House::NAME`), `FromRow`,
/// and the `NewHouse` and `HousePatch` structs.
#[derive(Debug, Table)]
struct House {
    // The database fills `id` in, so `NewHouse` has no such field.
    #[kiseri(generated)]
    id: i64,
    name: String,
    founder: Option<String>,
}

#[derive(Debug, Table)]
struct Wizard {
    #[kiseri(generated)]
    id: i64,
    first_name: String,
    last_name: String,
    // A nullable foreign key: `Some(1)` or `None`.
    house_id: Option<i64>,
    // The column has a default, so `NewWizard::year` is an `Option` and `None` leaves it to the database.
    #[kiseri(db_default)]
    year: i64,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> kiseri::Result<()> {
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
    db.schema()
        .create_table("house")
        .add_column_with("id", "integer", |column| column.primary_key().auto_increment())
        .add_column_with("name", "text", |column| column.not_null())
        .add_column("founder", "text")
        .execute()
        .await?;
    db.schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |column| column.primary_key().auto_increment())
        .add_column_with("first_name", "text", |column| column.not_null())
        .add_column_with("last_name", "text", |column| column.not_null())
        .add_column("house_id", "integer")
        .add_column_with("year", "integer", |column| column.not_null().default_to(1))
        .execute()
        .await?;

    // Insert through the structs: a `Vec` of rows, or one row.
    db.insert_into(House::TABLE)
        .values(vec![
            NewHouse {
                name: "Gryffindor".into(),
                founder: Some("Godric Gryffindor".into()),
            },
            NewHouse {
                name: "Slytherin".into(),
                founder: Some("Salazar Slytherin".into()),
            },
        ])
        .execute()
        .await?;
    // SQLite cannot write `default` in a row of several, so a `db_default` field is `Some` here.
    db.insert_into(Wizard::TABLE)
        .values(vec![
            NewWizard {
                first_name: "Harry".into(),
                last_name: "Potter".into(),
                house_id: Some(1),
                year: Some(5),
            },
            NewWizard {
                first_name: "Draco".into(),
                last_name: "Malfoy".into(),
                house_id: Some(2),
                year: Some(5),
            },
        ])
        .execute()
        .await?;
    // `year: None` writes nothing for the column, and the column's default (1) fills it.
    db.insert_into(Wizard::TABLE)
        .values(NewWizard {
            first_name: "Hermione".into(),
            last_name: "Granger".into(),
            house_id: Some(1),
            year: None,
        })
        .execute()
        .await?;

    // A handle is `"wizard"."year"` in the SQL. The value must fit the column's type: `Wizard::YEAR` is an
    // `i64`, so `5` is fine and `"five"` does not compile.
    let seniors = db
        .select_from(Wizard::TABLE)
        .select_all()
        .and_where(Wizard::YEAR, ">=", 5)
        .order_by(Wizard::FIRST_NAME)
        .execute_as::<Wizard>()
        .await?;
    for wizard in &seniors {
        println!(
            "#{} {} {}: year {}, house {:?}",
            wizard.id, wizard.first_name, wizard.last_name, wizard.year, wizard.house_id
        );
    }

    // The derive also implements `FromRow`, so a house reads into its struct.
    let houses = db
        .select_from(House::TABLE)
        .select_all()
        .order_by(House::ID)
        .execute_as::<House>()
        .await?;
    for house in &houses {
        println!("house {}: {} (founder {:?})", house.id, house.name, house.founder);
    }

    // Handles join by their types too: the nullable `house_id` meets the `id` it points at.
    let rows = db
        .select_from(Wizard::TABLE)
        .inner_join(House::TABLE, Wizard::HOUSE_ID, House::ID)
        .select((Wizard::FIRST_NAME, House::NAME))
        .order_by(Wizard::FIRST_NAME)
        .execute()
        .await?;
    for row in &rows {
        println!("{} is in {}", row.get::<String>("first_name")?, row.get::<String>("name")?);
    }

    let hermione = db
        .select_from(Wizard::TABLE)
        .select_all()
        .and_where(Wizard::FIRST_NAME, "=", "Hermione")
        .execute_take_first_or_throw_as::<Wizard>()
        .await?;
    println!("Hermione's year came from the column default: {}", hermione.year);

    // A patch writes the `Some` fields and leaves the rest as they are.
    db.update_table(Wizard::TABLE)
        .set_from(WizardPatch {
            year: Some(6),
            ..Default::default()
        })
        .and_where(Wizard::LAST_NAME, "=", "Potter")
        .execute()
        .await?;
    let harry = db
        .select_from(Wizard::TABLE)
        .select_all()
        .and_where(Wizard::LAST_NAME, "=", "Potter")
        .execute_take_first_or_throw_as::<Wizard>()
        .await?;
    println!("{} is now in year {}", harry.first_name, harry.year);

    // The same column as a string still works, and takes any value, so the typed layer is opt-in.
    let slytherin = db
        .select_from("wizard")
        .select_all()
        .and_where("house_id", "=", 2)
        .execute_as::<Wizard>()
        .await?;
    println!("{} wizard in Slytherin", slytherin.len());

    println!("{:?}", Wizard::column_names());
    Ok(())
}
