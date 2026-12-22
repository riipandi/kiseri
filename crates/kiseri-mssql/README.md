# kiseri-mssql

Run [Kiseri](https://crates.io/crates/kiseri) on SQL Server 2022 and 2025. The crate holds the SQL Server dialect (the query compiler, the adapter, and the introspector) and a driver on [tiberius](https://crates.io/crates/tiberius).

> **Status:** early development.

## Install

```sh
cargo add kiseri kiseri-mssql
```

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_mssql::MssqlDialect;

let db = Kiseri::new(MssqlDialect::compile_only());
let query = db
    .select_from("wizard")
    .select(["first_name", "last_name"])
    .and_where("house_id", "=", 1)
    .order_by("last_name")
    .limit(10)
    .compile()?;
assert_eq!(
    query.sql,
    "select [first_name], [last_name] from [wizard] where [house_id] = @P1 \
     order by [last_name] offset 0 rows fetch next @P2 rows only"
);
```

To run the queries, join the driver to the dialect inside a tokio runtime. The connection string is a `mssql://` URL or an ADO string; a certificate the system does not trust needs `trust_server_certificate=true`:

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect("mssql://harry:password@localhost:1433/hogwarts?trust_server_certificate=true")?;
let db = Kiseri::new(MssqlDialect::new(driver));
let wizards = db.select_from("wizard").select_all().execute().await?;
```

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
