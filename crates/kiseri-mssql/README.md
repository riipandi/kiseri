# kiseri-mssql

Run [Kiseri](https://crates.io/crates/kiseri) on SQL Server. This release holds the SQL Server dialect: the query compiler, the adapter, and the introspector. The driver comes later in the same release line.

> **Status:** early development. The dialect compiles SQL Server 2022 and 2025 SQL and has no driver yet, so it can compile queries but not run them.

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

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
