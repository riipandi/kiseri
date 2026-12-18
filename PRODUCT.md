# Product

## Purpose

Kiseri is a runtime-agnostic, database-agnostic SQL query builder for Rust: you write queries in a shape close to SQL, the library compiles them correctly for your database, and nothing runs that you did not ask for.

## Users

- Rust developers who want to write SQL-shaped queries without string concatenation and without an ORM.
- Teams coming from Kysely who want the same mental model in a Rust service.
- Projects that run on more than one database (SQLite, Turso, libSQL, or Postgres) and need one query to compile for each.

## Principles

- **Kysely first.** Kysely's API names and behavior are the default. A difference has a reason, and the reason is written down.
- **SQL stays visible.** Every query can be compiled and inspected without a database. There are no implicit queries, lazy loading, or identity maps.
- **Safe by construction.** Values are always bound as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.
- **Dialects are plugins, not forks.** One query tree compiles to SQLite, Turso, libSQL, and Postgres. Adding a driver never means copying the compiler.
- **Untyped works, typed is opt-in.** The dynamic builder is complete on its own. The typed layer, `#[derive(Table)]` structs that you write or generate from the schema, checks a filter's value type and builds the same queries.

## Out of scope

- An ORM: relations, change tracking, and model lifecycles.
- Compile-time checking of handwritten SQL strings (SQLx's `query!` already does this well).
- Databases beyond SQLite and Postgres in v0.1.0. Turso and libSQL ship in v0.2.0, then MySQL and MariaDB (v0.3.0), DuckDB (v0.4.0), MSSQL (v0.5.0), ClickHouse (v0.6.0), and Neon (v0.7.0).
