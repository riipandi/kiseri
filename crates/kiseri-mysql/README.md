# kiseri-mysql

Run [Kiseri](https://crates.io/crates/kiseri) on MySQL and MariaDB. It brings the MySQL and MariaDB dialects and a driver built on [`mysql_async`](https://crates.io/crates/mysql_async) with a connection pool of its own. The driver runs on tokio.

> **Status:** early development (v0.3.0 is the first release of this crate). It is usable, and its tests run against real MySQL 8.4 and 9.7 and MariaDB 10.11, 11.4, and 11.8 servers, but it has not been proven in production yet.

## Install

```sh
cargo add kiseri kiseri-mysql
```

## Quick usage

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let driver = MysqlDriver::connect("mysql://kiseri:kiseri@localhost:3306/kiseri_test")?;
let db = Kiseri::new(MysqlDialect::new(driver));
// Or let Kiseri read from the server whether it is MySQL or MariaDB:
// let db = Kiseri::new(kiseri_mysql::connect("mysql://kiseri:kiseri@localhost:3306/kiseri_test").await?);
let wizards = db.select_from("wizard").select_all().and_where("house_id", "=", 1).execute().await?;
```

## What you can rely on

- A connection pool is built in, and a query waits only a few seconds for a free connection before it fails. See the [MySQL driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/mysql).
- A clause that your server cannot run, such as `returning` on MySQL, `for share` on MariaDB, or `on conflict`, fails when the query compiles, not when the server rejects it. See the [limitations](https://riipandi.github.io/kiseri/guide/limitations).
- Transactions support isolation levels and savepoints, and a transaction you drop is rolled back. See [transactions](https://riipandi.github.io/kiseri/guide/transactions).
- Large results stream in chunks, and a query you drop is killed on the server. See [streaming](https://riipandi.github.io/kiseri/guide/running-queries/streams) and [cancellation](https://riipandi.github.io/kiseri/guide/operations/cancellation).

## Features

- `driver` (default): the driver. Turn it off to get the dialect alone, which pulls in no database client.
- `tls`: encrypted connections, with TLS 1.2 and 1.3. Ask for them with `require_ssl=true` in the URL.
- `json`, `uuid`, `jiff`: store JSON, UUID, and date and time values.

```toml
# The dialect alone, for compile-only use:
kiseri-mysql = { version = "0.3", default-features = false }
```

## Learn more

- The [MySQL driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/mysql), the [MariaDB driver guide](https://riipandi.github.io/kiseri/guide/drivers/official/mariadb), and the [Kiseri docs](https://riipandi.github.io/kiseri/).
- [API reference](https://docs.rs/kiseri-mysql) on docs.rs.
- The [migrations guide](https://riipandi.github.io/kiseri/guide/migrations) explains what a migration does on MySQL, where DDL cannot be rolled back.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
