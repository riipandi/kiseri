---
title: Insert and update structs
description: The NewWizard and WizardPatch structs that #[derive(Table)] writes, and the attributes that say which columns the database fills in.
---

# Insert and update structs

:::warning Unreleased
Typed queries work in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

Besides the handles, `#[derive(Table)]` writes two structs for a struct `Wizard`, so an insert or an update is a value of a type, not a list of name and value pairs. They have the visibility of `Wizard`, and derive `Debug`, `Clone`, and `PartialEq` (the patch also `Default`), so the field types need those too. The snippets use the `Wizard` of [Typed queries](/guide/typed-queries#derive-a-table), with `year` marked `#[kiseri(db_default)]`.

```rust
use kiseri::table::Table;

#[derive(Debug, Table)]
struct Wizard {
    #[kiseri(generated)]
    id: i64,
    first_name: String,
    last_name: String,
    house_id: Option<i64>,
    #[kiseri(db_default)]
    year: i64,
}
```

## Insert

`NewWizard` is one row to insert. It has a field for every column except the `generated` ones, and `values` takes one, or a `Vec` or an array of them:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .insert_into(Wizard::TABLE)
    .values(vec![
        NewWizard { first_name: "Harry".into(), last_name: "Potter".into(), house_id: Some(1), year: Some(5) },
        NewWizard { first_name: "Hermione".into(), last_name: "Granger".into(), house_id: Some(1), year: None },
    ])
    .compile()?;

println!("{}", query.sql);
```

```text
insert into "wizard" ("first_name", "last_name", "house_id", "year") values ($1, $2, $3, $4), ($5, $6, $7, default)
```

A `db_default` field is an `Option` in `NewWizard`, and `None` means "the column's default". In a one-row insert the column is left out; among several rows that differ, it is written as `default`. SQLite writes that `default` as `null`, so on SQLite a `not null` column with a default needs a value in every row of a multi-row insert, or one insert per row. On a nullable column the field is an `Option<Option<_>>`, where `Some(None)` writes `null`.

## Update

`WizardPatch` holds the columns to change. Every field is an `Option`: `None` leaves the column alone and `Some` writes it, and on a nullable column `Some(None)` writes `null`. `set_from` takes it:

```rust
let query = db
    .update_table(Wizard::TABLE)
    .set_from(WizardPatch { year: Some(6), house_id: Some(None), ..Default::default() })
    .and_where(Wizard::LAST_NAME, "=", "Potter")
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
update "wizard" set "house_id" = $1, "year" = $2 where "wizard"."last_name" = $3
[Null, I64(6), Text("Potter")]
```

A patch with no `Some` field has nothing to set, and `compile()` returns `Error::EmptyUpdate` before the database sees anything.

## The attributes

| Attribute | Effect on `NewWizard` | Effect on `WizardPatch` |
| --- | --- | --- |
| none | A required field of the column's type | An `Option` of that type |
| `#[kiseri(generated)]` | The field is left out: the database writes the column (an identity, a serial, or a computed column) | Left out |
| `#[kiseri(generated, updatable)]` | Left out | An `Option` field: the column is generated on insert, and you may change it |
| `#[kiseri(db_default)]` | An `Option` field; `None` leaves the column to its default | An `Option` of the type |

`generated` and `db_default` exclude each other. `default` is not the attribute for this: on a `FromRow` or `Table` struct it means `Default::default()` when the column is missing from the row. A `try_from` field holds its source type in both structs, and a `json` field holds a `serde_json::Value` that you serialize, because an insert cannot fail halfway.

## The traits behind them

`NewWizard` implements `IntoRow` and `WizardPatch` implements `IntoAssignments`, both public items of `kiseri`. A `Vec` or an array of `IntoRow` values is `IntoRows`, which `values` takes. You can implement the traits for a struct of your own that is not derived.
