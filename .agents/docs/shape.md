# Shape

updated: 2026-12-12T18:12:15+07:00

Layout, toolchain, and commands. Verified against the tree on the date above.

## Layout

| Path | What it is |
| --- | --- |
| `Cargo.toml` | Workspace root: `members = ["crates/*"]`, shared `[workspace.package]` (one version for every crate), `[workspace.lints]`, `[workspace.dependencies]`. |
| `crates/kiseri/` | Core library: the query tree, the builders, the default compiler and the SQLite and Postgres compilers and adapters, and `Kiseri` with compile-only dialects (module map below). Not written yet: schema builders, introspectors, the driver, connection, and executor, plugins, the migrator. `tests/` holds the SQL expectations. |
| `crates/kiseri-sqlite/` | SQLite driver on `rusqlite`. Scaffold only. |
| `crates/kiseri-macros/` | Proc macros (`proc-macro = true`): `FromRow`, `migrations!`. Scaffold only. |
| `crates/kiseri-turso/` | Turso driver on `turso`. Scaffold only; deferred until SQLite and Postgres are done. |
| `crates/kiseri-libsql/` | libSQL driver on `libsql` (remote Turso Cloud). Scaffold only; deferred. |
| `crates/kiseri-postgres/` | Postgres driver on `tokio-postgres`. Scaffold only. |
| `crates/kiseri-cli/` | The `kiseri` binary (`[[bin]] name = "kiseri"`, `doc = false`); a `kiseri_cli` library target is planned (reusable commands). Prints its version; no commands yet. `[package.metadata.binstall]` points cargo-binstall at the release archives. |
| `crates/*/README.md` | Each crate's crates.io page (`readme = "README.md"`). Links are absolute (crates.io, GitHub) because crates.io does not resolve paths outside the package. |
| `examples/` | Runnable examples, one crate each (`example-<folder>`, `publish = false`). None yet; `examples/README.md` holds the convention. The first example adds `"examples/*"` to the workspace `members`: Cargo fails on a member glob that matches nothing. |
| `container/compose.yaml` | Local test databases: Postgres (`kiseri`/`kiseri`, databases `kiseri_test` and `kiseri_dev`, port `${PGSQL_PORT:-5432}`). Adapted from saka's `compose-dev.yaml`, Postgres only. |
| `packaging/homebrew/kiseri.rb` | Formula template; the release workflow fills it and pushes it to `riipandi/homebrew-tap`. |
| `crates/AGENTS.md` | Must-knows for every crate. |
| `.agents/docs/` | Agent docs (this ledger). `.agents/skills/` holds the project skills; `.claude/skills` links there. |
| `.github/workflows/` | `ci-rust.yml` (gate job, Postgres job), `release.yml` (archives, GitHub Release, Homebrew tap, crates.io), `ci-markdown.yml` (rumdl), `cleanup.yml` (PR caches). `.github/actions/setup-sdk-rust` installs the toolchain and restores both caches. |

## The `kiseri` crate

`crates/kiseri/src/`:

| Path | What it holds |
| --- | --- |
| `lib.rs` | Crate doc, module declarations, and the re-exports that form the public surface. |
| `kiseri.rs` | `Kiseri`: `new(impl Dialect)`, `Deref` to `QueryCreator`; the front page doc test. |
| `query_creator.rs` | `QueryCreator`: `select_from`, `insert_into`, `update_table`, `delete_from`. |
| `query_builder/` | `SelectQueryBuilder`, `InsertQueryBuilder`, `UpdateQueryBuilder`, `DeleteQueryBuilder`, the `where_` macro, `QueryContext` (shared compiler and adapter), `keep` (first stored error). |
| `expression/` | `Expression` and `ExpressionBuilder` (the argument of `where_expr` and `having_expr`). |
| `raw_builder/` | The `sql` module: `raw`, `id`, `ref_`, `table`, `lit`, `val`, `join`, `AssertSqlSafe`, `IntoRawSql`. |
| `parser/` | Strings and Rust values into nodes: tables and aliases, references, select items, binary operations, values, `IntoOperand`, `IntoReference`, `IntoNames`, `IntoRows`, `IntoOrderBy`. |
| `operation_node/` | One file per node kind, `RootNode`, `ExpressionNode`, `OperationNodeTransformer`, `OperationNodeVisitor`, `Op`. |
| `query_compiler/` | `QueryCompiler`, `DefaultQueryCompiler` (the hooks), `CompiledQuery`. |
| `dialect/` | The `Dialect` and `DialectAdapter` traits; `postgres/` and `sqlite/` each hold the dialect, adapter, and compiler. |
| `value.rs`, `error.rs`, `query_id.rs` | `Value`, `Error` and `Result`, `QueryId`. |

`crates/kiseri/tests/` has `common/mod.rs` (`test_sql` and friends) and one file per Kysely test file: `select`, `where`, `join`, `order_by`, `group_by`, `having`, `insert`, `update`, `delete`, `raw_sql`, `sql_injection`, `sanitize_identifiers` (`rust.md`, "Tests").

## Toolchain

- Rust `1.100.0`, pinned in `rust-toolchain.toml` (components `clippy`, `rustfmt`); `rust-version = "1.100"`; edition 2024; resolver 3.
- `rustfmt.toml`: `max_width = 120`, imports and modules reordered.
- Profiles: `dev` keeps line tables only (faster links, smaller cache entries); `dist` (thin LTO, one codegen unit, stripped) builds the release archives.
- Local tools: `just`; `kache` (required by the `justfile`, which sets `RUSTC_WRAPPER=kache`; `KACHE=false just …` runs plain cargo; `just cache-stats` and `just cache-explain` inspect it); optional `rumdl`, `cargo-deny`, `cargo-nextest` (used by `just test` when installed), `cargo-hack`.

## Commands

| Gate | Command | Notes |
| --- | --- | --- |
| Format | `just format` / `just format-check` | rustfmt and rumdl |
| Check | `just check` | `cargo check --workspace --all-targets` |
| Lint | `just lint` | clippy, `-D warnings` (so `missing_docs` fails) |
| Test | `just test` | unit, SQL snapshots, SQLite (bundled) |
| SQLite and Turso | `just test-sqlite` | `kiseri-sqlite` and `kiseri-turso` suites |
| Postgres | `just test-pg` | needs `DATABASE_URL` (`.env.example`); runs ignored tests too |
| Docs | `just doc` | rustdoc, `-D warnings` |
| Supply chain | `just deny` | `cargo deny check` |
| Features | `just hack` | `cargo hack --each-feature`, once crates have features |
| All | `just verify` | format-check, check, lint, test, doc, deny |
| Containers | `just compose-up`, `compose-down`, `compose-psql`, `compose-logs`, `compose-cleanup` | Postgres for `just test-pg`; `compose-up` waits for the health check |
| CLI | `just run <args>`, `just build`, `just install` | run, build with `dist`, install to `~/.cargo/bin` |

## CI

- `ci-rust.yml`: fmt, clippy, nextest, doctests, docs, and `cargo deny` on ubuntu, then the `kiseri-postgres` suite against a `postgres:18` service container with `--include-ignored`. Both jobs compile through kache (`setup-sdk-rust`): its store is S3 when the `KACHE_S3_*` variables and secrets are set, the GitHub Actions cache otherwise; caches save only on the default branch. Build scripts bypass kache.
- `release.yml`, on a `vX.Y.Z` tag: checks the tag against `[workspace.package] version` and reads the `CHANGELOG.md` section; builds `kiseri-X.Y.Z-<target>.tar.gz` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` (Linux through `cargo zigbuild` at glibc 2.17; no kache); publishes the GitHub Release with the archives, their `.sha256`, and `kiseri.rb`; pushes `Formula/kiseri.rb` to `riipandi/homebrew-tap` with `HOMEBREW_TAP_TOKEN`; runs `cargo publish --workspace` with `CARGO_REGISTRY_TOKEN`. A job whose secret is unset logs a notice and succeeds.
