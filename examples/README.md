# Examples

Runnable programs that show kiseri against a real database. There are no example crates yet. The SQLite examples, from a first query to migrations, are Cargo examples of `kiseri-sqlite`: see [`crates/kiseri-sqlite/examples/`](../crates/kiseri-sqlite/examples/README.md).

## Layout

Each example is its own small crate, so it can depend on exactly the driver it shows:

```text
examples/
  sqlite-wizards/      kiseri + kiseri-sqlite
    Cargo.toml
    src/main.rs
  postgres-wizards/    kiseri + kiseri-postgres
```

- Name the folder for what it shows (`sqlite-wizards`, `postgres-transactions`), and name the package `example-<folder>`.
- Set `publish = false`, inherit the workspace fields, and set `[lints] workspace = true`.
- Depend on the kiseri crates by path (`kiseri = { path = "../../crates/kiseri" }`).
- Sample data comes from Harry Potter and Dan Brown's novels: a `wizard`, `house`, `spell`, or `artifact` table.
- A Postgres example reads `DATABASE_URL` and expects the database from `compose.yaml` at the repository root.

The first example also adds `"examples/*"` to `members` in the root `Cargo.toml`. Cargo fails on a member glob that matches no folder, which is why it is not there yet.

Run one with:

```sh
cargo run -p example-sqlite-wizards
```
