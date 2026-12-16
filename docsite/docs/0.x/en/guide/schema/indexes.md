---
title: Indexes
description: "Create and drop indexes with create_index and drop_index: unique, partial, expression, and concurrent indexes."
---

# Indexes

:::warning Unreleased
The schema builders work in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The snippets use the `db` of [the overview](/guide/schema), an in-memory SQLite database, and run inside an `async fn` that returns `kiseri::Result<()>`.

```rust
db.schema()
    .create_index("student_last_name_idx")
    .on("student")
    .columns(["last_name", "first_name"])
    .execute()
    .await?;

db.schema()
    .drop_index("student_last_name_idx")
    .if_exists()
    .execute()
    .await?;
```

`create_index` also has `unique`, `if_not_exists`, `nulls_not_distinct`, `column_expr` for an expression, `using` for an index type on Postgres, and `and_where` for a partial index. The condition of `and_where` is written into the SQL, like a default:

```rust
let query = pg
    .schema()
    .create_index("wizard_wand_idx")
    .if_not_exists()
    .unique()
    .on("wizard")
    .column("wand")
    .and_where("wand", "is not", sql::raw("null"))
    .compile()?;
println!("{}", query.sql);
```

```text
create unique index if not exists "wizard_wand_idx" on "wizard" ("wand") where "wand" is not null
```

`drop_index` takes `if_exists` and `cascade`. Postgres creates an index without blocking writes with `create index concurrently`, which the builder does not write. Run that statement from a [migration that opts out of its transaction](/guide/migrations/sql#statements-that-cannot-run-in-a-transaction).
