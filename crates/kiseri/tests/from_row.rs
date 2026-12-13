//! `#[derive(FromRow)]`: one test per attribute, over rows built by hand.

#![cfg(feature = "macros")]

use kiseri::{Error, FromRow, Row, Value};

fn row(columns: &[&str], values: Vec<Value>) -> Row {
    Row::new(columns.iter().map(|c| c.to_string()).collect::<Vec<_>>().into(), values)
}

#[derive(Debug, PartialEq, FromRow)]
struct Wizard {
    id: i64,
    first_name: String,
    house: Option<String>,
}

#[test]
fn reads_each_field_from_the_column_of_the_same_name() {
    let row = row(
        &["house", "id", "first_name", "extra"],
        vec![Value::Null, Value::I64(7), Value::from("Luna"), Value::I64(0)],
    );
    assert_eq!(
        Wizard::from_row(&row).unwrap(),
        Wizard {
            id: 7,
            first_name: "Luna".into(),
            house: None
        }
    );
}

#[test]
fn a_missing_or_mistyped_column_names_the_column() {
    let missing = row(&["id", "first_name"], vec![Value::I64(1), Value::from("Neville")]);
    assert!(matches!(Wizard::from_row(&missing), Err(Error::ColumnNotFound { column }) if column == "house"));

    let mistyped = row(
        &["id", "first_name", "house"],
        vec![Value::from("one"), Value::from("Neville"), Value::Null],
    );
    assert!(matches!(Wizard::from_row(&mistyped), Err(Error::Decode { column, .. }) if column == "id"));
}

#[derive(Debug, PartialEq, FromRow)]
struct Renamed {
    #[kiseri(rename = "house_name")]
    house: String,
    r#type: String,
}

#[test]
fn rename_picks_the_column_and_raw_identifiers_lose_their_prefix() {
    let row = row(&["house_name", "type"], vec![Value::from("Ravenclaw"), Value::from("Seeker")]);
    assert_eq!(
        Renamed::from_row(&row).unwrap(),
        Renamed {
            house: "Ravenclaw".into(),
            r#type: "Seeker".into()
        }
    );
}

macro_rules! rename_all_case {
    ($name:ident, $rule:literal, $first:literal, $second:literal) => {
        #[test]
        fn $name() {
            #[derive(Debug, PartialEq, FromRow)]
            #[kiseri(rename_all = $rule)]
            struct Cased {
                first_name: String,
                house_id: i64,
            }
            let row = row(&[$first, $second], vec![Value::from("Robert"), Value::I64(1)]);
            assert_eq!(
                Cased::from_row(&row).unwrap(),
                Cased {
                    first_name: "Robert".into(),
                    house_id: 1
                }
            );
        }
    };
}

rename_all_case!(rename_all_snake_case, "snake_case", "first_name", "house_id");
rename_all_case!(rename_all_lowercase, "lowercase", "first_name", "house_id");
rename_all_case!(rename_all_uppercase, "UPPERCASE", "FIRST_NAME", "HOUSE_ID");
rename_all_case!(rename_all_camel_case, "camelCase", "firstName", "houseId");
rename_all_case!(rename_all_pascal_case, "PascalCase", "FirstName", "HouseId");
rename_all_case!(
    rename_all_screaming_snake_case,
    "SCREAMING_SNAKE_CASE",
    "FIRST_NAME",
    "HOUSE_ID"
);
rename_all_case!(rename_all_kebab_case, "kebab-case", "first-name", "house-id");

#[test]
fn rename_wins_over_rename_all() {
    #[derive(Debug, PartialEq, FromRow)]
    #[kiseri(rename_all = "camelCase")]
    struct Cased {
        first_name: String,
        #[kiseri(rename = "house_id")]
        house_id: i64,
    }
    let row = row(&["firstName", "house_id"], vec![Value::from("Robert"), Value::I64(1)]);
    assert!(Cased::from_row(&row).is_ok());
}

#[derive(Debug, PartialEq, FromRow)]
struct Defaulted {
    name: String,
    #[kiseri(default)]
    owl: String,
    #[kiseri(default)]
    year: i64,
}

#[test]
fn default_fills_a_missing_column_only() {
    let missing = row(&["name"], vec![Value::from("Hedwig")]);
    assert_eq!(
        Defaulted::from_row(&missing).unwrap(),
        Defaulted {
            name: "Hedwig".into(),
            owl: String::new(),
            year: 0
        }
    );

    let present = row(
        &["name", "owl", "year"],
        vec![Value::from("Harry"), Value::from("Hedwig"), Value::I64(1980)],
    );
    assert_eq!(Defaulted::from_row(&present).unwrap().owl, "Hedwig");

    // A column that is there but has the wrong type is an error, not a default.
    let mistyped = row(&["name", "year"], vec![Value::from("Harry"), Value::from("1980")]);
    assert!(matches!(Defaulted::from_row(&mistyped), Err(Error::Decode { column, .. }) if column == "year"));
}

#[derive(Debug, Default, PartialEq, FromRow)]
struct Wand {
    wood: String,
    core: String,
}

#[derive(Debug, PartialEq, FromRow)]
struct Owner {
    name: String,
    #[kiseri(flatten)]
    wand: Wand,
}

#[test]
fn flatten_reads_the_inner_struct_from_the_same_row() {
    let row = row(
        &["name", "wood", "core"],
        vec![
            Value::from("Harry"),
            Value::from("holly"),
            Value::from("phoenix feather"),
        ],
    );
    assert_eq!(
        Owner::from_row(&row).unwrap(),
        Owner {
            name: "Harry".into(),
            wand: Wand {
                wood: "holly".into(),
                core: "phoenix feather".into()
            }
        }
    );
    let partial = row_without_core();
    assert!(matches!(Owner::from_row(&partial), Err(Error::ColumnNotFound { column }) if column == "core"));
}

fn row_without_core() -> Row {
    row(&["name", "wood"], vec![Value::from("Harry"), Value::from("holly")])
}

#[test]
fn flatten_with_default_falls_back_when_the_inner_columns_are_missing() {
    #[derive(Debug, Default, PartialEq, FromRow)]
    struct Pet {
        #[kiseri(default)]
        owl: String,
    }
    #[derive(Debug, PartialEq, FromRow)]
    struct Student {
        name: String,
        #[kiseri(flatten, default)]
        wand: Wand,
        #[kiseri(flatten)]
        pet: Pet,
    }
    let row = row(&["name"], vec![Value::from("Draco")]);
    let student = Student::from_row(&row).unwrap();
    assert_eq!(student.wand, Wand::default());
    assert_eq!(student.pet, Pet::default());
}

#[derive(Debug, PartialEq, FromRow)]
struct Student {
    #[kiseri(try_from = "i64")]
    year: u8,
    #[kiseri(try_from = "i64")]
    house_id: u16,
}

#[test]
fn try_from_reads_the_source_type_then_converts() {
    let ok = row(&["year", "house_id"], vec![Value::I64(5), Value::I64(2)]);
    assert_eq!(Student::from_row(&ok).unwrap(), Student { year: 5, house_id: 2 });

    // The column fits i64 but not u8: the conversion error names the column.
    let big = row(&["year", "house_id"], vec![Value::I64(300), Value::I64(2)]);
    assert!(matches!(
        Student::from_row(&big),
        Err(Error::Decode { column, message }) if column == "year" && message.contains("too large")
    ));

    // A column that is not an i64 fails before the conversion runs.
    let text = row(&["year", "house_id"], vec![Value::from("five"), Value::I64(2)]);
    assert!(matches!(Student::from_row(&text), Err(Error::Decode { column, .. }) if column == "year"));
}

#[cfg(feature = "json")]
mod json {
    use super::*;

    #[derive(Debug, PartialEq, FromRow)]
    struct Spellbook {
        title: String,
        #[kiseri(json)]
        spells: Vec<String>,
        #[kiseri(json)]
        notes: Option<Vec<String>>,
        #[kiseri(json)]
        raw: serde_json::Value,
    }

    #[test]
    fn json_decodes_a_json_or_text_column() {
        let from_json = row(
            &["title", "spells", "notes", "raw"],
            vec![
                Value::from("Standard Book of Spells"),
                Value::from(serde_json::json!(["Lumos", "Nox"])),
                Value::Null,
                Value::from(serde_json::json!({"grade": 1})),
            ],
        );
        assert_eq!(
            Spellbook::from_row(&from_json).unwrap(),
            Spellbook {
                title: "Standard Book of Spells".into(),
                spells: vec!["Lumos".into(), "Nox".into()],
                notes: None,
                raw: serde_json::json!({"grade": 1}),
            }
        );

        // SQLite hands JSON back as text.
        let from_text = row(
            &["title", "spells", "notes", "raw"],
            vec![
                Value::from("Hogwarts: A History"),
                Value::from(r#"["Accio"]"#),
                Value::from(r#"["Reparo"]"#),
                Value::from("null"),
            ],
        );
        let book = Spellbook::from_row(&from_text).unwrap();
        assert_eq!(book.spells, ["Accio"]);
        assert_eq!(book.notes, Some(vec!["Reparo".to_string()]));
    }

    #[test]
    fn json_errors_name_the_column_and_do_not_echo_the_data() {
        let wrong_shape = row(
            &["title", "spells", "notes", "raw"],
            vec![
                Value::from("Hogwarts: A History"),
                Value::from(r#"{"secret": 1}"#),
                Value::Null,
                Value::Null,
            ],
        );
        let Err(Error::Decode { column, message }) = Spellbook::from_row(&wrong_shape) else {
            panic!("expected a decode error");
        };
        assert_eq!(column, "spells");
        assert!(!message.contains("secret"));

        // A SQL NULL is JSON null: an error for a type that is not an Option.
        let null = row(
            &["title", "spells", "notes", "raw"],
            vec![Value::from("x"), Value::Null, Value::Null, Value::Null],
        );
        assert!(matches!(Spellbook::from_row(&null), Err(Error::Decode { column, .. }) if column == "spells"));
    }
}

#[test]
fn generics_and_where_clauses_pass_through() {
    #[derive(Debug, PartialEq, FromRow)]
    struct Pair<T: kiseri::FromValue> {
        first: T,
        second: T,
    }
    let row = row(&["first", "second"], vec![Value::I64(1), Value::I64(2)]);
    assert_eq!(Pair::<i64>::from_row(&row).unwrap(), Pair { first: 1, second: 2 });
}
