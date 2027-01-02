# Glossary

Words this project uses in its own sense, for explaining them to a person. The source named in each row is authoritative; when it disagrees with this list, it wins.

## The library

| Term | Meaning here | Source |
| --- | --- | --- |
| Query builder | Method calls that build a query close to SQL. Nothing runs until you ask for it, for example with `execute` | `guide/query-builder/index.md` |
| Node tree, `RootNode` | The query as data, before it is SQL. Every dialect compiles the same tree | `crates/kiseri/src/operation_node/` |
| Compile | Turn the tree into a `CompiledQuery`: the SQL text and the parameters | `crates/kiseri/src/query_compiler/` |
| `compile_only()` | A dialect without a driver: it shows the SQL and cannot run it | `guide/query-builder/index.md` |
| Dialect | What a database needs: a compiler, an adapter, an introspector, and a driver | `guide/drivers/building/dialect.md` |
| Driver | The part that connects, runs statements, and returns rows | `guide/drivers/building/driver.md` |
| Adapter | States what the database supports, such as transactions around a migration, and how to take the migration lock | `guide/drivers/building/dialect.md` |
| Introspector | Reads the tables and columns a database has | `guide/schema/introspection.md` |
| Plugin | Changes the node tree before it compiles, or the rows after they return | `guide/plugins/index.md` |
| Parameter, bound value | A value sent apart from the SQL text (`$1`, `?`), so it is never read as SQL | `.agents/docs/rust.md` "SQL safety" |
| Immediate | A value written into the SQL text with escaping, where a database takes no parameter, as in most DDL | `.agents/docs/rust.md` |
| Raw SQL | SQL you write yourself through the `sql` module. Text built at run time must be marked with `AssertSqlSafe` | `guide/query-builder/raw-sql.md` |
| Typed layer | `#[derive(Table)]` structs that check names and value types. Optional, and it writes the same SQL | `guide/typed-queries/index.md` |
| Runtime-agnostic | The core needs no async runtime. A driver may need one | `README.md` "Why Kiseri" |
| Migration, batch | A schema change with its undo; a batch is the set one run applied, and what a rollback undoes | `guide/migrations/running.md` |
| Seed | A script that fills a database with data. It is not recorded, so it can run again | `guide/cli/seeds.md` |
| Runner | Your own binary that the CLI calls for Rust migrations, because the CLI cannot load them | `guide/migrations/rust.md` |
| Transaction pooler | A proxy such as PgBouncer that can give each transaction another connection, so session state is lost | `guide/drivers/official/postgres.md` |

## The project

| Term | Meaning here | Source |
| --- | --- | --- |
| Kysely | The TypeScript query builder Kiseri follows, read at one fixed commit | `.agents/docs/research/kysely.md` |
| K row (`K219`) | One recorded difference from Kysely | `.agents/docs/architecture.md` "Differences with Kysely" |
| D record (`D75`) | One design decision, with the options turned down | `.agents/docs/architecture.md` "Decisions" |
| Ledger | The plans, issues, roadmap, handovers, and audits kept for agents, each with a number. An `issue-<n>` file is not a GitHub issue | `.agents/docs/index.md` |
| Conformance suite | The behavior tests every driver must pass | `crates/kiseri-conformance/` |
| Gate | `just verify`: format, check, Clippy, tests, docs, and the dependency check | `.agents/docs/shape.md` "Commands" |
| MSRV | The oldest Rust that compiles the crates: `rust-version` in `Cargo.toml` | `Cargo.toml` |
| `Breaking:` | A release note for a change that needs you to edit your code. Before 1.0 it raises the minor number | `.agents/docs/rules.md` "Compatibility before 1.0" |
| `Since v<x.y.z>.` | The release that first ships an item | rustdoc |
