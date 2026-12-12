# kiseri-postgres

PostgreSQL driver for [kiseri](https://crates.io/crates/kiseri), built on [`tokio-postgres`](https://crates.io/crates/tokio-postgres) and [`deadpool-postgres`](https://crates.io/crates/deadpool-postgres). It needs the tokio runtime.

> **Status:** runs queries. Cancellation and transactions arrive with the executor's next change. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## What it holds

- `PostgresDriver::connect(url)` builds a pool without TLS (a query waits at most five seconds for a free connection, then fails with `Error::ConnectionBusy`); `PostgresDriver::from_pool(pool)` takes a `deadpool_postgres::Pool` you built, with your own TLS connector, size, and timeouts.
- Parameters bind by the type the server reports: an `i64` reaches `int2`, `int4`, or `int8` with a range check, an `f64` reaches `float4`, `float8`, or `numeric`, and text reaches every text type and enums.
- Results decode in binary by column type. A column type with no `Value` (an array, an interval) is an `Error::Decode` naming the column; cast it in the query (`col::text`). A `numeric` comes back as its exact decimal text.
- Server errors map to `DatabaseError` kinds by SQLSTATE (unique, foreign key, not null, check) with the constraint and table; `PostgresError` gives the rest of the server's fields.
- `stream_query` reads a portal inside a transaction, `chunk_size` rows at a time.
- Features `json`, `uuid`, and `jiff` bind and decode those `Value` variants as `json` and `jsonb`, `uuid`, `date`, `time`, `timestamp`, and `timestamptz`.

The SQL itself is compiled by `kiseri`; this crate only executes it.

```rust
use kiseri::Kiseri;
use kiseri::dialect::postgres::PostgresDialect;
use kiseri_postgres::PostgresDriver;

let driver = PostgresDriver::connect("postgres://kiseri:kiseri@localhost:5432/kiseri_test")?;
let db = Kiseri::new(PostgresDialect::new(driver));
let wizards = db.select_from("wizard").select_all().where_("house_id", "=", 1).execute().await?;
```

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
