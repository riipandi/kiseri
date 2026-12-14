---
title: A transaction in a closure
description: "Run queries in a transaction with the transaction method: Ok commits, Err rolls back, and the call returns the closure's value."
---

# A transaction in a closure

:::warning Unreleased
Transactions work in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The snippets use the `wizard` and `owl` tables and the `db` from [the setup on the overview](/guide/transactions), and run inside an `async fn` that returns `kiseri::Result<()>`.

`transaction` takes an async closure. It begins a transaction, runs the closure with a handle to it, and ends it for you: `Ok` commits and `Err` rolls back. The call returns the closure's value or its error.

```rust
let id = db
    .transaction(async |trx| {
        let harry = trx
            .insert_into("wizard")
            .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
            .returning("id")
            .execute_take_first_or_throw()
            .await?;
        let id: i64 = harry.get("id")?;
        trx.insert_into("owl")
            .values([("name", "Hedwig".into()), ("wizard_id", id.into())])
            .execute_result()
            .await?;
        Ok::<_, Error>(id)
    })
    .await?;
println!("wizard {id} has an owl");
```

```text
wizard 1 has an owl
```

`trx` starts queries the way `db` does: `trx.select_from(..)`, `trx.insert_into(..)`, and so on, and every one of them runs on the transaction's connection. The closure's error type must implement `From<kiseri::Error>`, so `?` works on every Kiseri call. Closures need Rust 1.85 or later, and Kiseri itself needs 1.100. When the closure ends in `Ok(..)`, Rust cannot infer the error type, so annotate it, as `Ok::<_, Error>(id)` does above.

A failure rolls everything back. The second insert breaks the unique constraint on `owl.name`, so the first one goes too:

```rust
let result = db
    .transaction(async |trx| {
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        trx.insert_into("owl").values([("name", "Errol".into())]).execute_result().await?;
        Ok::<_, Error>(())
    })
    .await;
println!("{}", result.unwrap_err());
let errol = db.select_from("owl").select(["name"]).and_where("name", "=", "Errol").execute().await?;
println!("{} rows named Errol", errol.len());
```

```text
database error: UNIQUE constraint failed: owl.name (code 2067)
0 rows named Errol
```

Your own error type works when it converts from `kiseri::Error`. Returning it rolls back:

```rust
#[derive(Debug)]
enum SortingError {
    Database(Error),
    TooBrave,
}

impl From<Error> for SortingError {
    fn from(error: Error) -> Self {
        Self::Database(error)
    }
}

let result: Result<(), SortingError> = db
    .transaction(async |trx| {
        trx.insert_into("owl").values([("name", "Pigwidgeon".into())]).execute_result().await?;
        Err(SortingError::TooBrave)
    })
    .await;
println!("{result:?}");
```

```text
Err(TooBrave)
```

An error from beginning or committing the transaction converts into the closure's error type the same way.
