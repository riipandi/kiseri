---
title: Decode rows into a struct
description: Derive FromRow to decode rows into your own struct, and the attributes that rename, default, or convert a field.
---

# Decode rows into a struct

:::warning Unreleased
Running queries works in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The snippets use the `house` and `wizard` tables and the `db` from [the overview](/guide/running-queries); `run_statement` is the helper from [A schema to run against](/guide/running-queries#a-schema-to-run-against). They run inside an `async fn` that returns `kiseri::Result<()>`.

Turn on the `macros` feature of `kiseri` and derive `FromRow`. Each field is read from the column of the same name with `Row::get`:

```rust
use kiseri::FromRow;

#[derive(Debug, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
    wand: Option<String>,
}

let wizards = db
    .select_from("wizard")
    .select(["first_name", "last_name", "wand"])
    .order_by("first_name")
    .execute_as::<Wizard>()
    .await?;
println!("{wizards:?}");

let riddle = db
    .select_from("wizard")
    .select(["first_name", "last_name", "wand"])
    .and_where("last_name", "=", "Riddle")
    .execute_take_first_or_throw_as::<Wizard>()
    .await;
println!("{riddle:?}");
```

```text
[Wizard { first_name: "Draco", last_name: "Malfoy", wand: None }, Wizard { first_name: "Harry", last_name: "Potter", wand: Some("Holly") }, Wizard { first_name: "Hermione", last_name: "Granger", wand: None }]
Err(NoResult)
```

The derive works on structs with named fields. A tuple struct, an enum, or a union is a compile error.

## Attributes

`#[kiseri(...)]` changes how a column is read. One attribute goes on the struct:

| Attribute | Effect |
| --- | --- |
| `rename_all = "camelCase"` | Maps every field name to a column name by a rule: `snake_case`, `lowercase`, `UPPERCASE`, `camelCase`, `PascalCase`, `SCREAMING_SNAKE_CASE`, or `kebab-case` |

The rest go on a field:

| Attribute | Effect |
| --- | --- |
| `rename = "column"` | Reads this column instead of the field name. It wins over `rename_all` |
| `default` | Uses `Default::default()` when the column is missing from the row. A column that is there but does not decode still fails |
| `try_from = "i64"` | Reads the column as that type, then converts with `TryFrom`. A failed conversion is `Error::Decode` |
| `json` | Reads a JSON column and deserializes it into the field's type, which must implement `serde::Deserialize`. Needs the `json` feature. A SQL `null` reads as JSON `null`, so an `Option` field gets `None` |
| `flatten` | Reads the field from the same row with its own `FromRow`, taking no column of its own |

`flatten` can combine only with `default`. `json`, `try_from`, and `flatten` exclude each other.

```rust
use kiseri::FromRow;
use serde::Deserialize;

#[derive(Debug, FromRow)]
struct Wand {
    wood: String,
    core: String,
}

#[derive(Debug, Deserialize)]
struct Spell {
    name: String,
}

#[derive(Debug, FromRow)]
#[kiseri(rename_all = "camelCase")]
struct Student {
    first_name: String,
    #[kiseri(rename = "houseName")]
    house: String,
    #[kiseri(default)]
    owl: String,
    #[kiseri(try_from = "i64")]
    year: u8,
    #[kiseri(json)]
    spells: Vec<Spell>,
    #[kiseri(flatten)]
    wand: Wand,
}

run_statement(
    &driver,
    "create table student (firstName text, houseName text, year integer, spells text, wood text, core text)",
)
.await?;
db.insert_into("student")
    .values([
        ("firstName", "Hermione".into()),
        ("houseName", "Gryffindor".into()),
        ("year", 5.into()),
        ("spells", r#"[{"name": "Alohomora"}]"#.into()),
        ("wood", "Vine".into()),
        ("core", "Dragon heartstring".into()),
    ])
    .execute_result()
    .await?;

let students = db.select_from("student").select_all().execute_as::<Student>().await?;
println!("{students:?}");
```

```text
[Student { first_name: "Hermione", house: "Gryffindor", owl: "", year: 5, spells: [Spell { name: "Alohomora" }], wand: Wand { wood: "Vine", core: "Dragon heartstring" } }]
```

Here `first_name` reads the column `firstName`, and `owl` takes `String::default()` because the table has no such column. This snippet needs `kiseri` with `macros` and `json`, and `serde` with its `derive` feature.
