//! Typed table handles from `#[derive(Table)]`, run against a real database.

#![allow(missing_docs)]

use kiseri::table::Table;

use crate::Fixture;

#[derive(Debug, PartialEq, Table)]
struct Wizard {
    id: i64,
    first_name: String,
    last_name: String,
    house_id: Option<i64>,
    year: Option<i32>,
}

#[derive(Debug, PartialEq, Table)]
struct House {
    id: i64,
    name: String,
    founder: Option<String>,
}

pub async fn typed_handles_select_filter_and_decode(f: &Fixture) {
    // A handle writes `"wizard"."first_name"`, so the same query runs on a join, too.
    let wizards =
        f.db.select_from(Wizard::TABLE)
            .select_all()
            .and_where(Wizard::HOUSE_ID, "=", 1)
            .and_where(Wizard::YEAR, ">=", 5)
            .order_by(Wizard::FIRST_NAME)
            .execute_as::<Wizard>()
            .await
            .unwrap();
    let names: Vec<&str> = wizards.iter().map(|wizard| wizard.first_name.as_str()).collect();
    assert_eq!(names, ["Harry", "Hermione"]);
    assert_eq!(wizards[0].last_name, "Potter");
    assert_eq!(wizards[0].house_id, Some(1));

    let houses =
        f.db.select_from(House::TABLE)
            .select((House::ID, House::NAME))
            .and_where(House::NAME, "in", ["Ravenclaw", "Hufflepuff"])
            .order_by(House::ID)
            .execute()
            .await
            .unwrap();
    let names: Vec<String> = houses.iter().map(|row| row.get("name").unwrap()).collect();
    assert_eq!(names, ["Hufflepuff", "Ravenclaw"]);

    let joined =
        f.db.select_from(Wizard::TABLE)
            .inner_join("house", "wizard.house_id", "house.id")
            .select((Wizard::FIRST_NAME, House::NAME))
            .and_where(House::FOUNDER, "like", "Godric%")
            .and_where(Wizard::LAST_NAME, "=", "Dumbledore")
            .execute()
            .await
            .unwrap();
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].get::<String>("name").unwrap(), "Gryffindor");

    let nobody =
        f.db.select_from(Wizard::TABLE)
            .select_all()
            .and_where(Wizard::HOUSE_ID, "is", None::<i64>)
            .execute_take_first_as::<Wizard>()
            .await
            .unwrap();
    assert_eq!(nobody, None);
    assert_eq!(Wizard::column_names(), ["id", "first_name", "last_name", "house_id", "year"]);
}
