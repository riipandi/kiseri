//! Typed table handles from `#[derive(Table)]`, run against a real database.

#![allow(missing_docs)]

use kiseri::table::Table;

use crate::Fixture;

#[derive(Debug, PartialEq, Table)]
struct Wizard {
    #[kiseri(generated)]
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

pub async fn typed_inserts_and_updates_through_the_structs(f: &Fixture) {
    let new_neville = || {
        f.db.insert_into(Wizard::TABLE).values(NewWizard {
            first_name: "Neville".into(),
            last_name: "Longbottom".into(),
            house_id: Some(1),
            year: Some(4),
        })
    };
    let neville = if f.profile.returning_insert {
        new_neville()
            .returning_all()
            .execute_take_first_or_throw_as::<Wizard>()
            .await
            .unwrap()
    } else {
        super::assert_refused(new_neville().returning_all().execute_as::<Wizard>().await);
        new_neville().execute_result().await.unwrap();
        f.db.select_from(Wizard::TABLE)
            .select_all()
            .and_where(Wizard::FIRST_NAME, "=", "Neville")
            .execute_take_first_or_throw_as::<Wizard>()
            .await
            .unwrap()
    };
    assert_eq!(
        (neville.first_name.as_str(), neville.house_id, neville.year),
        ("Neville", Some(1), Some(4))
    );

    let inserted =
        f.db.insert_into(Wizard::TABLE)
            .values(vec![
                NewWizard {
                    first_name: "Ginny".into(),
                    last_name: "Weasley".into(),
                    house_id: Some(1),
                    year: Some(3),
                },
                NewWizard {
                    first_name: "Cho".into(),
                    last_name: "Chang".into(),
                    house_id: Some(4),
                    year: None,
                },
            ])
            .execute_result()
            .await
            .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(2));

    // A patch writes only its `Some` fields: `year` goes to `null`, and the names stay.
    let updated =
        f.db.update_table(Wizard::TABLE)
            .set_from(WizardPatch {
                house_id: Some(Some(2)),
                year: Some(None),
                ..Default::default()
            })
            .and_where(Wizard::FIRST_NAME, "=", "Neville")
            .execute_result()
            .await
            .unwrap();
    assert_eq!(updated.num_updated_rows, f.profile.changed(1));
    let after =
        f.db.select_from(Wizard::TABLE)
            .select_all()
            .and_where(Wizard::ID, "=", neville.id)
            .execute_take_first_or_throw_as::<Wizard>()
            .await
            .unwrap();
    assert_eq!(
        (after.last_name.as_str(), after.house_id, after.year),
        ("Longbottom", Some(2), None)
    );

    // A patch with no `Some` field is an error before the database sees anything.
    let nothing =
        f.db.update_table(Wizard::TABLE)
            .set_from(WizardPatch::default())
            .and_where(Wizard::ID, "=", neville.id)
            .execute_result()
            .await;
    assert!(matches!(nothing, Err(kiseri::Error::EmptyUpdate { .. })));

    // A nullable foreign key joins its primary key through handles, with a string beside them.
    let joined =
        f.db.select_from(Wizard::TABLE)
            .inner_join(House::TABLE, Wizard::HOUSE_ID, House::ID)
            .select((Wizard::FIRST_NAME, House::NAME))
            .and_where(Wizard::FIRST_NAME, "=", "Neville")
            .and_where_ref(House::ID, "=", "wizard.house_id")
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(joined.get::<String>("name").unwrap(), "Slytherin");

    let deleted =
        f.db.delete_from(Wizard::TABLE)
            .and_where(Wizard::HOUSE_ID, "=", 4)
            .and_where(Wizard::FIRST_NAME, "=", "Cho")
            .execute_result()
            .await
            .unwrap();
    assert_eq!(deleted.num_deleted_rows, f.profile.changed(1));
    let cho =
        f.db.select_from(Wizard::TABLE)
            .select(Wizard::ID)
            .and_where(Wizard::FIRST_NAME, "=", "Cho")
            .execute()
            .await
            .unwrap();
    assert!(cho.is_empty());
}
