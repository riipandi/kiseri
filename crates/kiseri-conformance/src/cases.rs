//! The cases. Each runs against the seed in [`seed`](crate::seed) and holds on every driver; a
//! behavior that differs reads the fixture's [`Profile`](crate::Profile).

#![allow(missing_docs)]

use kiseri::plugin::{CamelCase, DeduplicateJoins};
use kiseri::sql;
use kiseri::{DatabaseErrorKind, Error, FromRow, Kiseri, Row, Value};

use crate::Fixture;

mod introspect;
mod migration;
mod schema;
mod stream;
mod transaction;
mod typed;

pub use introspect::*;
pub use migration::*;
pub use schema::*;
pub use stream::*;
pub use transaction::*;
pub use typed::*;

/// The tables the seed makes; a case that lists tables leaves them out.
const SEED_TABLES: [&str; 4] = ["artifact", "house", "spell", "wizard"];
/// The lock table of a dialect that locks migrators with a row; the other dialects have none.
const LOCK_TABLE: &str = "kiseri_migration_lock";

/// Asserts that the compiler refused a clause the profile says the dialect cannot run, before the
/// statement reached the database.
pub(crate) fn assert_refused<T: std::fmt::Debug>(result: kiseri::Result<T>) {
    assert!(
        matches!(result, Err(Error::UnsupportedClause { .. })),
        "expected a refused clause, found {result:?}"
    );
}

/// Whether the database has no transactions, once both ways to start one were refused before the
/// closure ran.
async fn refuses_transactions(f: &Fixture) -> bool {
    if f.profile.transactions {
        return false;
    }
    let result =
        f.db.transaction()
            .execute(async |_| -> kiseri::Result<()> { panic!("the closure ran without a transaction") })
            .await;
    assert_refused(result);
    assert_refused(f.db.start_transaction().execute().await.map(drop));
    true
}

/// The tables and views of the case's own schema, as the introspector reports them.
async fn tables_of(
    f: &Fixture,
    options: kiseri::introspection::DatabaseMetadataOptions,
) -> Vec<kiseri::introspection::TableMetadata> {
    f.db.introspection()
        .get_tables_with(options)
        .await
        .unwrap()
        .into_iter()
        .filter(|table| table.schema == f.schema)
        .collect()
}

/// The sorted names of the tables and views the case made, the migration table included and the lock
/// table left out.
async fn table_names(f: &Fixture) -> Vec<String> {
    let options = kiseri::introspection::DatabaseMetadataOptions {
        with_internal_tables: true,
        ..Default::default()
    };
    let mut names: Vec<String> = tables_of(f, options)
        .await
        .into_iter()
        .map(|table| table.name)
        .filter(|name| !SEED_TABLES.contains(&name.as_str()) && name != LOCK_TABLE)
        .collect();
    names.sort();
    names
}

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
            .and_where("h.name", "=", "Gryffindor")
            .and_where("w.year", ">=", 5)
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
            .and_where("house_id", "=", 1)
            .order_by(("first_name", "desc"))
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Hermione", "Harry", "Albus"]);

    let rows =
        f.db.select_from("wizard")
            .select(["wizard.first_name", "house.name as house_name"])
            .inner_join("house", "house.id", "wizard.house_id")
            .and_where("house.name", "in", ["Gryffindor", "Ravenclaw"])
            .order_by("wizard.id")
            .limit(2)
            .offset(1)
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Hermione", "Luna"]);
    assert_eq!(rows[1].get::<String>("house_name").unwrap(), "Ravenclaw");
}

pub async fn recursive_and_materialized_ctes_run(f: &Fixture) {
    let rows =
        f.db.with_recursive(
            "counting(n)",
            // Cast, so the anchor has the type of `n + 1` (SQL Server binds the 1 as a bigint).
            f.db.select_no_from(|eb| [eb.cast(eb.lit(1), sql::raw(f.profile.cast_integer)).as_("n")])
                .union_all(
                    f.db.select_from("counting")
                        .select_expr(|eb| [eb.cmp("n", "+", 1).as_("n")])
                        // With its table: ClickHouse reads a bare `n` as the alias above.
                        .and_where("counting.n", "<", 5),
                ),
        )
        .select_from("counting")
        .select("n")
        .order_by(("n", "desc"))
        .execute()
        .await
        .unwrap();
    let counted: Vec<i64> = rows.iter().map(|row| row.get("n").unwrap()).collect();
    assert_eq!(counted, [5, 4, 3, 2, 1]);

    let others = || {
        f.db.select_from("wizard")
            .select(["id", "first_name"])
            .and_where("house_id", "!=", 1)
    };
    let query = |not_materialized: bool| {
        let with = f.db.with_materialized(
            "gryffindors",
            f.db.select_from("wizard")
                .select(["id", "first_name"])
                .and_where("house_id", "=", 1),
        );
        let with = if not_materialized {
            with.with_not_materialized("others", others())
        } else {
            with.with("others", others())
        };
        with.select_from("gryffindors")
            .select("first_name")
            .union(f.db.select_from("others").select("first_name").and_where("id", "<", 4))
            .order_by("first_name")
    };
    if !f.profile.materialized_ctes {
        assert_refused(query(true).execute().await);
        return;
    }
    if !f.profile.not_materialized_ctes {
        let result = query(true).execute().await;
        assert!(matches!(result, Err(Error::Database(_))), "{result:?}");
    }
    let rows = query(f.profile.not_materialized_ctes).execute().await.unwrap();
    let names: Vec<String> = rows.iter().map(|row| row.get("first_name").unwrap()).collect();
    assert_eq!(names, ["Albus", "Draco", "Harry", "Hermione"]);
}

pub async fn set_operations_combine_ordered_and_limited_queries(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select("first_name as name")
            .and_where("house_id", "=", 1)
            .union(f.db.select_from("house").select("name"))
            .order_by(("name", "asc"))
            .limit(4)
            .offset(1)
            .execute()
            .await
            .unwrap();
    let names: Vec<String> = rows.iter().map(|row| row.get("name").unwrap()).collect();
    assert_eq!(names, ["Gryffindor", "Harry", "Hermione", "Hufflepuff"]);

    let ids = |rows: Vec<Row>| rows.iter().map(|row| row.get::<i64>("id").unwrap()).collect::<Vec<_>>();
    let rows =
        f.db.select_from("house")
            .select("id")
            .except(
                f.db.select_from("wizard")
                    .select("house_id as id")
                    .and_where("year", ">", 5),
            )
            .order_by("id")
            .execute()
            .await
            .unwrap();
    assert_eq!(ids(rows), [1, 2, 4]);

    let rows =
        f.db.select_from("wizard")
            .select("house_id as id")
            .intersect(f.db.select_from("house").select("id").and_where("id", ">", 2))
            .union_all(f.db.select_from("house").select("id").and_where("id", "=", 1))
            .order_by(("id", "desc"))
            .execute()
            .await
            .unwrap();
    assert_eq!(ids(rows), [4, 3, 1]);
}

pub async fn insert_from_a_select_copies_rows(f: &Fixture) {
    let gryffindors = || {
        f.db.select_from("wizard")
            .select(["first_name", "year"])
            .and_where("house_id", "=", 1)
    };
    let result = if f.profile.with_before_insert {
        f.db.with("gryffindors", gryffindors())
            .insert_into("artifact")
            .columns(["label", "count"])
            .expression(f.db.select_from("gryffindors").select(["first_name", "year"]))
            .execute_result()
            .await
            .unwrap()
    } else {
        assert_refused(
            f.db.with("gryffindors", gryffindors())
                .insert_into("artifact")
                .columns(["label", "count"])
                .expression(f.db.select_from("gryffindors").select(["first_name", "year"]))
                .execute_result()
                .await,
        );
        f.db.insert_into("artifact")
            .columns(["label", "count"])
            .expression(gryffindors())
            .execute_result()
            .await
            .unwrap()
    };
    assert_eq!(result.num_inserted_or_updated_rows, Some(3));

    let spells =
        || {
            f.db.insert_into("artifact").columns("label").expression(
                f.db.select_from("spell")
                    .select("name")
                    .and_where("incantation", "!=", None::<String>),
            )
        };
    if f.profile.returning_insert {
        assert_eq!(spells().returning("label").execute().await.unwrap().len(), 2);
    } else {
        assert_refused(spells().returning("label").execute().await);
        assert_eq!(spells().execute_result().await.unwrap().num_inserted_or_updated_rows, Some(2));
    }

    let rows =
        f.db.select_from("artifact")
            .select(["label", "count"])
            .and_where("count", "!=", None::<i64>)
            .order_by("label")
            .execute()
            .await
            .unwrap();
    let copied: Vec<(String, Option<i64>)> = rows
        .iter()
        .map(|row| (row.get("label").unwrap(), row.get("count").unwrap()))
        .collect();
    assert_eq!(copied, [("Harry".to_owned(), Some(5)), ("Hermione".to_owned(), Some(5))]);
}

pub async fn upserts_insert_update_or_skip(f: &Fixture) {
    if !f.profile.on_conflict {
        return if f.profile.duplicate_key_upserts {
            upserts_by_duplicate_key(f).await
        } else {
            upserts_are_refused(f).await
        };
    }
    let founder = |name: &'static str| {
        let db = f.db.clone();
        async move {
            db.select_from("house")
                .select("founder")
                .and_where("name", "=", name)
                .execute_take_first()
                .await
                .unwrap()
                .map(|row| row.get::<Option<String>>("founder").unwrap())
        }
    };

    // A conflict updates from the row that was not inserted.
    f.db.insert_into("house")
        .values([("name", "Gryffindor".into()), ("founder", "Godric".into())])
        .on_conflict(|oc| {
            oc.column("name")
                .do_update_set()
                .set_expr("founder", |eb| eb.ref_("excluded.founder"))
        })
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Gryffindor").await, Some(Some("Godric".to_owned())));

    // The update's own condition can keep the row as it is.
    f.db.insert_into("house")
        .values([("name", "Gryffindor".into()), ("founder", "Salazar".into())])
        .on_conflict(|oc| {
            oc.column("name")
                .set_expr("founder", |eb| eb.ref_("excluded.founder"))
                .and_where("excluded.founder", "!=", "Salazar")
        })
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Gryffindor").await, Some(Some("Godric".to_owned())));

    // `do nothing` skips the conflicting row, and a new row goes in.
    f.db.insert_into("house")
        .values([("name", "Slytherin".into()), ("founder", "Draco".into())])
        .on_conflict(|oc| oc.column("name").do_nothing())
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Slytherin").await, Some(Some("Salazar Slytherin".to_owned())));
    f.db.insert_into("house")
        .values([("name", "Durmstrang".into()), ("founder", "Nerida".into())])
        .on_conflict(|oc| oc.columns(["name"]).do_nothing())
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Durmstrang").await, Some(Some("Nerida".to_owned())));

    // An `on conflict` with no action never reaches the database.
    let error =
        f.db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .on_conflict(|oc| oc.column("name"))
            .execute()
            .await
            .unwrap_err();
    assert!(matches!(error, Error::InvalidOnConflict { .. }), "{error:?}");
}

pub async fn plugins_rewrite_queries_and_rows(f: &Fixture) {
    // The seed is snake_case; the plugin writes `houseId` as `house_id` and reads the column back.
    let camel = f.db.with_plugin(CamelCase::new());
    let rows = camel
        .select_from("wizard")
        .select(["firstName", "houseId"])
        .and_where("houseId", "=", 1)
        .order_by("id")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows[0].columns(), ["firstName", "houseId"]);
    let names: Vec<String> = rows.iter().map(|row| row.get("firstName").unwrap()).collect();
    assert_eq!(names, ["Harry", "Hermione", "Albus"]);

    // A join added twice runs once, and a schema qualifies the table: the case's own schema on
    // Postgres, SQLite's `main`.
    let schema = f.schema.clone().unwrap_or_else(|| "main".to_owned());
    let db = f.db.with_schema(&schema).with_plugin(DeduplicateJoins::new());
    let rows = db
        .select_from("wizard")
        .inner_join("house", "house.id", "wizard.house_id")
        .inner_join("house", "house.id", "wizard.house_id")
        .select(["wizard.first_name", "house.name"])
        .and_where("wizard.id", "=", 1)
        .execute()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String>("name").unwrap(), "Gryffindor");

    // The plugins follow a transaction, and the original instance still has none.
    if !refuses_transactions(f).await {
        let renamed = camel
            .transaction()
            .execute(async |trx| trx.select_from("wizard").select("firstName").limit(1).execute().await)
            .await
            .unwrap();
        assert_eq!(renamed[0].columns(), ["firstName"]);
    }
    let plain =
        f.db.select_from("wizard")
            .select("first_name")
            .limit(1)
            .execute()
            .await
            .unwrap();
    assert_eq!(plain[0].columns(), ["first_name"]);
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
            .and_where("first_name", "in", ["Harry", "Hermione", "Draco"])
            .order_by("year")
            .execute()
            .await
            .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<i32>("year").unwrap(), 5);
}

pub async fn aliased_subqueries_work_in_the_select_list_and_as_tables(f: &Fixture) {
    let rows =
        f.db.select_from("house as h")
            .select("h.name")
            .select_expr(|eb| {
                [eb.select_from("wizard")
                    .select_expr(|_| [sql::raw("count(*)").as_("n")])
                    .and_where_ref("wizard.house_id", "=", "h.id")
                    .as_("wizards")]
            })
            .order_by("h.id")
            .execute()
            .await
            .unwrap();
    let counts: Vec<(String, i64)> = rows
        .iter()
        .map(|row| (row.get::<String>("name").unwrap(), row.get::<i64>("wizards").unwrap()))
        .collect();
    assert_eq!(
        counts,
        [
            ("Gryffindor".to_owned(), 3),
            ("Slytherin".to_owned(), 1),
            ("Hufflepuff".to_owned(), 1),
            ("Ravenclaw".to_owned(), 1),
        ]
    );

    let rows =
        f.db.select_from(
            f.db.select_from("wizard")
                .select(["first_name", "house_id"])
                .and_where("year", ">=", 5)
                .as_("w"),
        )
        .inner_join(f.db.select_from("house").select(["id", "name"]).as_("h"), "h.id", "w.house_id")
        .select(["w.first_name", "h.name as house"])
        .order_by("w.first_name")
        .execute()
        .await
        .unwrap();
    assert_eq!(names(&rows), ["Cedric", "Draco", "Harry", "Hermione"]);
    assert_eq!(rows[1].get::<String>("house").unwrap(), "Slytherin");

    let row =
        f.db.select_no_from(|eb| {
            [eb.select_from("house")
                .select("name")
                .order_by("id")
                .limit(1)
                .as_("first_house")]
        })
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<String>("first_house").unwrap(), "Gryffindor");
}

pub async fn cast_between_and_parentheses_run(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select("first_name")
            .select_expr(|eb| [eb.cast("year", "text").as_("year_text")])
            .and_where_expr(|eb| eb.and([eb.between("year", 5, 6), eb.parens(eb.cmp("house_id", "<", 3))]))
            .order_by("id")
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Harry", "Hermione", "Draco"]);
    assert_eq!(rows[0].get::<String>("year_text").unwrap(), "5");
}

pub async fn an_outer_join_takes_two_conditions(f: &Fixture) {
    let rows =
        f.db.select_from("wizard as w")
            .left_join_on("house as h", |join| {
                join.on_ref("h.id", "=", "w.house_id").on("h.name", "=", "Gryffindor")
            })
            .select(["w.first_name", "h.name as house"])
            .order_by("w.id")
            .execute()
            .await
            .unwrap();
    let houses: Vec<Option<String>> = rows.iter().map(|row| row.get("house").unwrap()).collect();
    assert_eq!(
        houses,
        [
            Some("Gryffindor".to_owned()),
            Some("Gryffindor".to_owned()),
            None,
            None,
            None,
            Some("Gryffindor".to_owned()),
        ]
    );
    assert_eq!(names(&rows), ["Harry", "Hermione", "Draco", "Luna", "Cedric", "Albus"]);
}

pub async fn update_from_reads_another_table(f: &Fixture) {
    if !f.profile.update_from {
        assert_refused(
            f.db.update_table("wizard")
                .from("house")
                .set_expr("last_name", |eb| eb.ref_("house.founder"))
                .and_where_ref("house.id", "=", "wizard.house_id")
                .and_where("wizard.first_name", "=", "Draco")
                .execute()
                .await,
        );
        return;
    }
    f.db.update_table("wizard")
        .from("house")
        .set_expr("last_name", |eb| eb.ref_("house.founder"))
        .and_where_ref("house.id", "=", "wizard.house_id")
        .and_where("wizard.first_name", "=", "Draco")
        .execute()
        .await
        .unwrap();
    let row =
        f.db.select_from("wizard")
            .select("last_name")
            .and_where("first_name", "=", "Draco")
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(row.get::<String>("last_name").unwrap(), "Salazar Slytherin");

    f.db.update_table("wizard")
        .from("house")
        .inner_join("spell", "spell.id", "house.id")
        .set_expr("year", |eb| eb.ref_("spell.id"))
        .and_where_ref("house.id", "=", "wizard.house_id")
        .and_where("wizard.first_name", "=", "Cedric")
        .execute()
        .await
        .unwrap();
    let row =
        f.db.select_from("wizard")
            .select("year")
            .and_where("first_name", "=", "Cedric")
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(row.get::<i32>("year").unwrap(), 3);
}

pub async fn explain_returns_the_plan_and_runs_nothing(f: &Fixture) {
    if !f.profile.explain {
        // SQL Server has no `explain` (a plan is a session option); the server rejects it.
        let result =
            f.db.select_from("wizard")
                .select_all()
                .explain(None, None)
                .execute()
                .await;
        assert!(matches!(result, Err(Error::Database(_))), "{result:?}");
        return;
    }
    let rows =
        f.db.select_from("wizard")
            .select_all()
            .explain(None, None)
            .execute()
            .await
            .unwrap();
    assert!(!rows.is_empty(), "a select");
    let insert =
        f.db.insert_into("house")
            .values([("name", "Durmstrang".into())])
            .explain(None, None)
            .execute()
            .await;
    let update =
        f.db.update_table("wizard")
            .set("year", 9)
            .explain(None, None)
            .execute()
            .await;
    let delete = f.db.delete_from("spell").explain(None, None).execute().await;
    for (statement, plan) in [("insert", insert), ("update", update), ("delete", delete)] {
        if f.profile.explain_writes {
            assert!(!plan.unwrap().is_empty(), "{statement}");
        } else {
            assert!(matches!(plan, Err(Error::Database(_))), "{statement}: {plan:?}");
        }
    }

    // The explained statements changed nothing.
    let houses = f.db.select_from("house").select("id").execute().await.unwrap();
    assert_eq!(houses.len(), 4);
    let spells = f.db.select_from("spell").select("id").execute().await.unwrap();
    assert_eq!(spells.len(), 3);
    let years =
        f.db.select_from("wizard")
            .select("year")
            .and_where("year", "=", 9)
            .execute()
            .await
            .unwrap();
    assert!(years.is_empty());
}

pub async fn explain_takes_the_format_and_options_the_database_has(f: &Fixture) {
    if !f.profile.explain {
        return;
    }
    let select = || f.db.select_from("wizard").select("id").and_where("id", "=", 1);
    match f.profile.explain_format {
        Some(format) => {
            let rows = select().explain(Some(format), None).execute().await.unwrap();
            assert!(!rows.is_empty(), "a format");
        }
        None => assert_refused(
            select()
                .explain(Some(kiseri::ExplainFormat::Json), None)
                .execute()
                .await,
        ),
    }
    let rows = select()
        .explain(None, Some(sql::raw(f.profile.explain_options)))
        .execute()
        .await
        .unwrap();
    assert!(!rows.is_empty(), "options");
}

pub async fn modify_end_adds_sql_to_the_end_of_the_statement(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select("id")
            .and_where("id", "=", 1)
            .modify_end(sql::raw("-- Expecto Patronum"))
            .execute()
            .await
            .unwrap();
    assert_eq!(rows.len(), 1);
    f.db.update_table("wizard")
        .set("year", 7)
        .and_where("id", "=", 1)
        .modify_end(sql::raw("-- Expecto Patronum"))
        .execute()
        .await
        .unwrap();
    let row =
        f.db.select_from("wizard")
            .select("year")
            .and_where("id", "=", 1)
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(row.get::<i32>("year").unwrap(), 7);
    f.db.delete_from("spell")
        .and_where("id", "=", 3)
        .modify_end(sql::raw("-- Expecto Patronum"))
        .execute()
        .await
        .unwrap();
    let spells = f.db.select_from("spell").select("id").execute().await.unwrap();
    assert_eq!(spells.len(), 2);
    let insert =
        f.db.insert_into("spell")
            .values([("name", "Lumos".into())])
            .modify_end(sql::raw("-- Expecto Patronum"))
            .execute()
            .await;
    if !f.profile.sql_after_values {
        assert!(matches!(insert, Err(Error::Database(_))), "{insert:?}");
        return;
    }
    insert.unwrap();
    let spells = f.db.select_from("spell").select("id").execute().await.unwrap();
    assert_eq!(spells.len(), 3);
}

pub async fn multi_table_updates_and_deletes_follow_the_profile(f: &Fixture) {
    let update = || {
        f.db.update_table(["wizard", "spell"])
            .set("wizard.year", 7)
            .set("spell.incantation", "Lumos Maxima")
            .and_where_ref("spell.id", "=", "wizard.id")
            .and_where("wizard.first_name", "=", "Harry")
    };
    let delete = || {
        f.db.delete_from(["wizard", "spell"])
            .using("wizard")
            .inner_join("spell", "spell.id", "wizard.id")
            .and_where("wizard.first_name", "=", "Draco")
    };
    if !f.profile.multi_table_writes {
        assert_refused(update().execute().await);
        assert_refused(delete().execute().await);
        return;
    }
    update().execute().await.unwrap();
    let wizard =
        f.db.select_from("wizard")
            .select("year")
            .and_where("first_name", "=", "Harry")
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(wizard.get::<i32>("year").unwrap(), 7);
    let spell =
        f.db.select_from("spell")
            .select("incantation")
            .and_where("id", "=", 1)
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(spell.get::<String>("incantation").unwrap(), "Lumos Maxima");

    let deleted = delete().execute_result().await.unwrap();
    assert!(deleted.num_deleted_rows >= 1, "{deleted:?}");
    let wizards = f.db.select_from("wizard").select("id").execute().await.unwrap();
    assert_eq!(wizards.len(), 5);
    let spells = f.db.select_from("spell").select("id").execute().await.unwrap();
    assert_eq!(spells.len(), 2);
}

pub async fn aggregates_group_filter_and_count_rows(f: &Fixture) {
    if !f.profile.aggregate_filter {
        assert_refused(
            f.db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count_all().filter_where("year", ">", 4).as_("seniors")])
                .execute()
                .await,
        );
    }
    let rows =
        f.db.select_from("wizard")
            .select("house_id")
            .select_expr(|eb| {
                let seniors = if f.profile.aggregate_filter {
                    eb.fn_().count_all().filter_where("year", ">", 4)
                } else {
                    eb.fn_().sum(eb.case().when("year", ">", 4).then(1).else_(0).end())
                };
                [
                    eb.fn_().count("id").as_("wizards"),
                    eb.cast(eb.fn_().sum("year"), sql::raw(f.profile.cast_integer))
                        .as_("years"),
                    eb.cast(seniors, sql::raw(f.profile.cast_integer)).as_("seniors"),
                    eb.fn_().max("last_name").distinct().as_("last"),
                ]
            })
            .group_by("house_id")
            .having_expr(|eb| eb.cmp(eb.fn_().count("id"), ">=", 1))
            .order_by(("house_id", "asc"))
            .execute()
            .await
            .unwrap();
    let table: Vec<(i64, i64, i64, i64, String)> = rows
        .iter()
        .map(|row| {
            (
                row.get("house_id").unwrap(),
                row.get("wizards").unwrap(),
                row.get("years").unwrap(),
                row.get("seniors").unwrap(),
                row.get("last").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        table,
        [
            (1, 3, 10, 2, "Potter".to_owned()),
            (2, 1, 5, 1, "Malfoy".to_owned()),
            (3, 1, 6, 1, "Diggory".to_owned()),
            (4, 1, 4, 0, "Lovegood".to_owned()),
        ]
    );

    let total =
        f.db.select_from("wizard")
            .select_expr(|eb| {
                [
                    eb.fn_().count_all().as_("all"),
                    eb.cast(eb.fn_().avg("year"), sql::raw(f.profile.cast_float))
                        .as_("average"),
                ]
            })
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(total.get::<i64>("all").unwrap(), 6);
    assert_eq!(total.get::<f64>("average").unwrap(), 5.0);
}

pub async fn window_functions_number_rows_per_partition(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select("first_name")
            .select_expr(|eb| {
                [
                    eb.fn_()
                        .agg("row_number", ())
                        .over(|over| over.partition_by("house_id").order_by("id"))
                        .as_("place"),
                    eb.fn_()
                        .agg("rank", ())
                        .over(|over| over.order_by("house_id"))
                        .as_("standing"),
                    eb.cast(
                        eb.fn_().sum("id").over(|over| over.partition_by("house_id")),
                        sql::raw(f.profile.cast_integer),
                    )
                    .as_("house_ids"),
                ]
            })
            .order_by("id")
            .execute()
            .await
            .unwrap();
    let table: Vec<(String, i64, i64, i64)> = rows
        .iter()
        .map(|row| {
            (
                row.get("first_name").unwrap(),
                row.get("place").unwrap(),
                row.get("standing").unwrap(),
                row.get("house_ids").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        table,
        [
            ("Harry".to_owned(), 1, 1, 9),
            ("Hermione".to_owned(), 2, 1, 9),
            ("Draco".to_owned(), 1, 4, 3),
            ("Luna".to_owned(), 1, 6, 4),
            ("Cedric".to_owned(), 1, 5, 5),
            ("Albus".to_owned(), 3, 1, 9),
        ]
    );
}

pub async fn case_expressions_choose_a_value_per_row(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select("first_name")
            .select_expr(|eb| {
                [
                    eb.case()
                        .when("year", ">=", 5)
                        .then("senior")
                        .when("year", ">=", 4)
                        .then("junior")
                        .else_("unknown")
                        .end()
                        .as_("level"),
                    eb.case_value("house_id")
                        .when(1)
                        .then(10)
                        .when(2)
                        .then(20)
                        .else_(0)
                        .end()
                        .as_("points"),
                ]
            })
            .order_by("id")
            .execute()
            .await
            .unwrap();
    let table: Vec<(String, String, i64)> = rows
        .iter()
        .map(|row| {
            (
                row.get("first_name").unwrap(),
                row.get("level").unwrap(),
                row.get("points").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        table,
        [
            ("Harry".to_owned(), "senior".to_owned(), 10),
            ("Hermione".to_owned(), "senior".to_owned(), 10),
            ("Draco".to_owned(), "senior".to_owned(), 20),
            ("Luna".to_owned(), "junior".to_owned(), 0),
            ("Cedric".to_owned(), "senior".to_owned(), 0),
            ("Albus".to_owned(), "unknown".to_owned(), 10),
        ]
    );

    let count =
        f.db.select_from("wizard")
            .select_expr(|eb| {
                [eb.fn_()
                    .count(eb.case().when("house_id", "=", 1).then(1).end())
                    .as_("gryffindors")]
            })
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(count.get::<i64>("gryffindors").unwrap(), 3);
}

pub async fn a_null_condition_matches_null_rows(f: &Fixture) {
    let rows =
        f.db.select_from("wizard")
            .select(["first_name"])
            .and_where("year", "=", None::<i32>)
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Albus"]);
}

pub async fn take_first_variants(f: &Fixture) {
    let missing = || {
        f.db.select_from("wizard")
            .select_all()
            .and_where("first_name", "=", "Voldemort")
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
    assert_eq!(
        result.insert_id,
        f.profile
            .reports_insert_id
            .then_some(if f.profile.first_insert_id { 4 } else { 5 })
    );
    assert_eq!(result.num_inserted_or_updated_rows, Some(2));
}

pub async fn insert_with_returning_returns_rows(f: &Fixture) {
    let insert = || f.db.insert_into("house").values([("name", "Durmstrang".into())]);
    if !f.profile.returning_insert {
        assert_refused(insert().returning(["id", "name"]).execute().await);
        let result = insert().execute_result().await.unwrap();
        assert_eq!(result.insert_id, f.profile.reports_insert_id.then_some(5));
        let row =
            f.db.select_from("house")
                .select(["id", "name"])
                .and_where("name", "=", "Durmstrang")
                .execute_take_first_or_throw()
                .await
                .unwrap();
        // The database filled the key in, after the seed's.
        let id = row.get::<i64>("id").unwrap();
        assert!(if f.profile.auto_increment { id == 5 } else { id > 4 }, "{id}");
        return;
    }
    let row = insert()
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
            .and_where("house_id", "=", 1)
            .execute_result()
            .await
            .unwrap();
    assert_eq!(updated.num_updated_rows, f.profile.changed(3));
    let of_house_one = async || {
        let rows =
            f.db.select_from("wizard")
                .select("year")
                .and_where("house_id", "=", 1)
                .execute()
                .await
                .unwrap();
        rows.iter()
            .map(|row| row.get::<i64>("year").unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(of_house_one().await, [6, 6, 6]);

    let deleted =
        f.db.delete_from("wizard")
            .and_where("house_id", "=", 1)
            .execute_result()
            .await
            .unwrap();
    assert_eq!(deleted.num_deleted_rows, f.profile.changed(3));
    assert!(of_house_one().await.is_empty());
    let none =
        f.db.delete_from("wizard")
            .and_where("house_id", "=", 1)
            .execute_result()
            .await
            .unwrap();
    assert_eq!(none.num_deleted_rows, 0);
}

pub async fn update_and_delete_with_returning_return_rows(f: &Fixture) {
    let update = || {
        f.db.update_table("wizard")
            .set("year", 7)
            .and_where("first_name", "=", "Luna")
    };
    if f.profile.returning_update {
        let rows = update().returning(["first_name", "year"]).execute().await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get::<i32>("year").unwrap(), 7);
    } else {
        assert_refused(update().returning(["first_name", "year"]).execute().await);
        assert_eq!(update().execute_result().await.unwrap().num_updated_rows, f.profile.changed(1));
    }

    let delete = || f.db.delete_from("wizard").and_where("first_name", "=", "Cedric");
    if f.profile.returning_delete {
        let gone = delete().returning("first_name").execute().await.unwrap();
        assert_eq!(names(&gone), ["Cedric"]);
        let none = delete().returning("first_name").execute().await.unwrap();
        assert!(none.is_empty());
    } else {
        assert_refused(delete().returning("first_name").execute().await);
        assert_eq!(delete().execute_result().await.unwrap().num_deleted_rows, f.profile.changed(1));
        assert_eq!(delete().execute_result().await.unwrap().num_deleted_rows, 0);
    }
}

// Values and row decoding.

/// Inserts `value` into `column` of an empty `artifact` and reads the row back.
async fn round_trip(db: &Kiseri, column: &str, value: Value) -> Row {
    db.delete_from("artifact").execute_result().await.unwrap();
    db.insert_into("artifact")
        .values([(column, value)])
        .execute_result()
        .await
        .unwrap();
    db.select_from("artifact")
        .select([column])
        .order_by("id")
        .execute_take_first_or_throw()
        .await
        .unwrap()
}

pub async fn core_values_round_trip(f: &Fixture) {
    for (column, value, back) in [
        ("label", Value::from("Nimbus 2000"), Value::from("Nimbus 2000")),
        ("count", Value::from(i64::MIN), Value::I64(i64::MIN)),
        ("count", Value::from(i64::MAX), Value::I64(i64::MAX)),
        ("weight", Value::from(2.5_f64), Value::F64(2.5)),
        ("payload", Value::Bytes(vec![0, 255, 7]), Value::Bytes(vec![0, 255, 7])),
        ("label", Value::Null, Value::Null),
    ] {
        let row = round_trip(&f.db, column, value).await;
        assert_eq!(row.values()[0], back, "column {column}");
    }
    // A boolean is stored as the driver's boolean or as 0 and 1; it decodes either way.
    for flag in [true, false] {
        let row = round_trip(&f.db, "flag", Value::Bool(flag)).await;
        assert_eq!(row.get::<bool>("flag").unwrap(), flag);
    }
}

pub async fn nulls_and_text_decode_to_values(f: &Fixture) {
    let row =
        f.db.select_from("wizard")
            .select(["first_name", "year"])
            .and_where("first_name", "=", "Albus")
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(row.get::<Option<i32>>("year").unwrap(), None);
    assert_eq!(row.values()[1], Value::Null);
    assert_eq!(row.values()[0], Value::Text("Albus".into()));
}

pub async fn text_with_quotes_and_unicode_is_bound(f: &Fixture) {
    let nasty = "Dobby's \"sock\"; drop table artifact; -- \u{1F9E6}";
    let row = round_trip(&f.db, "label", nasty.into()).await;
    assert_eq!(row.values()[0], Value::from(nasty));
    assert_eq!(f.db.select_from("artifact").select_all().execute().await.unwrap().len(), 1);
}

#[derive(Debug, PartialEq, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
    year: Option<i32>,
}

pub async fn execute_as_decodes_into_a_derived_struct(f: &Fixture) {
    let wizards =
        f.db.select_from("wizard")
            .select(["first_name", "last_name", "year"])
            .and_where("house_id", "=", 1)
            .order_by("first_name")
            .execute_as::<Wizard>()
            .await
            .unwrap();
    let wizard = |first: &str, last: &str, year| Wizard {
        first_name: first.into(),
        last_name: last.into(),
        year,
    };
    assert_eq!(
        wizards,
        [
            wizard("Albus", "Dumbledore", None),
            wizard("Harry", "Potter", Some(5)),
            wizard("Hermione", "Granger", Some(5)),
        ]
    );
    let luna =
        f.db.select_from("wizard")
            .select(["first_name", "last_name", "year"])
            .and_where("first_name", "=", "Luna")
            .execute_take_first_or_throw_as::<Wizard>()
            .await
            .unwrap();
    assert_eq!(luna.last_name, "Lovegood");
    let nobody =
        f.db.select_from("wizard")
            .select(["first_name", "last_name", "year"])
            .and_where("first_name", "=", "Voldemort")
            .execute_take_first_as::<Wizard>()
            .await
            .unwrap();
    assert_eq!(nobody, None);
}

pub async fn a_raw_statement_creates_a_view_that_reads_back(f: &Fixture) {
    let rows = sql::raw("create view gryffindor as select id, first_name from wizard where house_id = 1")
        .execute(&f.db)
        .await
        .unwrap();
    assert!(rows.is_empty());

    let rows =
        f.db.select_from("gryffindor")
            .select("first_name")
            .order_by("first_name")
            .execute()
            .await
            .unwrap();
    assert_eq!(names(&rows), ["Albus", "Harry", "Hermione"]);

    // A raw query reads the view too, and `execute_as` decodes it.
    let totals = sql::raw("select count(*) as total from gryffindor")
        .execute_as::<Row>(&f.db)
        .await
        .unwrap();
    assert_eq!(totals[0].get::<i64>("total").unwrap(), 3);

    // The statement runs on the transaction's connection and rolls back with it.
    if !refuses_transactions(f).await {
        let result =
            f.db.transaction()
                .execute(async |trx| {
                    sql::raw("drop view gryffindor").execute(trx).await?;
                    Err::<(), _>(Error::NoResult)
                })
                .await;
        assert!(matches!(result, Err(Error::NoResult)));
        let view = f.db.select_from("gryffindor").select("id").execute().await;
        if f.profile.transactional_ddl {
            assert_eq!(view.unwrap().len(), 3);
        } else {
            // The `drop view` committed as it ran.
            assert!(matches!(view, Err(Error::Database(_))), "{view:?}");
        }
    }

    // `execute_result` reports the rows a raw write changed, as the builders' results do.
    let inserted = sql::raw("insert into house (name, founder) values ('Durmstrang', 'Igor Karkaroff')")
        .execute_result(&f.db)
        .await
        .unwrap();
    assert!(inserted.rows.is_empty());
    assert_eq!(inserted.num_affected_rows, Some(1));
    if f.profile.change_counts {
        let updated = sql::raw("update wizard set house_id = 1 where house_id = 1")
            .execute_result(&f.db)
            .await
            .unwrap();
        assert_eq!(updated.num_affected_rows, Some(3));
    }
    let none = sql::raw("delete from house where name = 'Beauxbatons'")
        .execute_result(&f.db)
        .await
        .unwrap();
    assert_eq!(none.num_affected_rows, f.profile.change_counts.then_some(0));

    // A raw statement is one statement: a second one after a semicolon is refused, not run. SQL
    // Server runs it (the `a_second_statement_in_one_query_is_rejected` case says how).
    if f.profile.rejects_second_statement {
        let result = sql::raw("create view hogsmeade as select 1; drop table spell")
            .execute(&f.db)
            .await;
        assert!(result.is_err(), "a second statement must not run");
        assert_eq!(f.db.select_from("spell").select("id").execute().await.unwrap().len(), 3);
    }

    // A statement the database rejects is its error, not a panic or a silent success.
    let error = sql::raw("create view gryffindor as select 1 1")
        .execute(&f.db)
        .await
        .unwrap_err();
    assert!(error.to_string().to_lowercase().contains("syntax"), "{error}");
}

pub async fn decode_errors_name_the_column(f: &Fixture) {
    let row =
        f.db.select_from("wizard")
            .select(["first_name"])
            .and_where("first_name", "=", "Harry")
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert!(matches!(row.get::<i32>("first_name"), Err(Error::Decode { column, .. }) if column == "first_name"));
}

pub async fn json_round_trips(f: &Fixture) {
    let doc = serde_json::json!({ "wand": { "wood": "holly", "core": "phoenix feather" }, "inches": 11 });
    let row = round_trip(&f.db, "doc", Value::Json(doc.clone())).await;
    assert_eq!(row.get::<serde_json::Value>("doc").unwrap(), doc);
    if f.profile.native_value_types && !f.profile.json_as_text {
        assert!(matches!(row.values()[0], Value::Json(_)));
    } else {
        assert!(matches!(row.values()[0], Value::Text(_)));
    }
}

pub async fn uuid_round_trips(f: &Fixture) {
    let uid = uuid::Uuid::from_u128(0x6ba7_b810_9dad_11d1_80b4_00c0_4fd4_30c8);
    let row = round_trip(&f.db, "uid", Value::Uuid(uid)).await;
    assert_eq!(row.get::<uuid::Uuid>("uid").unwrap(), uid);
    if f.profile.uuid_as_text {
        assert_eq!(row.values()[0], Value::Text(uid.hyphenated().to_string()));
    } else if f.profile.native_value_types {
        assert_eq!(row.values()[0], Value::Uuid(uid));
    } else {
        assert_eq!(row.values()[0], Value::Bytes(uid.as_bytes().to_vec()));
    }
    let found =
        f.db.select_from("artifact")
            .select(["id"])
            .and_where("uid", "=", Value::Uuid(uid))
            .execute()
            .await
            .unwrap();
    assert_eq!(found.len(), 1);
}

pub async fn dates_and_timestamps_round_trip(f: &Fixture) {
    use jiff::civil::{date, time};

    let day = date(1991, 7, 31);
    let at_time = time(23, 59, 58, 123_000_000);
    let moment = date(1980, 7, 31).at(0, 0, 1, 0);
    let instant = "1997-06-26T10:00:00.5+01:00".parse::<jiff::Timestamp>().unwrap();
    f.db.insert_into("artifact")
        .values([
            ("day", Value::Date(day)),
            ("at_time", Value::Time(at_time)),
            ("moment", Value::DateTime(moment)),
            ("instant", Value::Timestamp(instant)),
        ])
        .execute_result()
        .await
        .unwrap();
    let row =
        f.db.select_from("artifact")
            .select(["day", "at_time", "moment", "instant"])
            .execute_take_first_or_throw()
            .await
            .unwrap();
    assert_eq!(row.get::<jiff::civil::Date>("day").unwrap(), day);
    assert_eq!(row.get::<jiff::civil::Time>("at_time").unwrap(), at_time);
    if !f.profile.datetime_is_instant {
        assert_eq!(row.get::<jiff::civil::DateTime>("moment").unwrap(), moment);
    }
    assert_eq!(row.get::<jiff::Timestamp>("instant").unwrap(), instant);
    if f.profile.native_value_types {
        assert_eq!(row.values()[0], Value::Date(day));
        assert_eq!(row.values()[1], Value::Time(at_time));
        if f.profile.datetime_is_instant {
            let utc = "1980-07-31T00:00:01Z".parse::<jiff::Timestamp>().unwrap();
            assert_eq!(row.values()[2], Value::Timestamp(utc));
        } else {
            assert_eq!(row.values()[2], Value::DateTime(moment));
        }
        assert_eq!(row.values()[3], Value::Timestamp(instant));
    } else {
        assert_eq!(
            row.values(),
            [
                Value::from("1991-07-31"),
                Value::from("23:59:58.123"),
                Value::from("1980-07-31T00:00:01"),
                Value::from("1997-06-26T09:00:00.5Z"),
            ]
        );
    }
}

// Error kinds.

fn database_error(error: &Error) -> &dyn kiseri::DatabaseError {
    match error {
        Error::Database(error) => error.as_ref(),
        other => panic!("expected a database error, found {other:?}"),
    }
}

/// Inserts a wizard, with `house_id` and `year` the caller picks.
async fn insert_wizard(db: &Kiseri, first: &str, last: &str, house_id: i32, year: i32) -> kiseri::Result<()> {
    db.insert_into("wizard")
        .values([
            ("first_name", first.into()),
            ("last_name", last.into()),
            ("house_id", house_id.into()),
            ("year", year.into()),
        ])
        .execute_result()
        .await
        .map(|_| ())
}

pub async fn a_syntax_error_is_a_database_error(f: &Fixture) {
    // `1 1` is no expression on any database; a raw operand is the one place text reaches the SQL as written.
    let error =
        f.db.select_from("wizard")
            .select_all()
            .and_where("id", ">", sql::raw("1 1"))
            .execute()
            .await
            .unwrap_err();
    assert_eq!(database_error(&error).kind(), DatabaseErrorKind::Other);
    // SQLite and Postgres say "syntax error", MySQL "error in your SQL syntax", ClickHouse "Syntax error".
    assert!(error.to_string().to_lowercase().contains("syntax"), "{error}");
}

pub async fn a_missing_table_is_a_database_error(f: &Fixture) {
    let error = f.db.select_from("owl").select_all().execute().await.unwrap_err();
    let database = database_error(&error);
    assert_eq!(database.kind(), DatabaseErrorKind::Other);
    assert_eq!(database.code(), f.profile.missing_table_code);
}

pub async fn a_unique_violation_maps_to_its_kind(f: &Fixture) {
    if !f.profile.enforced_keys {
        // The second Harry Potter goes in.
        insert_wizard(&f.db, "Harry", "Potter", 1, 5).await.unwrap();
        let wizards = f.db.select_from("wizard").select("id").execute().await.unwrap();
        assert_eq!(wizards.len(), 7);
        return;
    }
    let error = insert_wizard(&f.db, "Harry", "Potter", 1, 5).await.unwrap_err();
    let database = database_error(&error);
    assert_eq!(database.kind(), DatabaseErrorKind::UniqueViolation);
    assert_eq!(database.code(), f.profile.unique_violation_code);
    assert_eq!(database.table(), f.profile.unique_names_table.then_some("wizard"));

    // The connection is usable after a failed statement.
    insert_wizard(&f.db, "Neville", "Longbottom", 1, 5).await.unwrap();
}

pub async fn a_primary_key_violation_maps_to_the_unique_kind(f: &Fixture) {
    // A table of its own: a key the database fills in (SQL Server's identity) takes no explicit value.
    f.db.schema()
        .create_table("trunk")
        .add_column_with("id", "integer", |col| col.primary_key())
        .execute()
        .await
        .unwrap();
    f.db.insert_into("trunk")
        .values([("id", 1.into())])
        .execute_result()
        .await
        .unwrap();
    let again =
        f.db.insert_into("trunk")
            .values([("id", 1.into())])
            .execute_result()
            .await;
    if !f.profile.enforced_keys {
        again.unwrap();
        assert_eq!(f.db.select_from("trunk").select("id").execute().await.unwrap().len(), 2);
        return;
    }
    let error = again.unwrap_err();
    let database = database_error(&error);
    assert_eq!(database.kind(), DatabaseErrorKind::UniqueViolation);
    assert_eq!(database.code(), f.profile.primary_key_violation_code);
}

pub async fn a_foreign_key_violation_maps_to_its_kind(f: &Fixture) {
    let insert = insert_wizard(&f.db, "Newt", "Scamander", 99, 5).await;
    if !f.profile.enforced_keys {
        insert.unwrap();
        return;
    }
    let error = insert.unwrap_err();
    assert_eq!(database_error(&error).kind(), DatabaseErrorKind::ForeignKeyViolation);
}

pub async fn a_not_null_violation_maps_to_its_kind(f: &Fixture) {
    let error =
        f.db.insert_into("house")
            .values([("name", Value::Null)])
            .execute_result()
            .await
            .unwrap_err();
    let database = database_error(&error);
    assert_eq!(database.kind(), DatabaseErrorKind::NotNullViolation);
    assert_eq!(database.table(), f.profile.not_null_names_table.then_some("house"));
}

pub async fn a_check_violation_maps_to_its_kind(f: &Fixture) {
    let error = insert_wizard(&f.db, "Newt", "Scamander", 1, 0).await.unwrap_err();
    assert_eq!(database_error(&error).kind(), DatabaseErrorKind::CheckViolation);
}

pub async fn a_second_statement_in_one_query_is_rejected(f: &Fixture) {
    let result =
        f.db.select_from("wizard")
            .select_all()
            .and_where("id", ">", sql::raw("0; drop table spell"))
            .execute()
            .await;
    if f.profile.rejects_second_statement {
        assert!(result.is_err(), "a second statement must not run");
        assert_eq!(f.db.select_from("spell").select_all().execute().await.unwrap().len(), 3);
    } else {
        // T-SQL needs no separator between statements, so no scan of the text is exact, and raw
        // text is trusted. The statement ran.
        result.unwrap();
        assert!(f.db.select_from("spell").select_all().execute().await.is_err());
    }
}

/// A database with no upsert (SQL Server, ClickHouse) refuses `on conflict`, `on duplicate key update`, and
/// `ignore`, and a plain insert of a taken name fails where the database enforces the key.
async fn upserts_are_refused(f: &Fixture) {
    let insert = || {
        f.db.insert_into("house")
            .values([("name", "Gryffindor".into()), ("founder", "Godric".into())])
    };
    assert_refused(
        insert()
            .on_conflict(|oc| oc.column("name").do_nothing())
            .execute()
            .await,
    );
    assert_refused(insert().on_duplicate_key_update("founder", "Godric").execute().await);
    assert_refused(
        f.db.insert_into("house")
            .ignore()
            .values([("name", "Gryffindor".into())])
            .execute()
            .await,
    );
    assert_eq!(insert().execute().await.is_err(), f.profile.enforced_keys);
}

/// The upsert of a database without `on conflict` (MySQL): `on duplicate key update` and `ignore`.
async fn upserts_by_duplicate_key(f: &Fixture) {
    let founder = async |name: &'static str| {
        f.db.select_from("house")
            .select("founder")
            .and_where("name", "=", name)
            .execute_take_first()
            .await
            .unwrap()
            .map(|row| row.get::<Option<String>>("founder").unwrap())
    };
    assert_refused(
        f.db.insert_into("house")
            .values([("name", "Gryffindor".into()), ("founder", "Godric".into())])
            .on_conflict(|oc| oc.column("name").do_nothing())
            .execute()
            .await,
    );

    // A conflict updates the row that exists.
    f.db.insert_into("house")
        .values([("name", "Gryffindor".into()), ("founder", "Godric".into())])
        .on_duplicate_key_update("founder", "Godric")
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Gryffindor").await, Some(Some("Godric".to_owned())));

    // A row that does not conflict goes in, and the update leaves the others alone.
    f.db.insert_into("house")
        .values([("name", "Durmstrang".into()), ("founder", "Nerida".into())])
        .on_duplicate_key_update("founder", "Igor")
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Durmstrang").await, Some(Some("Nerida".to_owned())));
    assert_eq!(founder("Slytherin").await, Some(Some("Salazar Slytherin".to_owned())));

    // `ignore` skips the conflicting row, and a new row goes in.
    f.db.insert_into("house")
        .ignore()
        .values([("name", "Slytherin".into()), ("founder", "Draco".into())])
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Slytherin").await, Some(Some("Salazar Slytherin".to_owned())));
    f.db.insert_into("house")
        .ignore()
        .values([("name", "Beauxbatons".into()), ("founder", "Olympe".into())])
        .execute()
        .await
        .unwrap();
    assert_eq!(founder("Beauxbatons").await, Some(Some("Olympe".to_owned())));
}
