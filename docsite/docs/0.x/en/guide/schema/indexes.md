---
title: Indexes
description: "Create and drop indexes with create_index and drop_index: unique, partial, and expression indexes."
---

# Indexes

The snippets use the `db` of [the overview](/guide/schema), an in-memory SQLite database, and run inside an `async fn` that returns `kiseri::Result<()>`.

```rust
db.schema()
    .create_table("wizard")
    .add_column_with("id", "integer", |column| column.primary_key())
    .add_column("first_name", "text")
    .add_column("last_name", "text")
    .add_column("wand", "text")
    .execute()
    .await?;

db.schema()
    .create_index("wizard_last_name_idx")
    .on("wizard")
    .columns(["last_name", "first_name"])
    .execute()
    .await?;

db.schema()
    .drop_index("wizard_last_name_idx")
    .if_exists()
    .execute()
    .await?;
```

`create_index` also has `unique`, `if_not_exists`, `nulls_not_distinct`, `column_expr` for an expression, `using` for an index type on Postgres, and `and_where` for a partial index. The condition of `and_where` is written into the SQL, like a default. This snippet compiles for Postgres with a `compile_only()` dialect and runs nothing:

```rust
use kiseri::{Kiseri, sql};
use kiseri_postgres::PostgresDialect;

let pg = Kiseri::new(PostgresDialect::compile_only());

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
