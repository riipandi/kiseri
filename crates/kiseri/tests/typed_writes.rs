//! Typed writes: `New<Name>` and `<Name>Patch` from `#[derive(Table)]`, table handles in the write
//! statements, and handles that meet strings and nullable keys in references. Kysely has no
//! counterpart; these cases assert kiseri's own output, for SQLite and Postgres.

#![cfg(feature = "macros")]

#[macro_use]
mod common;

use kiseri::Error;
use kiseri::table::Table;

use common::{expected, test_error, test_sql, test_sql_mysql, test_sql_postgres, test_sql_without_mysql};

#[derive(Debug, PartialEq, Table)]
struct Wizard {
    #[kiseri(generated)]
    id: i64,
    first_name: String,
    #[kiseri(db_default)]
    house_id: Option<i64>,
    #[kiseri(db_default)]
    year: i32,
    #[kiseri(generated, updatable)]
    updated_at: i64,
    #[kiseri(try_from = "i64")]
    age: u8,
}

// SQLite writes the `default` of a multi-row insert as `null` (as Kysely does), so a row that leaves a
// column out gets `null` there, not the column's default.
#[derive(Table)]
#[kiseri(schema = "hogwarts")]
#[allow(dead_code)]
struct House {
    id: i64,
    name: String,
}

fn harry() -> NewWizard {
    NewWizard {
        first_name: "Harry".into(),
        house_id: Some(Some(1)),
        year: None,
        age: 17,
    }
}

#[test]
fn a_new_row_writes_its_fields_and_leaves_out_the_default_it_does_not_set() {
    test_sql(
        |db| db.insert_into(Wizard::TABLE).values(harry()).compile(),
        expected(
            r#"insert into "wizard" ("first_name", "house_id", "age") values ($1, $2, $3)"#,
            params!["Harry", 1, 17],
        ),
        expected(
            r#"insert into "wizard" ("first_name", "house_id", "age") values (?, ?, ?)"#,
            params!["Harry", 1, 17],
        ),
    );
}

#[test]
fn several_rows_write_default_where_a_default_field_is_none() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into(Wizard::TABLE)
            .values(vec![
                harry(),
                NewWizard {
                    first_name: "Luna".into(),
                    house_id: Some(None),
                    year: Some(4),
                    age: 16,
                },
                NewWizard {
                    first_name: "Draco".into(),
                    house_id: None,
                    year: None,
                    age: 17,
                },
            ])
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"insert into "wizard" ("first_name", "house_id", "age", "year") values ($1, $2, $3, default), ($4, $5, $6, $7), ($8, default, $9, default)"#,
            params!["Harry", 1, 17, "Luna", kiseri::Value::Null, 16, 4, "Draco", 17],
        ),
        expected(
            r#"insert into "wizard" ("first_name", "house_id", "age", "year") values (?, ?, ?, null), (?, ?, ?, ?), (?, null, ?, null)"#,
            params!["Harry", 1, 17, "Luna", kiseri::Value::Null, 16, 4, "Draco", 17],
        ),
    );
    test_sql_mysql(
        build,
        expected(
            "insert into `wizard` (`first_name`, `house_id`, `age`, `year`) values (?, ?, ?, default), (?, ?, ?, ?), (?, default, ?, default)",
            params!["Harry", 1, 17, "Luna", kiseri::Value::Null, 16, 4, "Draco", 17],
        ),
    );
}

#[test]
fn a_patch_sets_only_its_some_fields_and_an_updatable_generated_one() {
    test_sql(
        |db| {
            db.update_table(Wizard::TABLE)
                .set_from(WizardPatch {
                    first_name: Some("Harry James".into()),
                    house_id: Some(None),
                    updated_at: Some(1_000),
                    ..Default::default()
                })
                .and_where(Wizard::ID, "=", 1)
                .compile()
        },
        expected(
            r#"update "wizard" set "first_name" = $1, "house_id" = $2, "updated_at" = $3 where "wizard"."id" = $4"#,
            params!["Harry James", kiseri::Value::Null, 1_000, 1],
        ),
        expected(
            r#"update "wizard" set "first_name" = ?, "house_id" = ?, "updated_at" = ? where "wizard"."id" = ?"#,
            params!["Harry James", kiseri::Value::Null, 1_000, 1],
        ),
    );
}

#[test]
fn a_patch_with_no_some_field_is_an_empty_update() {
    test_error(
        |db| {
            db.update_table(Wizard::TABLE)
                .set_from(WizardPatch::default())
                .and_where(Wizard::ID, "=", 1)
                .compile()
        },
        |error| matches!(error, Error::EmptyUpdate { table } if table == "wizard"),
    );
}

#[test]
fn a_patch_adds_to_the_sets_around_it() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set(Wizard::YEAR, 5)
                .set_from(WizardPatch {
                    age: Some(18),
                    ..Default::default()
                })
                .compile()
        },
        expected(r#"update "wizard" set "year" = $1, "age" = $2"#, params![5, 18]),
        expected(r#"update "wizard" set "year" = ?, "age" = ?"#, params![5, 18]),
    );
}

#[test]
fn every_write_statement_takes_a_table_handle() {
    test_sql(
        |db| {
            db.insert_into(House::TABLE)
                .values([("name", "Gryffindor".into())])
                .compile()
        },
        expected(r#"insert into "hogwarts"."house" ("name") values ($1)"#, params!["Gryffindor"]),
        expected(r#"insert into "hogwarts"."house" ("name") values (?)"#, params!["Gryffindor"]),
    );
    test_sql(
        |db| db.update_table(House::TABLE).set(House::NAME, "Slytherin").compile(),
        expected(r#"update "hogwarts"."house" set "name" = $1"#, params!["Slytherin"]),
        expected(r#"update "hogwarts"."house" set "name" = ?"#, params!["Slytherin"]),
    );
    test_sql(
        |db| db.delete_from(House::TABLE).and_where(House::ID, "=", 4).compile(),
        expected(
            r#"delete from "hogwarts"."house" where "hogwarts"."house"."id" = $1"#,
            params![4],
        ),
        expected(
            r#"delete from "hogwarts"."house" where "hogwarts"."house"."id" = ?"#,
            params![4],
        ),
    );
    test_sql_postgres(
        |db| {
            db.merge_into(House::TABLE)
                .using("wizard", "wizard.house_id", "hogwarts.house.id")
                .when_matched()
                .then_delete()
                .compile()
        },
        expected(
            r#"merge into "hogwarts"."house" using "wizard" on "wizard"."house_id" = "hogwarts"."house"."id" when matched then delete"#,
            params![],
        ),
    );
}

#[test]
fn strings_keep_their_alias_in_a_write() {
    test_sql(
        |db| db.update_table("wizard as w").set("w.year", 3).compile(),
        expected(r#"update "wizard" as "w" set "w"."year" = $1"#, params![3]),
        expected(r#"update "wizard" as "w" set "w"."year" = ?"#, params![3]),
    );
}

#[test]
fn a_handle_meets_a_string_an_expression_and_a_nullable_key() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                // `house_id` is an `Option<i64>` and `House::id` an `i64`.
                .inner_join(House::TABLE, Wizard::HOUSE_ID, House::ID)
                .left_join("owl as o", "o.wizard_id", Wizard::ID)
                .select_all()
                .and_where_ref(Wizard::FIRST_NAME, "<>", "o.name")
                .and_where_ref("o.house_id", "=", Wizard::HOUSE_ID)
                .and_where_ref(Wizard::ID, "=", kiseri::sql::ref_("o.wizard_id"))
                .compile()
        },
        expected(
            r#"select * from "wizard" inner join "hogwarts"."house" on "wizard"."house_id" = "hogwarts"."house"."id" left join "owl" as "o" on "o"."wizard_id" = "wizard"."id" where "wizard"."first_name" <> "o"."name" and "o"."house_id" = "wizard"."house_id" and "wizard"."id" = "o"."wizard_id""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" inner join "hogwarts"."house" on "wizard"."house_id" = "hogwarts"."house"."id" left join "owl" as "o" on "o"."wizard_id" = "wizard"."id" where "wizard"."first_name" <> "o"."name" and "o"."house_id" = "wizard"."house_id" and "wizard"."id" = "o"."wizard_id""#,
            params![],
        ),
    );
}
