---
title: Typed queries
description: Derive Table to get table and column handles that every builder takes in place of a string, a filter that rejects a value of the wrong type at compile time, and the same struct as a row.
---

# Typed queries

:::warning Unreleased
Typed queries work in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

A table and a column are strings in the [query builder](/guide/query-builder), so a typo or a value of the wrong type is an error from the database when the query runs. The typed layer is opt-in and builds the same queries: `#[derive(Table)]` on a struct gives you a handle for the table and one for each column, and the builders accept a handle wherever they accept a name. A handle knows the Rust type of its column, so a filter with the wrong kind of value does not compile.

It checks what you write, not what you select. There is no result type inferred from the columns you pick: you choose the struct that reads the rows, as with [`FromRow`](/guide/running-queries/from-row).

The snippets use `compile_only()` to show the SQL, and run inside a function that returns `kiseri::Result<()>`. [`sqlite-typed-queries`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-typed-queries) runs the same calls against a database.

## Derive a table

Turn on the `macros` feature of `kiseri`, import the derive from `kiseri::table`, and put it on a struct with named fields, one field per column:

```rust
use kiseri::table::Table;

#[derive(Debug, Table)]
struct House {
    id: i64,
    name: String,
}

#[derive(Debug, Table)]
struct Wizard {
    #[kiseri(generated)]
    id: i64,
    first_name: String,
    last_name: String,
    house_id: Option<i64>,
    year: i64,
}
```

The derive writes these items on `Wizard`:

| Item | What it is |
| --- | --- |
| `Wizard::TABLE` | The handle of the table, `"wizard"`. The table name is the struct name in snake case and is never pluralized (`WizardHouse` is `wizard_house`) |
| `Wizard::FIRST_NAME` | The handle of a column, one constant per field in upper case. Its value type is the field's type |
| `FromRow` | The struct reads a row, so `execute_as::<Wizard>()` works. Do not derive `FromRow` as well |
| `NewWizard`, `WizardPatch` | Structs for [inserts and updates](/guide/typed-queries/writes) |

The attributes of [`FromRow`](/guide/running-queries/from-row#attributes) work here (`rename`, `rename_all`, `default`, `flatten`, `try_from`, `json`). Three more are for the table:

| Attribute | Where | Effect |
| --- | --- | --- |
| `table = "name"` | struct | The table name, when it is not the struct name in snake case |
| `schema = "name"` | struct | The schema, written before the table: `"hogwarts"."wizard"` |
| `generated`, `db_default`, `updatable` | field | What the database fills in, for the [insert and update structs](/guide/typed-queries/writes) |

The struct cannot be generic, and a field named `table` is an error because `TABLE` is the table's own handle: name the field otherwise and keep the column with `#[kiseri(rename = "table")]`. The constants have the struct's visibility.

## Handles in a query

A handle goes where a table or a column name goes: `select_from`, `select`, `and_where`, `order_by`, `group_by`, and the rest. A column handle writes its table too (`"wizard"."year"`, with the schema when the struct names one), because a handle is as likely to appear in a join as in a single-table query:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from(Wizard::TABLE)
    .select((Wizard::FIRST_NAME, Wizard::LAST_NAME))
    .and_where(Wizard::YEAR, ">=", 5)
    .order_by(Wizard::FIRST_NAME)
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "wizard"."first_name", "wizard"."last_name" from "wizard" where "wizard"."year" >= $1 order by "wizard"."first_name"
[I64(5)]
```

## A value of the wrong type

`Wizard::YEAR` holds an `i64`, so `and_where` accepts what converts to one without loss (an `i32` or an integer literal) and nothing else. A text for a number is a compile error, not a database error at run time:

```rust
// error[E0277]: the trait bound `&str: OperandFor<i64>` is not satisfied
db.select_from(Wizard::TABLE)
    .select_all()
    .and_where(Wizard::YEAR, ">=", "five");
```

The accepted values of each column type are a fixed list. A `String` column takes `&str` and `String`; a nullable column (`Option<i64>`) takes the value, `None`, or `Some`; `in` takes a list or an array; and an [expression or a subquery](/guide/query-builder/expressions) fits a column of any type. A column of a type beyond the list, such as a newtype, does not compile as a filter target: read it through `try_from`, or filter with a string.

## Joins

Two handles in a join must hold the same type. The nullable foreign key meets the key it points at, so `Option<i64>` joins `i64`:

```rust
let query = db
    .select_from(Wizard::TABLE)
    .inner_join(House::TABLE, Wizard::HOUSE_ID, House::ID)
    .select((Wizard::FIRST_NAME, House::NAME))
    .and_where(House::NAME, "=", "Gryffindor")
    .compile()?;

println!("{}", query.sql);
```

```text
select "wizard"."first_name", "house"."name" from "wizard" inner join "house" on "wizard"."house_id" = "house"."id" where "house"."name" = $1
```

Joining two columns of different types does not compile:

```rust
// error[E0277]: the trait bound `String: ComparableWith<i64>` is not satisfied
db.select_from(Wizard::TABLE)
    .inner_join(House::TABLE, Wizard::YEAR, House::NAME);
```

A handle can sit next to a string or an expression in `and_where_ref` and in a join, and then nothing is checked.

## Read rows into the struct

The same struct is the row. On an instance with a driver, `execute_as` reads every column of the table into it:

```rust
let wizards = db
    .select_from(Wizard::TABLE)
    .select_all()
    .and_where(Wizard::YEAR, ">=", 5)
    .execute_as::<Wizard>()
    .await?;
```

`Wizard::column_names()` lists the column names in field order, and `Wizard::table_name()` and `Wizard::schema_name()` read the names back.

## Strings still work

A string where a handle would go behaves as it always did, and accepts any value:

```rust
let query = db
    .select_from("wizard as w")
    .select("w.first_name")
    .and_where("w.year", "=", "five")
    .compile()?;

println!("{}", query.sql);
```

```text
select "w"."first_name" from "wizard" as "w" where "w"."year" = $1
```

This is also the way to reach a table under an alias. A handle names its table and never an alias, so a query that aliases a table writes its columns as strings. The write statements `insert_into`, `update_table`, `delete_from`, and `merge_into` take a handle or a name, not an aliased expression.

## Generate the structs

You do not have to write the structs by hand. [`kiseri schema:generate`](/guide/cli/schema) reads your database and writes one `#[derive(Table)]` struct for each table and view.

## What it does not do

- **No inferred result type.** `select((Wizard::FIRST_NAME, House::NAME))` still returns rows you read by name or into a struct of your choice.
- **No aliased handles.** See [Strings still work](#strings-still-work).
- **`having`, `case`, `eb.cmp`, `JoinBuilder::on`, and the `merge` branches** take a handle as a reference but do not check the value's type.

The full list is on [Limitations](/guide/limitations#query-builder).
