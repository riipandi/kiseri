//! The cases. Each runs against the seed in [`seed`](crate::seed) and holds on every driver; a
//! behavior that differs reads the fixture's [`Profile`](crate::Profile).

#![allow(missing_docs)]

use kiseri::{Error, Row};

use crate::Fixture;

fn names(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| row.get::<String>("first_name").unwrap())
        .collect()
}

pub async fn select_joins_filters_orders_and_limits(f: &Fixture) {
    let rows =
        f.db.select_from("wizard as w")
            .inner_join("house as h", "h.id", "w.house_id")
            .select(["w.first_name", "h.name as house"])
            .where_("h.name", "=", "Gryffindor")
            .where_("w.year", ">=", 5)
            .order_by("w.first_name")
            .limit(10)
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Harry", "Hermione"]);
    assert_eq!(rows[0].columns(), ["first_name", "house"]);
    assert_eq!(rows[0].get::<String>("house").unwrap(), "Gryffindor");
}

pub async fn select_orders_descending_and_pages(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select_all()
            .where_("house_id", "=", 1)
            .order_by(("first_name", "desc"))
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Hermione", "Harry", "Albus"]);

    let rows =
        f.db.select_from("wizard")
            .select(["wizard.first_name", "house.name as house_name"])
            .inner_join("house", "house.id", "wizard.house_id")
            .where_("house.name", "in", ["Gryffindor", "Ravenclaw"])
            .order_by("wizard.id")
            .limit(2)
            .offset(1)
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Hermione", "Luna"]);
    assert_eq!(rows[1].get::<String>("house_name").unwrap(), "Ravenclaw");
}

pub async fn select_groups_having_distinct_and_in_lists(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select(["house_id"])
            .group_by("house_id")
            .having("house_id", ">", 1)
            .order_by("house_id")
            .limit(10)
            .offset(1)
            .execute()
            .await
            .unwrap();
    let houses: Vec<i64> = rows.iter().map(|row| row.get::<i64>(0).unwrap()).collect();
    assert_eq!(houses, [3, 4]);

    let rows =
        f.db.select_from("wizard")
            .distinct()
            .select(["year"])
            .where_("first_name", "in", ["Harry", "Hermione", "Draco"])
            .order_by("year")
            .execute()
            .await
            .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<i32>("year").unwrap(), 5);
}

pub async fn a_null_condition_matches_null_rows(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select(["first_name"])
            .where_("year", "=", None::<i32>)
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Albus"]);
}

pub async fn take_first_variants(f: &Fixture) {
    let missing = || {
        f.db.select_from("wizard")
            .select_all()
            .where_("first_name", "=", "Voldemort")
    };
    assert!(missing().execute_take_first().await.unwrap().is_none());
    assert!(matches!(missing().execute_take_first_or_throw().await, Err(Error::NoResult)));
    let first =
        f.db.select_from("spell")
            .select_all()
            .order_by("name")
            .execute_take_first()
            .await
            .unwrap()
            .unwrap();
    assert_eq!(first.get::<String>("name").unwrap(), "Disarming Charm");
}

pub async fn insert_reports_its_counts(f: &Fixture) {
    let result =
        f.db.insert_into("wizard")
            .values([
                ("first_name", "Neville".into()),
                ("last_name", "Longbottom".into()),
                ("house_id", 1.into()),
                ("year", 5.into()),
            ])
            .execute_result()
            .await
            .unwrap();
    assert_eq!(result.insert_id, f.profile.reports_insert_id.then_some(7));
    assert_eq!(result.num_inserted_or_updated_rows, Some(1));

    let result =
        f.db.insert_into("spell")
            .values([
                [("name", "Stunning Spell".into()), ("incantation", "Stupefy".into())],
                [("name", "Summoning Charm".into()), ("incantation", "Accio".into())],
            ])
            .execute_result()
            .await
            .unwrap();
    assert_eq!(result.insert_id, f.profile.reports_insert_id.then_some(5));
    assert_eq!(result.num_inserted_or_updated_rows, Some(2));
}

pub async fn insert_with_returning_returns_rows(f: &Fixture) {
    let row =
        f.db.insert_into("house")
            .values([("name", "Durmstrang".into())])
            .returning(["id", "name"])
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(row.get::<i64>("id").unwrap(), 5);
    assert_eq!(row.get::<String>("name").unwrap(), "Durmstrang");
}

pub async fn update_and_delete_report_their_counts(f: &Fixture) {
    let updated =
        f.db.update_table("wizard")
            .set("year", 6)
            .where_("house_id", "=", 1)
            .execute_result()
            .await
            .unwrap();
    assert_eq!(updated.num_updated_rows, 3);

    let deleted =
        f.db.delete_from("wizard")
            .where_("house_id", "=", 1)
            .execute_result()
            .await
            .unwrap();
    assert_eq!(deleted.num_deleted_rows, 3);
    let none =
        f.db.delete_from("wizard")
            .where_("house_id", "=", 1)
            .execute_result()
            .await
            .unwrap();
    assert_eq!(none.num_deleted_rows, 0);
}

pub async fn update_and_delete_with_returning_return_rows(f: &Fixture) {
    let rows =
        f.db.update_table("wizard")
            .set("year", 7)
            .where_("first_name", "=", "Luna")
            .returning(["first_name", "year"])
            .execute()
            .await
            .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<i32>("year").unwrap(), 7);

    let gone =
        f.db.delete_from("wizard")
            .where_("first_name", "=", "Cedric")
            .returning("first_name")
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&gone), ["Cedric"]);
    let none =
        f.db.delete_from("wizard")
            .where_("first_name", "=", "Cedric")
            .returning("first_name")
            .execute()
            .await
            .unwrap();
    assert!(none.is_empty());
}
