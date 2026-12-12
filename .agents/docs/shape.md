# Shape

updated: 2026-12-11T20:00:00+07:00

Layout, toolchain, and commands. Verified against the tree on the date above.

## Layout

| Path | What it is |
| --- | --- |
| `Cargo.toml` | Workspace root: `members = ["crates/*"]`, shared `[workspace.package]` (one version for every crate), `[workspace.lints]`, `[workspace.dependencies]`. |
| `crates/kiseri/` | Core library: the AST, query and schema builders, the default compiler and the SQLite and Postgres compilers, adapters, and introspectors, the dialect, driver, and connection traits, the executor, plugins, the migrator. Scaffold only: `src/lib.rs` holds the crate doc. |
| `crates/kiseri-sqlite/` | SQLite driver on `rusqlite`. Scaffold only. |
| `crates/kiseri-macros/` | Proc macros (`proc-macro = true`): `FromRow`, `migrations!`. Scaffold only. |
| `crates/kiseri-turso/` | Turso driver on `turso`. Scaffold only; deferred until SQLite and Postgres are done. |
| `crates/kiseri-libsql/` | libSQL driver on `libsql` (remote Turso Cloud). Scaffold only; deferred. |
| `crates/kiseri-postgres/` | Postgres driver on `tokio-postgres`. Scaffold only. |
| `crates/kiseri-cli/` | The `kiseri` binary (`[[bin]] name = "kiseri"`, `doc = false`); a `kiseri_cli` library target is planned (reusable commands). Prints its version; no commands yet. `[package.metadata.binstall]` points cargo-binstall at the release archives. |
| `crates/*/README.md` | Each crate's crates.io page (`readme = "README.md"`). Links are absolute (crates.io, GitHub) because crates.io does not resolve paths outside the package. |
| `examples/` | Runnable examples, one crate each (`example-<folder>`, `publish = false`). None yet; `examples/README.md` holds the convention. The first example adds `"examples/*"` to the workspace `members`: Cargo fails on a member glob that matches nothing. |
| `compose.yaml` | Local test databases (`docker compose` finds it at the root, so the `compose-*` recipes pass no `-f`): Postgres (`kiseri`/`kiseri`, databases `kiseri_test` and `kiseri_dev`, port `${PGSQL_PORT:-5432}`). Adapted from saka's `compose-dev.yaml`, Postgres only. |
| `packaging/docker/Dockerfile` | The `kiseri` CLI image: builds `kiseri-cli` with the `dist` profile on `rust:<version>-slim-trixie`, runs on distroless `cc-debian13` as `nonroot`, `WORKDIR /work`, entrypoint `kiseri`. `.dockerignore` keeps the context to the sources. Built by `just docker-build`; not published by CI. |
| `packaging/homebrew/kiseri.rb` | Formula template; the release workflow fills it and pushes it to `riipandi/homebrew-tap`. |
| `crates/AGENTS.md` | Must-knows for every crate. |
| `.agents/docs/` | Agent docs (this ledger). `.agents/skills/` holds the project skills; `.claude/skills` links there. |
| `.github/workflows/` | `ci-rust.yml` (gate job, Postgres job), `release.yml` (archives, GitHub Release, Homebrew tap, crates.io), `ci-markdown.yml` (rumdl), `cleanup.yml` (PR caches). `.github/actions/setup-sdk-rust` installs the toolchain and restores both caches. |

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
| Containers | `just compose-up`, `compose-down`, `compose-psql`, `compose-logs`, `compose-cleanup`; `just docker-build [tag]`, `just docker-run [tag] <args>` | Postgres for `just test-pg`; `compose-up` waits for the health check. `docker-run` mounts the working directory at `/work` and passes `DATABASE_URL` through |
| CLI | `just run <args>`, `just build`, `just install` | run, build with `dist`, install to `~/.cargo/bin` |

## CI

- `ci-rust.yml`: fmt, clippy, nextest, doctests, docs, and `cargo deny` on ubuntu, then the `kiseri-postgres` suite against a `postgres:18` service container with `--include-ignored`. Both jobs compile through kache (`setup-sdk-rust`): its store is S3 when the `KACHE_S3_*` variables and secrets are set, the GitHub Actions cache otherwise; caches save only on the default branch. Build scripts bypass kache.
- `release.yml`, on a `vX.Y.Z` tag: checks the tag against `[workspace.package] version` and reads the `CHANGELOG.md` section; builds `kiseri-X.Y.Z-<target>.tar.gz` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` (Linux through `cargo zigbuild` at glibc 2.17; no kache); publishes the GitHub Release with the archives, their `.sha256`, and `kiseri.rb`; pushes `Formula/kiseri.rb` to `riipandi/homebrew-tap` with `HOMEBREW_TAP_TOKEN`; runs `cargo publish --workspace` with `CARGO_REGISTRY_TOKEN`. A job whose secret is unset logs a notice and succeeds.
