---
title: Schema builders
description: "Create, alter, and drop tables and indexes from Rust, and read a database's tables and columns: the builders, and the pages for each."
---

# Schema builders

`db.schema()` starts the statements that change a database's structure: `create_table`, `alter_table`, `drop_table`, `create_index`, and `drop_index`. They work like the query builders. A builder takes `self` and returns the next one, `compile()` gives the SQL, and `execute()` runs it.

The snippets in this section run inside an `async fn` that returns `kiseri::Result<()>`, on an in-memory SQLite database. A snippet that shows Postgres or MySQL says so. To change a schema as part of a release, put these calls in a [migration](/guide/migrations).

```rust
use kiseri::Kiseri;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
```

| Page | Read it when |
| --- | --- |
| [Tables](/guide/schema/tables) | You create, alter, or drop a table, pick data types and defaults, see the compiled SQL, or run DDL in a transaction |
| [Indexes](/guide/schema/indexes) | You create or drop an index, make it unique, partial, or an expression index |
| [Read the schema](/guide/schema/introspection) | You list the tables, views, and columns a database holds |

## What is not here yet

The builders cover tables and indexes. Views, schemas, custom types, and comments are on the [roadmap](/guide/roadmap#not-scheduled-yet); until then, run that SQL as a [raw statement](/guide/query-builder/raw-sql#run-a-statement), write it in a [SQL migration](/guide/migrations/sql) file, which sends each statement as written, or run it with [`kiseri sql`](/guide/cli/sql). `modify_column`, `add_index`, and `unsigned` are MySQL options that compile once its dialect arrives in v0.3.0: see [MySQL columns](/guide/schema/tables#mysql-columns) and [MySQL indexes](/guide/schema/indexes#mysql-indexes). SQLite and Postgres refuse them with `UnsupportedClause`. SQL Server only options are left out.
