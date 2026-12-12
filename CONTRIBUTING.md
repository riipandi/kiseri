# Contributing

Thanks for helping. Kiseri is early, so the most useful contributions right now are new query behavior with tests, and bug reports about the SQL it generates.

## Quick start

You need the Rust toolchain pinned in `rust-toolchain.toml` (rustup installs it on first use) and [just](https://github.com/casey/just).

```sh
just              # list the recipes
just verify       # format check, clippy, tests, docs, cargo-deny
just run --version
```

The `justfile` builds through [kache](https://github.com/kunobi-ninja/kache), a compiler cache. Install it with `cargo install kache --locked`, or run any recipe with `KACHE=false` to use plain cargo. `cargo-nextest`, `cargo-deny`, `rumdl`, and `cargo-hack` are used when installed.

### Postgres tests

The Postgres suite needs a database you can throw away. `compose.yaml` at the repository root starts one with Docker:

```sh
just compose-up         # Postgres on :5432 (PGSQL_PORT changes it)
cp .env.example .env    # DATABASE_URL=postgres://kiseri:kiseri@localhost:5432/kiseri_test
just test-pg
```

`just compose-cleanup` stops it and deletes its data.

SQLite and Turso are embedded, so `just test` and `just test-sqlite` need nothing else.

### The website

The site at <https://riipandi.github.io/kiseri/> is an [Rspress](https://rspress.rs) project in `docsite/`, and its pages are Markdown files in `docsite/docs/`. You need Node.js 22.12 or newer and [pnpm](https://pnpm.io).

```sh
just docsite-dev        # live-reload server
just docsite-build      # production build into docsite/doc_build
```

Mark anything that is not built yet as **Planned**; the site never presents unbuilt API as working. Pushes to `main` that touch `docsite/` deploy the site.

## Design reference

[Kysely](https://github.com/kysely-org/kysely) is the design reference. When adding a behavior Kysely has, read the file that implements it and its test cases: each compiler or builder change carries the expected SQL and parameters for every dialect it touches. If kiseri has to differ from Kysely, say why in the pull request.

Test data uses names from Harry Potter and Dan Brown's novels (`wizard`, `house`, `Hermione Granger`), never `foo` or `John Doe`.

## Pull requests

1. Branch from `main`.
2. Add tests, update the docs the change touches, and add an entry under `[Unreleased]` in `CHANGELOG.md` for anything a user can see.
3. Run `just verify`.
4. Write commits as `type(scope): what changed`, where the type is one of `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `ci`, and the scope is a crate without its prefix (`core`, `sqlite`, `turso`, `postgres`, `cli`).
5. Open the pull request with the template filled in.

## Security

Report vulnerabilities privately, as described in [SECURITY.md](.github/SECURITY.md).
