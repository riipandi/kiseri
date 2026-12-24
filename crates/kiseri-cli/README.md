# kiseri-cli

The `kiseri` command for [Kiseri](https://crates.io/crates/kiseri): run migrations and seeds, create or drop a database, and try a query from your terminal.

> **Status:** v0.8.0, in early and active development. It is usable, and its tests run against real SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse databases, but it has not been proven in production yet.

## Install

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Every channel installs the same binary, `kiseri`.

## Commands

Commands are grouped as `<group>:<verb>`.

- `kiseri init` sets up a project with a config file and a migrations folder.
- `kiseri migration:create`, `migration:run`, `migration:rollback`, and `migration:status` write, apply, undo, and list migrations. `migration:reset`, `migration:fresh`, and `migration:fix` start over or tidy the sequence.
- `kiseri seed:create` and `seed:run` write and run seed data.
- `kiseri schema:generate` writes a typed struct for every table and view.
- `kiseri database:create`, `database:drop`, and `database:reset` manage the database itself.
- `kiseri sql "<query>"` runs one statement, and can print the rows as JSON.
- `kiseri completions <shell>` prints a shell completion script.

## What to know

- The database address comes from a flag, the config file, or the environment, in that order. It works on SQLite, Postgres, MySQL, MariaDB, and SQL Server (`mssql://`), and with features on Turso files, libSQL servers over plain HTTP, DuckDB files, and ClickHouse (`clickhouse://` and `clickhouses://`); the release builds leave out the `duckdb` and `clickhouse` features.
- Commands that destroy data ask you to confirm before they touch a remote Postgres, MySQL, MariaDB, SQL Server, or ClickHouse server.
- The command speaks TLS to Postgres, MySQL, and MariaDB; a SQL Server URL takes `encrypt` and `trust_server_certificate`. For Postgres the URL's `sslmode` decides: `prefer` is the default, and only `verify-ca` and `verify-full` check the certificate. `sslrootcert=<path>` adds the root certificate of a private authority.
- Rust migrations run through your own small binary, which can also take these commands as a library.

## Learn more

- The [CLI guide](https://riipandi.github.io/kiseri/guide/cli) lists every flag and config key, and the [Kiseri docs](https://riipandi.github.io/kiseri/) cover the rest.
- [API reference](https://docs.rs/kiseri-cli) on docs.rs.
- [Examples](https://riipandi.github.io/kiseri/guide/examples): `cli-migrate-runner` shows a runner binary for Rust migrations and seeds.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
