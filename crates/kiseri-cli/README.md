# kiseri-cli

The `kiseri` command for [Kiseri](https://crates.io/crates/kiseri): migrations, seeds, and one-off queries.

> **Status:** v0.1.0, the first release, in early and active development. It is usable, and its tests run against real SQLite and Postgres databases, but it has not been proven in production yet.

## Install

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Every channel installs the same binary, `kiseri`.

## Commands

Commands are grouped as `<group>:<verb>`. Every command takes `-c, --config <FILE>`, `-D, --dir <DIR>`, `--env-file <FILE>`, and `--database-url <URL>`.

| Command | What it does |
| --- | --- |
| `kiseri init` | Write `kiseri.toml` and an empty `migrations/` folder |
| `kiseri completions <shell>` | Print a shell completion script |
| `kiseri migration:create <name>` | Write a migration file (`--timestamp`, `--rust`) |
| `kiseri migration:run` | Apply every pending migration (`--seed`, `--allow-unordered`, `--ignore-checksum`) |
| `kiseri migration:rollback` | Roll back the last batch, `--step N`, or `--to <name>` |
| `kiseri migration:reset` | Roll back every migration |
| `kiseri migration:fresh` | Drop every table and view, then run every migration (`--seed`) |
| `kiseri migration:status` | List every migration with its state |
| `kiseri migration:fix` | Renumber timestamp migrations into the sequence |
| `kiseri seed:create <name>`, `kiseri seed:run` | Write SQL or Rust (`--rust`) seeds and run them (`--only <name>`) |
| `kiseri schema:generate` | Write a `#[derive(Table)]` struct for every table and view to `[schema] output` (`--output <file>`, or `--stdout`) |
| `kiseri database:create`, `database:drop`, `database:reset` | Create, drop, or rebuild the database |
| `kiseri sql "<query>"` | Run one statement; `--json` prints the rows as an array of objects |

The database comes from `--database-url`, `database_url` in `kiseri.toml`, or `DATABASE_URL` in the environment or a `.env` file, in that order. `migration:reset`, `migration:fresh`, `database:drop`, and `database:reset` ask you to type the database name before they touch a remote Postgres server; `--force` skips the question. A folder with Rust migrations goes to your own binary, set in `[migrations] runner`, which calls `kiseri_cli::run`.

Every command works on SQLite and Postgres, and with the `turso` and `libsql` features on Turso files and libSQL servers over `http://` (`libsql://` and `https://` are refused until the CLI carries a TLS connector). The CLI connects to Postgres in plain text, so use it against a local server, through an SSH tunnel, or inside a private network; a URL with `sslmode=require` fails.

## As a library

The crate is a library too: its clap types and `execute` let your own CLI take these commands, and `kiseri_cli::run` is the entry point of a Rust migration runner.

## Documentation

- [CLI guide](https://riipandi.github.io/kiseri/guide/cli): every flag, the `kiseri.toml` keys, and the limits.
- [API reference](https://docs.rs/kiseri-cli).

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
