---
title: One connection without a transaction
description: Pin one connection with the connection method so queries share session state without a transaction.
---

# One connection without a transaction

:::warning Unreleased
Transactions work in the repository on SQLite and Postgres. Nothing is released yet, and names and signatures can change before v0.1.0. See [Installation](/guide/installation#try-the-library).
:::

The snippets use the `wizard` and `owl` tables and the `db` from [the setup on the overview](/guide/transactions), and run inside an `async fn` that returns `kiseri::Result<()>`.

`connection` runs a closure on one connection and gives it back afterwards. The queries share the session, so a `set` command, a temporary table, or an advisory lock stays visible to the next query, and they run one at a time:

```rust
let rows = db
    .connection(async |conn| conn.select_from("owl").select(["name"]).execute().await)
    .await?;
println!("{} owls", rows.len());
```

```text
2 owls
```
