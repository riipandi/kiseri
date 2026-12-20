//! Typed table and column handles (`kiseri::table`), for SQLite and Postgres.
//!
//! Kysely has no counterpart: its columns are typed by TypeScript generics, so these cases port
//! nothing and assert kiseri's own output. A handle writes a table-qualified reference, with the
//! schema when the table has one; the string forms keep working beside it.

#[macro_use]
mod common;

use kiseri::table::{Column, Table, TableRef};
use kiseri::{Value, sql};

use common::{expected, refused, test_sql, test_sql_mysql_error, test_sql_without_mysql};
use kiseri::query_compiler::Clause;

struct Wizard;

impl Table for Wizard {
    fn table_name() -> &'static str {
        "wizard"
    }

    fn column_names() -> &'static [&'static str] {
        &["id", "name", "house_id", "pet", "birth_year"]
    }
}

impl Wizard {
    const TABLE: TableRef<Wizard> = TableRef::new();
    const ID: Column<Wizard, i64> = Column::new("id");
    const NAME: Column<Wizard, String> = Column::new("name");
    const HOUSE_ID: Column<Wizard, i64> = Column::new("house_id");
    const PET: Column<Wizard, Option<String>> = Column::new("pet");
    const BIRTH_YEAR: Column<Wizard, i32> = Column::new("birth_year");
}

struct House;

impl Table for House {
    fn table_name() -> &'static str {
        "house"
    }

    fn column_names() -> &'static [&'static str] {
        &["id", "name"]
    }
}

impl House {
    const TABLE: TableRef<House> = TableRef::new();
    const ID: Column<House, i64> = Column::new("id");
    const NAME: Column<House, String> = Column::new("name");
}

struct Spell;

impl Table for Spell {
    fn table_name() -> &'static str {
        "spell"
    }

    fn schema_name() -> Option<&'static str> {
        Some("hogwarts")
    }

    fn column_names() -> &'static [&'static str] {
        &["id", "name"]
    }
}

impl Spell {
    const TABLE: TableRef<Spell> = TableRef::new();
    const ID: Column<Spell, i64> = Column::new("id");
    const NAME: Column<Spell, String> = Column::new("name");
}

#[test]
fn a_handle_writes_a_qualified_reference() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select(Wizard::NAME)
                .and_where(Wizard::HOUSE_ID, "=", 3)
                .compile()
        },
        expected(
            r#"select "wizard"."name" from "wizard" where "wizard"."house_id" = $1"#,
            params![3],
        ),
        expected(
            r#"select "wizard"."name" from "wizard" where "wizard"."house_id" = ?"#,
            params![3],
        ),
    );
}

#[test]
fn a_handle_of_a_table_with_a_schema_writes_the_schema() {
    test_sql(
        |db| {
            db.select_from(Spell::TABLE)
                .select([Spell::ID])
                .select(Spell::NAME)
                .and_where(Spell::NAME, "like", "Expecto%")
                .compile()
        },
        expected(
            r#"select "hogwarts"."spell"."id", "hogwarts"."spell"."name" from "hogwarts"."spell" where "hogwarts"."spell"."name" like $1"#,
            params!["Expecto%"],
        ),
        expected(
            r#"select "hogwarts"."spell"."id", "hogwarts"."spell"."name" from "hogwarts"."spell" where "hogwarts"."spell"."name" like ?"#,
            params!["Expecto%"],
        ),
    );
}

#[test]
fn a_tuple_of_handles_mixes_value_types_and_strings() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select((Wizard::NAME, Wizard::HOUSE_ID, "wizard.pet as owl"))
                .group_by((Wizard::HOUSE_ID, Wizard::NAME))
                .compile()
        },
        expected(
            r#"select "wizard"."name", "wizard"."house_id", "wizard"."pet" as "owl" from "wizard" group by "wizard"."house_id", "wizard"."name""#,
            params![],
        ),
        expected(
            r#"select "wizard"."name", "wizard"."house_id", "wizard"."pet" as "owl" from "wizard" group by "wizard"."house_id", "wizard"."name""#,
            params![],
        ),
    );
}

#[test]
fn an_integer_fits_a_wider_integer_column_and_text_fits_a_string_column() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select_all()
                .and_where(Wizard::ID, ">", 2_u8)
                .and_where(Wizard::BIRTH_YEAR, "<=", 1980)
                .and_where(Wizard::NAME, "=", String::from("Hermione"))
                .compile()
        },
        expected(
            r#"select * from "wizard" where "wizard"."id" > $1 and "wizard"."birth_year" <= $2 and "wizard"."name" = $3"#,
            params![2, 1980, "Hermione"],
        ),
        expected(
            r#"select * from "wizard" where "wizard"."id" > ? and "wizard"."birth_year" <= ? and "wizard"."name" = ?"#,
            params![2, 1980, "Hermione"],
        ),
    );
}

#[test]
fn a_list_fits_in() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select_all()
                .and_where(Wizard::NAME, "in", ["Harry", "Ron"])
                .and_where(Wizard::HOUSE_ID, "not in", vec![1, 2])
                .compile()
        },
        expected(
            r#"select * from "wizard" where "wizard"."name" in ($1, $2) and "wizard"."house_id" not in ($3, $4)"#,
            params!["Harry", "Ron", 1, 2],
        ),
        expected(
            r#"select * from "wizard" where "wizard"."name" in (?, ?) and "wizard"."house_id" not in (?, ?)"#,
            params!["Harry", "Ron", 1, 2],
        ),
    );
}

#[test]
fn an_optional_column_takes_a_value_and_none() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select_all()
                .and_where(Wizard::PET, "=", "Hedwig")
                .and_where(Wizard::PET, "is not", None::<String>)
                .and_where(Wizard::PET, "!=", Some("Scabbers"))
                .compile()
        },
        expected(
            r#"select * from "wizard" where "wizard"."pet" = $1 and "wizard"."pet" is not null and "wizard"."pet" != $2"#,
            params!["Hedwig", "Scabbers"],
        ),
        expected(
            r#"select * from "wizard" where "wizard"."pet" = ? and "wizard"."pet" is not null and "wizard"."pet" != ?"#,
            params!["Hedwig", "Scabbers"],
        ),
    );
}

#[test]
fn an_expression_a_subquery_and_a_handle_stand_for_a_value() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select_all()
                .and_where(Wizard::NAME, "=", sql::val("Harry"))
                .and_where(
                    Wizard::HOUSE_ID,
                    "in",
                    db.select_from(House::TABLE)
                        .select(House::ID)
                        .and_where(House::NAME, "=", "Gryffindor"),
                )
                .and_where(Wizard::ID, "=", Wizard::HOUSE_ID)
                .compile()
        },
        expected(
            r#"select * from "wizard" where "wizard"."name" = $1 and "wizard"."house_id" in (select "house"."id" from "house" where "house"."name" = $2) and "wizard"."id" = "wizard"."house_id""#,
            params!["Harry", "Gryffindor"],
        ),
        expected(
            r#"select * from "wizard" where "wizard"."name" = ? and "wizard"."house_id" in (select "house"."id" from "house" where "house"."name" = ?) and "wizard"."id" = "wizard"."house_id""#,
            params!["Harry", "Gryffindor"],
        ),
    );
}

#[test]
fn a_string_on_the_left_takes_any_operand() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select_all()
                .and_where("wizard.id", "=", "not a number")
                .and_where(sql::ref_("wizard.name"), "=", 5)
                .compile()
        },
        expected(
            r#"select * from "wizard" where "wizard"."id" = $1 and "wizard"."name" = $2"#,
            params!["not a number", 5],
        ),
        expected(
            r#"select * from "wizard" where "wizard"."id" = ? and "wizard"."name" = ?"#,
            params!["not a number", 5],
        ),
    );
}

#[test]
fn a_join_over_two_handles_of_one_type() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .inner_join(House::TABLE, Wizard::HOUSE_ID, House::ID)
                .left_join(Spell::TABLE, Spell::ID, Wizard::ID)
                .select((Wizard::NAME, House::NAME))
                .and_where_ref(House::ID, "<>", Wizard::ID)
                .compile()
        },
        expected(
            r#"select "wizard"."name", "house"."name" from "wizard" inner join "house" on "wizard"."house_id" = "house"."id" left join "hogwarts"."spell" on "hogwarts"."spell"."id" = "wizard"."id" where "house"."id" <> "wizard"."id""#,
            params![],
        ),
        expected(
            r#"select "wizard"."name", "house"."name" from "wizard" inner join "house" on "wizard"."house_id" = "house"."id" left join "hogwarts"."spell" on "hogwarts"."spell"."id" = "wizard"."id" where "house"."id" <> "wizard"."id""#,
            params![],
        ),
    );
}

#[test]
fn strings_still_join_and_alias() {
    test_sql(
        |db| {
            db.select_from("wizard")
                .inner_join("house as h", "h.id", "wizard.house_id")
                .select_all()
                .and_where_ref("h.id", "=", "wizard.house_id")
                .compile()
        },
        expected(
            r#"select * from "wizard" inner join "house" as "h" on "h"."id" = "wizard"."house_id" where "h"."id" = "wizard"."house_id""#,
            params![],
        ),
        expected(
            r#"select * from "wizard" inner join "house" as "h" on "h"."id" = "wizard"."house_id" where "h"."id" = "wizard"."house_id""#,
            params![],
        ),
    );
}

#[test]
fn set_takes_a_value_of_the_column_type() {
    test_sql(
        |db| {
            db.update_table("wizard")
                .set(Wizard::NAME, "Hermione")
                .set(Wizard::PET, None::<String>)
                .set(Wizard::HOUSE_ID, 1)
                .set_expr(Wizard::BIRTH_YEAR, |eb| eb.ref_("wizard.id"))
                .and_where(Wizard::ID, "=", 7)
                .compile()
        },
        expected(
            r#"update "wizard" set "name" = $1, "pet" = $2, "house_id" = $3, "birth_year" = "wizard"."id" where "wizard"."id" = $4"#,
            params!["Hermione", Value::Null, 1, 7],
        ),
        expected(
            r#"update "wizard" set "name" = ?, "pet" = ?, "house_id" = ?, "birth_year" = "wizard"."id" where "wizard"."id" = ?"#,
            params!["Hermione", Value::Null, 1, 7],
        ),
    );
}

#[test]
fn a_conflict_target_is_bare_and_its_conditions_are_typed() {
    let build = |db: &kiseri::Kiseri| {
        db.insert_into("wizard")
            .values([("name", "Harry".into()), ("house_id", 1.into())])
            .on_conflict(|oc| {
                oc.columns((Wizard::NAME, Wizard::HOUSE_ID))
                    .and_where(Wizard::HOUSE_ID, ">", 0)
                    .do_update_set()
                    .set(Wizard::HOUSE_ID, 2)
                    .and_where_ref(Wizard::ID, "<", Wizard::HOUSE_ID)
            })
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"insert into "wizard" ("name", "house_id") values ($1, $2) on conflict ("name", "house_id") where "wizard"."house_id" > $3 do update set "house_id" = $4 where "wizard"."id" < "wizard"."house_id""#,
            params!["Harry", 1, 0, 2],
        ),
        expected(
            r#"insert into "wizard" ("name", "house_id") values (?, ?) on conflict ("name", "house_id") where "wizard"."house_id" > ? do update set "house_id" = ? where "wizard"."id" < "wizard"."house_id""#,
            params!["Harry", 1, 0, 2],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::OnConflict));
}

#[test]
fn insert_columns_are_bare() {
    test_sql(
        |db| {
            db.insert_into("wizard")
                .columns([Wizard::NAME])
                .expression(db.select_from(House::TABLE).select(House::NAME))
                .compile()
        },
        expected(r#"insert into "wizard" ("name") select "house"."name" from "house""#, params![]),
        expected(r#"insert into "wizard" ("name") select "house"."name" from "house""#, params![]),
    );
}
