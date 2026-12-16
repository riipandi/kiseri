//! `#[derive(Table)]`: the handles, the `Table` impl, and the `FromRow` impl it writes, for SQLite and
//! Postgres. Kysely has no counterpart; these cases assert kiseri's own output.

#![cfg(feature = "macros")]

#[macro_use]
mod common;

use kiseri::table::Table;
use kiseri::{FromRow, Row, Value};

use common::{expected, test_sql};

#[derive(Debug, PartialEq, Table)]
struct Wizard {
    id: i64,
    first_name: String,
    #[kiseri(rename = "house")]
    house_id: Option<i64>,
    #[kiseri(try_from = "i64")]
    year: u8,
}

#[derive(Table)]
#[kiseri(table = "spell", schema = "hogwarts", rename_all = "camelCase")]
#[allow(dead_code)]
struct HogwartsSpell {
    spell_id: i64,
    incantation_text: Option<String>,
}

#[derive(Debug, PartialEq, Table)]
#[allow(dead_code)]
struct OwlPost {
    id: i64,
    #[kiseri(flatten)]
    wizard: Wizard,
    #[kiseri(default)]
    note: String,
}

fn row(columns: &[&str], values: Vec<Value>) -> Row {
    Row::new(columns.iter().map(|c| c.to_string()).collect::<Vec<_>>().into(), values)
}

#[test]
fn the_table_takes_its_name_from_the_struct_in_snake_case() {
    assert_eq!(Wizard::table_name(), "wizard");
    assert_eq!(Wizard::schema_name(), None);
    assert_eq!(OwlPost::table_name(), "owl_post");
    assert_eq!(Wizard::column_names(), ["id", "first_name", "house", "year"]);
}

#[test]
fn attributes_set_the_table_the_schema_and_the_column_names() {
    assert_eq!(HogwartsSpell::table_name(), "spell");
    assert_eq!(HogwartsSpell::schema_name(), Some("hogwarts"));
    assert_eq!(HogwartsSpell::column_names(), ["spellId", "incantationText"]);
}

#[test]
fn a_flattened_field_has_no_handle_and_no_column() {
    assert_eq!(OwlPost::column_names(), ["id", "note"]);
}

#[test]
fn handles_write_qualified_references_in_a_query() {
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select((Wizard::FIRST_NAME, Wizard::HOUSE_ID))
                .and_where(Wizard::ID, ">", 2)
                .and_where(Wizard::HOUSE_ID, "=", 3)
                .order_by(Wizard::FIRST_NAME)
                .compile()
        },
        expected(
            r#"select "wizard"."first_name", "wizard"."house" from "wizard" where "wizard"."id" > $1 and "wizard"."house" = $2 order by "wizard"."first_name""#,
            params![2, 3],
        ),
        expected(
            r#"select "wizard"."first_name", "wizard"."house" from "wizard" where "wizard"."id" > ? and "wizard"."house" = ? order by "wizard"."first_name""#,
            params![2, 3],
        ),
    );
}

#[test]
fn a_handle_of_a_table_with_a_schema_writes_the_schema() {
    test_sql(
        |db| {
            db.select_from(HogwartsSpell::TABLE)
                .select(HogwartsSpell::SPELL_ID)
                .and_where(HogwartsSpell::INCANTATION_TEXT, "=", "Expelliarmus")
                .compile()
        },
        expected(
            r#"select "hogwarts"."spell"."spellId" from "hogwarts"."spell" where "hogwarts"."spell"."incantationText" = $1"#,
            params!["Expelliarmus"],
        ),
        expected(
            r#"select "hogwarts"."spell"."spellId" from "hogwarts"."spell" where "hogwarts"."spell"."incantationText" = ?"#,
            params!["Expelliarmus"],
        ),
    );
}

#[test]
fn a_try_from_handle_holds_the_type_the_column_is_read_as() {
    // `year` is a `u8` in the struct and an `i64` in the column, so an `i64` fits and a `u8` does too.
    test_sql(
        |db| {
            db.select_from(Wizard::TABLE)
                .select_all()
                .and_where(Wizard::YEAR, ">=", 5_i64)
                .and_where(Wizard::YEAR, "<", 7_u8)
                .compile()
        },
        expected(
            r#"select * from "wizard" where "wizard"."year" >= $1 and "wizard"."year" < $2"#,
            params![5, 7],
        ),
        expected(
            r#"select * from "wizard" where "wizard"."year" >= ? and "wizard"."year" < ?"#,
            params![5, 7],
        ),
    );
}

#[test]
fn the_derive_implements_from_row_with_the_same_column_names() {
    let wizard = Wizard::from_row(&row(
        &["id", "first_name", "house", "year"],
        vec![Value::I64(1), Value::from("Harry"), Value::Null, Value::I64(5)],
    ))
    .unwrap();
    assert_eq!(
        wizard,
        Wizard {
            id: 1,
            first_name: "Harry".into(),
            house_id: None,
            year: 5
        }
    );
    let owl = OwlPost::from_row(&row(
        &["id", "first_name", "house", "year"],
        vec![Value::I64(9), Value::from("Luna"), Value::I64(4), Value::I64(4)],
    ))
    .unwrap();
    assert_eq!((owl.id, owl.wizard.first_name.as_str(), owl.note.as_str()), (9, "Luna", ""));
}
