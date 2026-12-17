---
title: One connection without a transaction
description: Pin one connection with the connection method so queries share session state without a transaction.
---

# One connection without a transaction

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
