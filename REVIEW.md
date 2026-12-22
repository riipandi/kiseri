# Review instructions

Kiseri builds and runs SQL for other people's applications. Failure here means a value or a name reaching the database as SQL text, data written or lost without an error, or a connection returned to the pool in a bad state. Treat each of these as Important.

## What to check

- **SQL safety.** A value is bound as a parameter, and an identifier goes through the dialect's quoting. A raw SQL helper says so in its name and its doc.
- **Dropped futures.** In driver, pool, transaction, and migrator code, follow what happens to the connection, the transaction, and the migration lock when the caller drops the future at each await.
- **Every dialect.** A change to the default compiler or a shared node reaches SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, and SQL Server. Name the dialect it breaks or leaves without a snapshot test.
- **Secrets.** An error, a `Debug`, or a log never carries a password, a token, a connection string, or a duplicate-key value.
- **Public API and emitted SQL.** A change to either that the pull request does not mention is Important, even when the code is right.
- **Kysely.** Behavior that differs from Kysely has its row in `.agents/docs/architecture.md`, "Differences with Kysely".

## How to report

- A claim about behavior names a file and a line, and the input that makes it fail.
- If a bug is part of a pattern, say so, so every case gets fixed.
- Skip `Cargo.lock`, snapshot formatting, and anything rustfmt, clippy, rumdl, or `cargo deny` already checks.
- Style and naming are nits. Report five at most.
- Decisions recorded in `.agents/docs/architecture.md` and the test credentials in `.env.example`, `compose.yaml`, and CI are settled; do not report them.
