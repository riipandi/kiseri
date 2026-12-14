# Shape

updated: 2026-12-14T13:20:43+07:00

Layout, toolchain, and commands. Verified against the tree on the date above.

## Layout

| Path | What it is |
| --- | --- |
| `Cargo.toml` | Workspace root: `members = ["crates/*"]`, shared `[workspace.package]` (one version for every crate), `[workspace.lints]`, `[workspace.dependencies]`. |
| `crates/kiseri/` | Core library: the query tree, the builders, the default compiler and the SQLite and Postgres compilers and adapters, and `Kiseri` (module map below). The driver contracts, the executor, rows, transactions, streams, cancellation, and the `tracing` events are in; `kiseri-sqlite` and `kiseri-postgres` run queries, and a `compile_only()` dialect only compiles. The schema builders, the introspectors, and the migrator (`Migrator`, `Migration`) are in. Not written yet: plugins. `tests/` holds the SQL expectations. |
| `crates/kiseri-sqlite/` | SQLite driver on `rusqlite` (bundled). `driver.rs` (`SqliteDriver`, the single-connection gate, the acquire timer, the chunk stream), `worker.rs` (binding, decoding, `run_query`, `run_stream`; runs on the worker thread), `oneshot.rs` and `channel.rs` (waker-based reply and bounded row channels), `error.rs` (`SqliteError`, extended-code mapping), `sync.rs`. `driver.rs` also holds the transaction commands, the drop-rollback, and `abort_query` (the interrupt thread). `tests/` holds `execute.rs`, `connection.rs`, `stream.rs`, `values.rs`, and `transaction.rs` (transactions, savepoints, streams through `Kiseri`, cancellation) over a wizard, house, and spell seed in `common/mod.rs`, plus `schema.rs` (each schema builder on in-memory SQLite), `introspect.rs`, `migration.rs` (the Migrator suite), and `migrations_macro.rs` (`migrations!` over the fixture folder `tests/migrations`: one SQL and two Rust migrations). Features `json`, `uuid`, `jiff` forward to `kiseri`. `lib.rs` also includes the root `README.md` as a doc test (`#[cfg(doctest)]`), so the front page example runs against an in-memory database; `tokio` is a dev-dependency for that `main` only. |
| `crates/kiseri-macros/` | Proc macros (`proc-macro = true`): `#[derive(FromRow)]` (`src/from_row.rs`) and `migrations!` (`src/migrations.rs`, reads a folder at compile time and mounts the Rust files with `#[path]`). On `syn` 3 (feature `full`), `quote`, and `proc-macro2`; depends on no kiseri crate. |
| `crates/kiseri-turso/` | Turso driver on `turso`. Scaffold only; deferred until SQLite and Postgres are done. |
| `crates/kiseri-libsql/` | libSQL driver on `libsql` (remote Turso Cloud). Scaffold only; deferred. |
| `crates/kiseri-postgres/` | Postgres driver on `tokio-postgres` and `deadpool-postgres`: `driver.rs` (`PostgresDriver`, the pooled connection, the portal stream), `bind.rs` (`ToSql for Value` by server type), `decode.rs` (binary rows into `Value`s), `error.rs` (`PostgresError`, SQLSTATE kinds). Features `json`, `uuid`, `jiff` forward to `kiseri` and to the native `tokio-postgres` types. `driver.rs` also holds the transaction commands, `spawn_cleanup`, and `abort`. `tests/postgres.rs`, `tests/transaction.rs`, `tests/schema.rs`, `tests/introspect.rs`, and `tests/migration.rs` (the Migrator against a real database, including the advisory lock and `create index concurrently`; its tests take turns through a static mutex) run against `DATABASE_URL` (ignored by default; `just test-pg` runs them with `--all-features`) over the per-test schema in `tests/common/mod.rs`. |
| `crates/kiseri-cli/` | The `kiseri_cli` library and the `kiseri` binary (`[[bin]] name = "kiseri"`, `doc = false`, `main` calls `kiseri_cli::main()`). `cli.rs` (`Cli`, `GlobalArgs`, `Command`, `MigrationCommand`, `SeedCommand`, `DatabaseCommand`), `config.rs` (`kiseri.toml` shape, the `init` template), `context.rs` (`Context`: discovery, `.env`, `${VAR}`, the database URL; `context/tests.rs`), `dotenv.rs` (the `.env` parser), `url.rs` (scheme dispatch, `mask_url`, `PostgresAddress` for the guard), `execute.rs` (`execute`, `init`, completions), `guard.rs` (the confirmation of a destructive command), `database.rs` (the `database:` commands and the dropping half of `migration:fresh`), `session.rs` (a connection plus DDL run through the dialect's compiler, and a list of statements run in one transaction), `seed.rs` (the `seed:` commands and the seeds `--seed` runs), `sql.rs` (`kiseri sql`: the text table and the JSON), `runner.rs` (the hand-off of Rust migrations to `[migrations] runner`, and the shell-style split of it), `migration/` (the `migration:` commands: `mod.rs` runs and prints, `create.rs` templates and versions, `fix.rs` renumbering, `files.rs` the folder listing), `error.rs` (`CliError`). `tests/migration.rs` runs the built binary against SQLite files under the temp dir, `tests/database.rs` the `database:` commands and `migration:fresh` on SQLite files, `tests/seed.rs` the seeds, `tests/sql.rs` `kiseri sql`, `tests/rust_migrations.rs` the runner hand-off with `examples/migrate.rs` (a binary that calls `kiseri_cli::run` with `Migration::rust` entries) as the runner, `tests/postgres.rs` the same commands against scratch Postgres databases (ignored; `just test-pg`), `tests/common/mod.rs` holds the scratch project and database. Features `postgres` and `sqlite`, both default, gate the driver crates. Every command runs: `init`, `completions`, and the `migration:`, `seed:`, and `database:` commands and `sql`, and Rust migrations go to the runner. `[package.metadata.binstall]` points cargo-binstall at the release archives. |
| `crates/*/README.md` | Each crate's crates.io page (`readme = "README.md"`). Links are absolute (crates.io, GitHub) because crates.io does not resolve paths outside the package. |
| `examples/` | Runnable examples, one crate each (`example-<folder>`, `publish = false`). None yet; `examples/README.md` holds the convention. The first example adds `"examples/*"` to the workspace `members`: Cargo fails on a member glob that matches nothing. |
| `compose.yaml` | Local test databases (`docker compose` finds it at the root, so the `compose-*` recipes pass no `-f`): Postgres (`kiseri`/`kiseri`, databases `kiseri_test` and `kiseri_dev`, port `${PGSQL_PORT:-5432}`). Adapted from saka's `compose-dev.yaml`, Postgres only. |
| `packaging/docker/Dockerfile` | The `kiseri` CLI image: builds `kiseri-cli` with the `dist` profile on `rust:<version>-slim-trixie`, runs on distroless `cc-debian13` as `nonroot`, `WORKDIR /work`, entrypoint `kiseri`. `.dockerignore` keeps the context to the sources. Built by `just docker-build`; not published by CI. |
| `docsite/` | The website: an Rspress 2 project (`rspress.config.ts`, `package.json` with a committed `pnpm-lock.yaml`, `docs/` for the pages). `base` is `/kiseri/` (GitHub Pages project site, no custom domain); `pnpm build` writes `docsite/doc_build/`. Human docs live in `docsite/docs/`: the landing page and `guide/`. Pages mark unbuilt API "Planned". Theme: `docsite/theme/` (`index.tsx` wraps Rspress's `Layout` with a custom home page in `Home.tsx`; `index.css` maps the brand tokens onto the `--rp-*` variables and styles the docs; `home.css` styles the home page). Fonts are self-hosted from `@fontsource-variable/geom` (text) and `@fontsource-variable/jetbrains-mono` (code), both pinned exactly. `theme/` is not type-checked (`tsconfig.json` covers `docs/` and the config; checking it needs `@types/react`). Brand assets: `docsite/brand/` holds the source SVGs and `README.md` (mark, colors, clear space, do and don't); `docsite/docs/public/` serves the logo, favicons, web manifest, app icons, and the Open Graph image, and `rspress.config.ts` wires them (`icon`, `logo`, `head`). |
| `packaging/homebrew/kiseri.rb` | Formula template; the release workflow fills it and pushes it to `riipandi/homebrew-tap`. |
| `crates/AGENTS.md` | Must-knows for every crate. |
| `.agents/docs/` | Agent docs (this ledger). `.agents/skills/` holds the project skills; `.claude/skills` links there. |
| `.github/workflows/` | `ci-rust.yml` (gate job, Postgres job), `release.yml` (archives, GitHub Release, Homebrew tap, crates.io), `ci-markdown.yml` (rumdl), `docsite.yml` (docsite build and Pages deploy), `cleanup.yml` (PR caches). `.github/actions/setup-sdk-rust` installs the toolchain and restores both caches. |

## The `kiseri` crate

`crates/kiseri/src/`:

| Path | What it holds |
| --- | --- |
| `lib.rs` | Crate doc, module declarations, and the re-exports that form the public surface. |
| `kiseri.rs` | `Kiseri`: `new(impl Dialect)`, `log_parameters` (feature `tracing`), `Deref` to `QueryCreator`; the front page doc test. |
| `query_creator.rs` | `QueryCreator`: `select_from`, `insert_into`, `update_table`, `delete_from`, `schema`, `introspection`. |
| `schema/` | `SchemaModule` (`create_table`, `alter_table`, `drop_table`, `create_index`, `drop_index`) and the builders, the column and constraint builders, and the `compile_methods` macro that gives each `compile()` and `execute()`. |
| `introspection/` | `DatabaseIntrospector`, `Introspection`, `DatabaseMetadataOptions`, `SchemaMetadata`, `TableMetadata`, `ColumnMetadata`, and `query` (runs a statement the crate wrote itself). |
| `migration/` | `Migration` and its file-name and checksum code (`migration.rs`), `sql_parser.rs` (the `-- +kiseri` markers, and `split_statements`, the same splitter for a script with no markers), `source.rs` (`read_sql_dir`), `Migrator` (`migrator.rs`), `MigrationError`, and the results (`MigrationResult`, `MigrationInfo`, `MigrationStatus`, `MigrationState`). |
| `query_builder/` | `SelectQueryBuilder`, `InsertQueryBuilder`, `UpdateQueryBuilder`, `DeleteQueryBuilder`, the `where_` macro, `QueryContext` (shared compiler, adapter, and driver; runs a compiled query), the execute methods, `InsertResult`, `UpdateResult`, `DeleteResult`, `keep` (first stored error). |
| `expression/` | `Expression` and `ExpressionBuilder` (the argument of `where_expr` and `having_expr`). |
| `raw_builder/` | The `sql` module: `raw`, `id`, `ref_`, `table`, `lit`, `val`, `join`, `AssertSqlSafe`, `IntoRawSql`. |
| `parser/` | Strings and Rust values into nodes: tables and aliases, references, select items, binary operations, values, `IntoOperand`, `IntoReference`, `IntoNames`, `IntoRows`, `IntoOrderBy`. |
| `operation_node/` | One file per node kind, `RootNode`, `ExpressionNode`, `OperationNodeTransformer`, `OperationNodeVisitor`, `Op`. |
| `query_compiler/` | `QueryCompiler`, `DefaultQueryCompiler` (the hooks), `CompiledQuery`. |
| `dialect/` | The `Dialect` and `DialectAdapter` traits (the adapter also holds the migration lock methods); `postgres/` and `sqlite/` each hold the dialect, adapter, compiler, and introspector. |
| `driver/` | `Driver`, `DatabaseConnection` (queries, transaction commands, `abort_query`), `QueryResult`, `CancelStrategy`, `IsolationLevel`, `AccessMode`, `TransactionSettings`, `BoxFuture`, `BoxStream`, and the crate-private `NoDriver` that `compile_only()` dialects use. |
| `executor.rs` | Crate-private: `Lease` (a connection on loan for a query, stream, or transaction command; hands a mid-flight drop to `abort_query`), `Pinned` (the connection of a transaction or `connection` block, with its state), `QueryContext::execute` and `stream`, `Chunks`, `RowStream`. |
| `query_log.rs` | Feature `tracing` only: `emit` writes the event of one executed query (`QueryContext::execute` and the stream body call it), `Tally` sums a run's rows and error. |
| `transaction.rs` | `Kiseri::transaction`, `start_transaction`, and `connection`; `Transaction`, `Connection`, `ControlledTransactionBuilder`, `ControlledTransaction` (commit, rollback, savepoints). |
| `row.rs` | `Row`, `RowIndex`, `FromValue`, `FromRow`, and the `derive` doc tests. With the `macros` feature `lib.rs` re-exports `kiseri_macros::FromRow` and `migrations` and holds the hidden `__private` module. |
| `value.rs`, `error.rs`, `query_id.rs` | `Value`, `Error`, `DatabaseError`, `DatabaseErrorKind`, and `Result`, `QueryId`. |

`crates/kiseri/tests/` has `common/mod.rs` (`test_sql` and friends, and a `block_on` for async tests), `execute.rs` (the executor over a test driver that returns canned rows), `transaction.rs` (transactions, savepoint quoting, streams, and cancel strategy over a driver that records what happens to its connections), `from_row.rs` (`#[derive(FromRow)]`, needs the `macros` feature), `schema.rs` (88 of Kysely's `schema.test.ts` cases), `fixtures/` (the folders the `migrations!` doc tests read), `feature_operands.rs` (the `json`, `uuid`, and `jiff` types as operands, needs those features), and one file per Kysely test file: `select`, `where`, `join`, `order_by`, `group_by`, `having`, `insert`, `update`, `delete`, `raw_sql`, `sql_injection`, `sanitize_identifiers` (`rust.md`, "Tests").

## Toolchain

- Rust `1.100.0`, pinned in `rust-toolchain.toml` (components `clippy`, `rustfmt`); `rust-version = "1.100"`; edition 2024; resolver 3.
- `rustfmt.toml`: `max_width = 120`, imports and modules reordered.
- Profiles: `dev` keeps line tables only (faster links, smaller cache entries); `dist` (thin LTO, one codegen unit, stripped) builds the release archives.
- Local tools: `just`; `kache` (required by the `justfile`, which sets `RUSTC_WRAPPER=kache`; `KACHE=false just …` runs plain cargo; `just cache-stats` and `just cache-explain` inspect it); optional `rumdl`, Node 22.12+ with pnpm (the docsite), `cargo-deny`, `cargo-nextest` (used by `just test` when installed), `cargo-hack`.

## Commands

| Gate | Command | Notes |
| --- | --- | --- |
| Format | `just format` / `just format-check` | rustfmt and rumdl |
| Check | `just check` | `cargo check --workspace --all-targets` |
| Lint | `just lint` | clippy, `-D warnings` (so `missing_docs` fails) |
| Test | `just test` | unit, SQL snapshots, SQLite (bundled), the `kiseri-cli` suites on SQLite files under the temp dir (the Postgres ones are ignored), then doc tests, which run the README example |
| SQLite and Turso | `just test-sqlite` | `kiseri-sqlite` and `kiseri-turso` suites |
| Postgres | `just test-pg` | needs `DATABASE_URL` (`.env.example`; `just` loads `.env` only when it exists, so export the variable otherwise); runs `kiseri-postgres` and `kiseri-cli`, ignored tests too, with `--all-features` so the `json`, `uuid`, and `jiff` tests run. The CLI tests create their own uniquely named databases on that server with `database:create` and drop them with `database:drop` |
| Docs | `just doc` | rustdoc, `-D warnings` |
| Supply chain | `just deny` | `cargo deny check` |
| Features | `just hack` | `cargo hack test --each-feature`: every feature of every crate, built and tested on its own |
| All | `just verify` | format-check, check, lint, test, doc, deny |
| Containers | `just compose-up`, `compose-down`, `compose-psql`, `compose-logs`, `compose-cleanup`; `just docker-build [tag]`, `just docker-run [tag] <args>` | Postgres for `just test-pg`; `compose-up` waits for the health check. `docker-run` mounts the working directory at `/work` and passes `DATABASE_URL` through |
| Docsite | `just docsite-dev`, `just docsite-build` | needs Node 22.12+ and pnpm; both run `pnpm install --frozen-lockfile` in `docsite/` first |
| CLI | `just run <args>`, `just build`, `just install` | run, build with `dist`, install to `~/.cargo/bin` |

## CI

- `ci-rust.yml`: fmt, clippy, nextest, doctests, docs, and `cargo deny` on ubuntu, then the `kiseri-postgres` and `kiseri-cli` suites against a `postgres:18` service container with `--include-ignored`. Both jobs compile through kache (`setup-sdk-rust`): its store is S3 when the `KACHE_S3_*` variables and secrets are set, the GitHub Actions cache otherwise; caches save only on the default branch. Build scripts bypass kache.
- `docsite.yml`, on a change under `docsite/` (pull request, push to `main`, or manual): installs with `pnpm install --frozen-lockfile` and runs `pnpm build` on ubuntu (pnpm from `packageManager`, Node 24, store cached on `docsite/pnpm-lock.yaml`). Only a push to `main` (or a manual run on it) uploads `docsite/doc_build` and deploys it with `actions/deploy-pages` to `https://riipandi.github.io/kiseri/`; the repository's Pages source is GitHub Actions. The `pages-<ref>` concurrency group never cancels a running deploy.
- `release.yml`, on a `vX.Y.Z` tag: checks the tag against `[workspace.package] version` and reads the `CHANGELOG.md` section; builds `kiseri-X.Y.Z-<target>.tar.gz` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` (Linux through `cargo zigbuild` at glibc 2.17; no kache); publishes the GitHub Release with the archives, their `.sha256`, and `kiseri.rb`; pushes `Formula/kiseri.rb` to `riipandi/homebrew-tap` with `HOMEBREW_TAP_TOKEN`; runs `cargo publish --workspace` with `CARGO_REGISTRY_TOKEN`. A job whose secret is unset logs a notice and succeeds.
