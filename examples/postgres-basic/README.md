# Postgres basic

The first steps on Postgres: connect, then, inside one transaction, create a table with the schema builder, insert rows, and select them into a struct. The transaction is rolled back at the end, so the database is left as it was found; the table is temporary, so it cannot clash with one you already have. It is the Postgres counterpart of [`sqlite-basic`](../sqlite-basic/README.md). Read [`src/main.rs`](src/main.rs) top to bottom.

It reads the connection string from `DATABASE_URL`. Without it, the example prints a line and exits with status 0, so it never fails a build or a pipeline that has no database. `docker compose up` (`just compose-up`) starts the Postgres that `.env.example` points at.

```sh
DATABASE_URL=postgres://kiseri:kiseri@localhost:5432/kiseri_test cargo run -p example-postgres-basic
```

Output:

```text
sql: select "id", "first_name", "last_name", "wand" from "wizard" order by "id"
1: Harry Potter, wand: Some("Holly and phoenix")
2: Hermione Granger, wand: Some("Vine and dragon")
3: Neville Longbottom, wand: None
```

Without `DATABASE_URL`:

```text
skipped: set DATABASE_URL to run this example against Postgres
```
