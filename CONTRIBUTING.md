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

### Supported Rust

The crates declare `rust-version = "1.90"`, the oldest Rust that compiles every crate with every feature, and CI checks it on every pull request (`cargo +1.90.0 check --workspace --all-features --all-targets --locked`). `roaring` 0.11.5, a dependency of `turso`, needs 1.90, and a resolver that ignores `rust-version` would pick it. Raising it is a reviewed change that says why. The build toolchain in `rust-toolchain.toml` is newer; it runs the tests, clippy, and the release build, so code can use only what 1.90 has even though your editor builds it on the newer one.

### Postgres tests

The Postgres suite needs a database you can throw away. `compose.yaml` at the repository root starts one with Docker:

```sh
just compose-up         # Postgres on 127.0.0.1:5432 and libSQL on 127.0.0.1:8080 (PGSQL_PORT, LIBSQL_PORT change them)
cp .env.example .env    # DATABASE_URL=postgres://kiseri:kiseri@localhost:5432/kiseri_test
just test-pg
```

`just compose-cleanup` stops it and deletes its data.

The suite also needs `openssl` on your `PATH`: the TLS tests make a certificate authority for each run and delete it.

`just test-libsql` runs the libSQL suite against the `libsql` service of the same file (namespaces are on, so each case gets its own database).

`just test-mysql` runs the MySQL driver suite and the CLI's MySQL tests against the `mysql` service of the same file (MySQL 8.4 on 127.0.0.1:3306, `MYSQL_PORT` changes it). Set `MYSQL_URL` from `.env.example`; its user must be allowed to create and drop databases, because each case gets a database of its own (`compose.yaml`'s `kiseri` user is). To run another server version, start it on a free port and point `MYSQL_URL` there; CI runs 8.4 and 9.7.

`just test-mariadb` runs the MariaDB conformance suite, the dialect tests, and the CLI's MariaDB tests against the `mariadb` service (MariaDB 11.4 on 127.0.0.1:3307, `MARIADB_PORT` changes it). Set `MARIADB_URL` from `.env.example`; the same user rule holds. CI runs 10.11, 11.4, and 11.8.

`just test-mssql` runs the SQL Server driver suite, the conformance suite, and the CLI tests against the `mssql` service (SQL Server 2022 on 127.0.0.1:1433, `MSSQL_PORT` changes it; the image is amd64 and takes about 2 GB). Set `MSSQL_URL` from `.env.example`; its login must be allowed to create and drop databases and to `KILL` a session, as `compose.yaml`'s `kiseri` login is. To run 2025, start the service with `MSSQL_VERSION=2025-latest`; CI runs 2022 and 2025.

`just test-clickhouse` runs the ClickHouse driver suite and the conformance suite against the `clickhouse` service (ClickHouse 26.8 on 127.0.0.1:8123, `CLICKHOUSE_PORT` changes it). Set `CLICKHOUSE_URL` from `.env.example`; its user must be allowed to create and drop databases, as `compose.yaml`'s `kiseri` user is. The run takes about a minute, because one test waits that long for the migration lock. CI runs 26.3 and 26.8.

SQLite, Turso, and DuckDB are embedded, so `just test`, `just test-sqlite`, `just test-turso`, and `just test-duckdb` need nothing else.

### The website

The site at <https://riipandi.github.io/kiseri/> is an [Rspress](https://rspress.rs) project in `docsite/`, and its pages are Markdown files in `docsite/docs/`, in English and in Indonesian. You need Node.js 22.12 or newer and [pnpm](https://pnpm.io).

```sh
just docsite-dev        # live-reload server
just docsite-build      # production build into docsite/doc_build
```

Code blocks show line numbers, except `text` and `sh` blocks and one-line blocks; add `lineNumbers=false` to a fence to turn them off. A fence's meta can add a title (`toml title="Cargo.toml"`) and mark lines (`rust {3,5-6}`); a comment such as `// [!code error]` marks a line as an error and is removed from the rendered and copied code. Use them where they teach, not on every block.

The Contributing page of the site renders this file (`docsite/docs/0.x/en/guide/contributing.mdx` imports it), so there is one copy; write its links as absolute URLs, because a relative link to a file outside `docsite/docs/` fails the build.

#### Writing in two languages

Each version folder holds one folder per language: `docsite/docs/0.x/en/` (the default, served without a prefix) and `docsite/docs/0.x/id/` (served under `/id/`). A page keeps the same path in both. A docs change lands in both languages in the same pull request, because the language switcher links the two copies of a page and a missing page is a 404.

- Translate the prose into natural Indonesian, not word for word: sentence case, "kamu" for the reader, and no em dash. Keep code, identifiers, and the common technical terms in English (query builder, migration, driver, dialect, plugin, stream, row, placeholder, schema); "transaction" is "transaksi". "Kiseri" keeps its capital K.
- A code block is byte-identical to its English block, comments included, so a snippet is run once. Heading anchors stay English: when another page links to a heading, add its English slug to the Indonesian heading (``## Kenapa `and_where` {#why-and_where}``).
- The release notes page is English only. `docsite/english-only.json` lists such pages: each is served under `/id/` from its English file (`docsite/english-only.ts`), with a short Indonesian notice above it, so there is no Indonesian copy to keep. Do not add `id/releases.md`; the check fails if you do.
- The landing page text is two modules, `docsite/theme/home-text/en.ts` and `id.ts`, with the same keys, array lengths, and hrefs. The text of the theme (the header, the mobile menu, the footer, the diagram, Rspress's own labels) is in `docsite/i18n.json`. A link that a theme component draws goes through `useLocalePath()` from `theme/localePath.ts`, since Rspress prefixes only the links in Markdown.
- `node docsite/scripts/check-locales.mjs` checks that both languages match: the same files, the same code blocks, the same sidebar and nav entries, the English-only pages, no empty sidebar section, and the same home-text shape. CI runs it before the build.

Mark anything that is not built yet as **Planned**; the site never presents unbuilt API as working. Pushes to `main` that touch `docsite/` deploy the site.

The release notes are a page of the site, `docsite/docs/0.x/en/releases.md`, and there is no `CHANGELOG.md`. The [Limitations](https://riipandi.github.io/kiseri/guide/limitations) page (`docsite/docs/0.x/en/guide/limitations.md`) lists what Kiseri cannot do yet; a change that adds or removes a limit edits that page in the same pull request.

The theme's components are in `docsite/theme/` and its styles in `docsite/assets/`. `Nav.tsx` is the header (the primary links from `_nav.json`, the search, and the language, display settings, and GitHub buttons; below 769px `MobileMenu.tsx` holds them). `assets/layout.css` holds the compact and wide widths, and the Layout choice in the display menu (`DisplaySettings.tsx`) switches between them on the guide pages (the choice is kept in `localStorage`). `Home.tsx` and `assets/home.css` are the landing page, `SiteFooter.tsx` is the footer, and `assets/releases.css` lays out the release notes. The header and the footer read their links from `_nav.json` and the guide's `_meta.json` (`siteNav.ts`), so a page you add or rename there is in both; neither has a list of links of its own. None of it adds a dependency; check a change at 390px, in both widths, and in light and dark.

#### Adding a version

The docs are versioned: each version is a folder under `docsite/docs/` (today `0.x/`) that holds a folder per language (`en/` and `id/`), and `multiVersion` in `docsite/rspress.config.ts` names them. The `default` version is served without a prefix (`/guide/introduction`, and `/id/guide/introduction` in Indonesian); every other version is served under its folder name (`/0.x/guide/introduction`). Only `docsite/docs/public/` sits outside the version folders; a page outside them has no valid link from the other versions' switcher or navigation.

When a new major version ships (for example 1.0):

1. Copy the default folder: `cp -R docsite/docs/0.x docsite/docs/1.x`, which copies both language folders. The old folder stays as it was, a frozen copy of the docs for that line; fix a mistake in it, but write new content in the new folder.
2. In `docsite/rspress.config.ts`, add the version and make it the default: `multiVersion: { default: '1.x', versions: ['0.x', '1.x'] }`. The old version's URLs now carry the `/0.x/` prefix, and the unprefixed URLs show the new docs.
3. Keep the release notes in step: `releases.md` is in the `en/` folder of each version (the Indonesian page only links to it). The new folder's copy is the live one, where `## Unreleased` and new releases go, and the old folder's copy stays as it was. `.github/workflows/release.yml` reads the English copy in the default version's folder, so change the `notes=` path there to `docsite/docs/1.x/en/releases.md`.
4. Build (`just docsite-build`) and open the version switcher in the header on a page of each version. `docsite/theme/VersionSwitcher.tsx` draws it for one version or more, with `switchRoute.ts` building each link (Rspress's own switcher is not used; in 2.2.0 its default-version entry drops the first path segment of the current page, `/guide/introduction` becomes `/introduction`). Check every entry; a link crawl over `docsite/doc_build` finds a bad one.

## Design reference

[Kysely](https://github.com/kysely-org/kysely) is the design reference. When adding a behavior Kysely has, read the file that implements it and its test cases: each compiler or builder change carries the expected SQL and parameters for every dialect it touches. If Kiseri has to differ from Kysely, say why in the pull request.

Test data uses names from Harry Potter and Dan Brown's novels (`wizard`, `house`, `Hermione Granger`), never `foo` or `John Doe`.

## Drivers

Every driver runs the same behavior suite, so a behavior one driver proves is proven on all of them. The suite is the workspace crate `crates/kiseri-conformance` (`publish = false`). A case is an `async fn` over a `Fixture`: a `Kiseri` on a fresh database that holds the shared `house`, `wizard`, and `spell` tables, plus the driver's `Profile`. The cases cover query execution, values, error kinds, transactions, streams, cancellation, schema, introspection, and the migrator.

To add a driver, write `tests/conformance.rs` in its crate, with `kiseri-conformance` as a dev-dependency:

1. Implement `Harness`. `block_on` runs a future on the driver's runtime. `seeded` builds a fresh database, runs the seed for the driver's SQL (`seed::SQLITE`, `seed::POSTGRES`, or `seed::MYSQL`; add one for a new dialect), and returns a `Fixture`. The driver holds one connection or a pool of two, because a case may rely on no more than that. Drop the database again when the case ends: put the schema or temporary file in the fixture's guard.
2. Fill the `Profile`. Each field names one way drivers differ on purpose, such as whether an insert reports the new row's id, whether a failed statement aborts the transaction, or the error codes of a unique violation and a missing table. A case asserts the behavior its field says, so a driver that differs says how there. A difference with no field is not skipped: add a field, or fix the driver.
3. Call `kiseri_conformance::conformance_tests!(YourHarness)`. It generates one `#[test]` per case, so a failure names the case. Attributes after the type go on every test, as the Postgres suite does with `#[ignore = "needs DATABASE_URL"]`. The cases for `json`, `uuid`, and `jiff` are generated only when the driver crate enables the feature of that name.

Write a new case in `kiseri-conformance` when the behavior is one every driver should have, and read the driver's differences from the `Profile`; never copy it into a driver's own tests. What only one driver can show stays in that crate's `tests/`: the SQLite worker and acquire timeouts, the Postgres pool, the advisory lock, and `create index concurrently`. A driver test that a new case replaces is deleted in the same change.

Run the suite for one driver, or all of them:

```sh
just test-sqlite                                          # SQLite
just test-turso                                           # Turso, in memory and on a file
just test-duckdb                                          # DuckDB, in memory
just test-turso-sync                                      # Turso sync, against a pinned local tursodb server
just test-libsql                                          # libSQL, needs `just compose-up`
just test-pg                                              # Postgres, needs DATABASE_URL
just test-pgbouncer                                       # Postgres behind PgBouncer, needs DATABASE_URL and PGBOUNCER_URL
just test-neon                                            # Postgres on Neon, needs both URLs of a Neon database in .env.neon
just test-mysql                                           # MySQL, needs MYSQL_URL
just test-mariadb                                         # MariaDB, needs MARIADB_URL
just test-mssql                                           # SQL Server, needs MSSQL_URL
just test-clickhouse                                      # ClickHouse, needs CLICKHOUSE_URL
cargo test -p kiseri-sqlite --all-features --test conformance
cargo test -p kiseri-turso --all-features --test conformance --test conformance_file
cargo test -p kiseri-postgres --all-features --test conformance -- --include-ignored
```

## Adding an example

Examples are crates under `examples/`; `examples/README.md` ("Layout") has the Cargo conventions.

- Name the folder `sqlite-<topic>` or `postgres-<topic>`, and the package `example-<folder>`.
- Give the folder a `README.md` with what it shows, the run command, and a sample of the output.
- Add the example to the [Examples page](https://riipandi.github.io/kiseri/guide/examples) (`docsite/docs/0.x/en/guide/examples.md`) and to `examples/README.md`, in the same topic group and with the same one-sentence description, so the two lists agree.
- Run `cargo run -p example-<folder>` before you open the pull request.
- CI compiles every example but runs only `sqlite-basic`, and checks that its first two rows are Harry and Hermione. If you change those rows, change the check in `.github/workflows/ci-rust.yml` too.

## Pull requests

1. Branch from `main`.
2. Add tests, update the docs the change touches, and add an entry for anything a user can see on the [release notes](https://riipandi.github.io/kiseri/releases) page (`docsite/docs/0.x/en/releases.md`): under `## Unreleased`, in the area it belongs to, one line that starts with a verb (Add, Change, Fix, Remove). The format is the "Release notes" rule in `.agents/docs/rules.md`.
3. Run `just verify`.
4. Write commits as `type(scope): what changed`, where the type is one of `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `ci`, and the scope is a crate without its prefix (`core`, `sqlite`, `turso`, `postgres`, `cli`).
5. Open the pull request with the template filled in.

## Security

Report vulnerabilities privately, as described in [SECURITY.md](https://github.com/riipandi/kiseri/blob/main/.github/SECURITY.md).
