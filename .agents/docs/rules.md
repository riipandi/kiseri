# Rules

updated: 2027-01-01T02:04:14+07:00

The cross-area rules behind `AGENTS.md`. Rust rules: `rust.md`. Reasoning: `architecture.md`. Read the section a change touches before touching it.

## Where a fact lives

| A change that lands… | updates |
| --- | --- |
| A contract or trap of the Rust code | `rust.md`, or `crates/AGENTS.md` when every crate must know it |
| A cross-area rule | this file |
| A decision and its rejected alternatives | `architecture.md` |
| A difference from Kysely, deliberate or forced, found while planning, porting, or testing | `architecture.md`, a row of "Differences with Kysely" pointing at its record |
| A path, tool, or command | `shape.md` |
| Findings from reading upstream code (Kysely, SQLx, other prior art) | `research/` |
| A public item | its rustdoc, and the docsite page that shows it |
| A user-visible change (API, emitted SQL, CLI) | an entry on the release notes page, `docsite/docs/0.x/en/releases.md` ("Release notes" below) |
| Any user-visible change (a feature, a fix, a status change) | the pages of `docsite/docs/` that describe it, in both languages (`en/` and `id/`) in the same change, with every Rust snippet run before it lands; an Indonesian code block is byte-identical to the English one, and `docsite/scripts/check-locales.mjs` fails on a page in one language only |
| A change that removes or adds a known limit (a feature that lands, a trade-off that changes, a new gap found) | `docsite/docs/0.x/en/guide/limitations.md`, in the same commit; the page is the one list of what kiseri cannot do, and the release notes only record what changed |
| A CLI command, flag, or config key | `docsite/docs/` (the Rspress site, published to GitHub Pages) and the command's `--help` |
| Product purpose, users, principles | `PRODUCT.md` |
| The list of examples (groups and one-sentence descriptions) | `examples/README.md` and `docsite/docs/0.x/en/guide/examples.md`, changed together in the same commit |
| Setup or contribution steps | `CONTRIBUTING.md` (the site's Contributing page renders it; do not copy it) |
| A new or moved agent document | `index.md` |

## Release notes

`docsite/docs/0.x/en/releases.md` is the only record of user-visible changes (the Indonesian `id/releases.md` only links to it). A change a user can see adds its entry in the same commit. The folder is the default docs version and language (`shape.md`, "docsite"); a new default version moves the page and the path in `release.yml`.

- **Order.** `## Unreleased` comes first, then the releases from newest to oldest. A release heading is `## vX.Y.Z`, followed by the date in italics on its own line (`_Dec 20, 2026_`). The release workflow reads the section under the tag's heading as the GitHub Release body, so nothing that belongs to a release goes outside its section.
- **Summary.** Each release opens with one or two plain sentences on what changed for a user, then `Highlights`: three to six one-line bullets, each naming something a user can now do and linking to its guide page. `Unreleased` gets its summary when it is cut.
- **Areas, not types.** Entries are grouped by area, in this order, and an area with no entry is left out: General, Query builder, Schema and migrations, CLI, SQLite, Postgres, Turso/libSQL. An area label is a bold line (`**CLI**`), not a heading: Rspress 2.2.0 lists h3 and h4 headings in the page outline, and the outline must list versions only.
- **One line per entry.** An entry starts with a verb in the imperative: Add, Change, Fix, Remove. It names one change in the user's terms and ends with the pull request (`([#42](https://github.com/riipandi/kiseri/pull/42))`) when there is one. It names an API item in backticks but does not list a whole API surface; it links to the guide page instead. It never names internals (a file, a private type, a plan, an issue, a decision ID).
- **Breaking changes.** An entry that breaks existing code starts with `Breaking:` and then says what to change, for example `Breaking: rename `where_` to `and_where`.` It stays in its area group.
- **Length.** A release with more than about fifteen entries wraps its areas in `<details><summary>All changes (N)</summary>`, so the summary and highlights stay on screen; keep N equal to the number of entries.
- **Links.** A link to a guide page is a site path (`/guide/drivers`), which the docsite resolves for the version; the release workflow turns it into an absolute URL for the GitHub Release.
- **Tone.** Plain words, no marketing, no "we". The same rules as the rest of the human docs apply (the `clarity` skill, sample data from Harry Potter and Dan Brown).

## Docsite languages

The docsite is English (default) and Indonesian (D73). The owner's picks of 2026-12-16 and the plan's decisions are in `architecture.md`; the working rules:

- Every page exists in both `docs/0.x/en/` and `docs/0.x/id/` with the same path; the Indonesian release notes page is a short note that links to the English one.
- Indonesian prose is natural Indonesian (the `clarity` skill, `references/indonesian.md`): sentence case, "kamu" for the reader, no em dash. Code, identifiers, and the technical terms of a Rust developer stay English (query builder, migration, driver, dialect, plugin, stream, row, placeholder, schema, runtime, commit); "transaction" is "transaksi". "Kiseri" keeps its capital K.
- A code block is byte-identical in both languages, comments included. A heading that another page links to keeps its English slug in the Indonesian page (`## Heading {#english-slug}`).
- The landing text is two modules (`theme/home-text/en.ts`, `id.ts`) and the short theme strings are in `docsite/i18n.json`; a theme link goes through `useLocalePath()`.

## Dependencies

- A new dependency needs the owner's approval. Declared once in `[workspace.dependencies]` with the full version and only the features used (`rust.md`, "Rust code").
- Approved so far (owner, 2026-12-11), each landing with the first code that uses it:
  - Drivers: `tokio-postgres` and `deadpool` (core, no runtime; `kiseri-postgres`), `rusqlite` (`kiseri-sqlite`), `turso` (`kiseri-turso`), `libsql` (`kiseri-libsql`), `tiberius` (`kiseri-mssql`, below); `tokio-util` (feature `compat`, for `kiseri-mssql`: `tiberius` reads and writes through the `futures` I/O traits); `tokio` for `kiseri-postgres` and `kiseri-cli`, and as a dev-dependency of `kiseri-sqlite` for the README doc test (owner, 2026-12-12).
  - Runtimes for `kiseri-postgres` (owner, 2026-12-14): `async-io` and `async-net`, optional behind `runtime-smol`; `deadpool` (core) replaced `deadpool-postgres`, which is removed.
  - `socket2` for `kiseri-postgres` (owner, 2026-12-15): optional behind `runtime-tokio` and `runtime-smol`, at the version `tokio` already locks, with its `all` feature; both runtimes use it to apply the keepalive and user timeout settings of the connection string.
  - The `neon` feature of `kiseri-postgres` (owner, 2026-12-23, D79): `rustls` (`ring`), `tokio-postgres-rustls`, and `webpki-roots`, all optional and already in the workspace for the CLI. The connector gets its crypto provider passed in and installs none for the process.
  - `kiseri-libsql` (owner, 2026-12-18): `libsql =0.10.0` with `default-features = false` and `remote` only (T9); `hyper` 0.14 with `client` and `tcp`, for the `HttpConnector` of plain `http://` (`libsql` panics without a connector when its `tls` feature is off); `tokio` with `rt`, `sync`, and `time` only. `deny.toml` ignores RUSTSEC-2026-0258 (`h2` 0.3.27 through `libsql` and `hyper` 0.14, low severity, patched only in `h2` 0.4.16): drop it when `libsql` moves to `hyper` 1. The owner also approved `hyper-rustls` 0.24 for `kiseri-cli`'s `libsql` feature (2026-12-18), but it is not in the tree: its graph brings seven advisories, and the owner chose to add neither it nor an ignore until `libsql` moves to `hyper` 1 (D75, `issue-00009`).
  - `kiseri-duckdb` (owner, 2026-12-21): `duckdb =1.20001.0` with `default-features = false` and `bundled` and `json` only (U1); `arrow` comes with it, and its `chrono` is why `deny.toml` ignores RUSTSEC-2026-0543. Another `duckdb` feature needs approval.
  - `kiseri-mssql` (owner, 2026-12-22): `tiberius =0.13.0` with `default-features = false` and `rustls` and `tds80` only (D78, U1). Its `rustls` feature always pulls `aws-lc-sys`, so this crate alone is excepted from the rule against `aws-lc-rs` (`crates/AGENTS.md`); `native-tls` stays out. `tiberius` takes the process-wide `rustls` provider when one is installed and falls back to `aws-lc-rs` otherwise, so it never panics; `kiseri-mysql` installs `ring` (`crates/AGENTS.md`). Another `tiberius` feature, or any other new dependency, needs approval.
  - `kiseri-clickhouse` (owner, 2026-12-23): `clickhouse =0.15.3` with `default-features = false` and `rustls-tls-ring` and `rustls-tls-webpki-roots` only (D80, U1). Its plain `rustls-tls` feature brings `aws-lc-rs`, so it stays off. The pin is exact because a minor release can raise its MSRV past ours.
  - `kiseri-mysql` and the process-wide `rustls` provider (owner, 2026-12-22, plan-00020): `rustls` (already in the lock, `std`, `ring`, `tls12`) is a direct, optional dependency of `kiseri-mysql` behind its `tls` feature, so `options()` can install `ring` as the default provider when a URL asks for TLS and none is installed. It is a global side effect, approved because `mysql_async` has no option for a provider and panics when a build links both `ring` and `aws-lc-rs`; an application's own `install_default` wins.
  - `zeroize` for `kiseri-turso` (owner, 2026-12-18): `default-features = false` with `alloc`, wipes the encryption key the builder holds (`Zeroizing<String>`).
  - Core: `thiserror`, `futures-core`; feature-gated `jiff`, `uuid`, `serde_json`, `tracing`; `sha2` for migration checksums.
  - Macros: `syn` 3, `quote`, `proc-macro2` (`kiseri-macros`).
  - CLI: `clap` (derive), `clap_complete`, `toml`, `serde`, and `serde_json` (writes the JSON of `kiseri sql`; owner, 2026-12-14). `kiseri-cli` turns on the `json`, `uuid`, and `jiff` features of `kiseri` and `kiseri-postgres` so Postgres columns of those types print. `.env` files are read by kiseri's own parser, not `dotenvy`.
  - Tests: `insta` for SQL snapshots.
  - CI tools, not Cargo dependencies: `cargo-semver-checks`, installed by the `Public API changes` jobs of `ci-rust.yml` through `taiki-e/install-action` (owner, 2026-12-20; they report and never block).
  - Docsite (dev dependencies, pinned exactly): `@fontsource-variable/geom` and `@fontsource-variable/jetbrains-mono`, the self-hosted fonts (owner, 2026-12-12).
- Supply chain: `cargo deny check` (advisories, bans, licenses, sources; `deny.toml`) is part of `just verify`. `.github/dependabot.yml` opens one weekly pull request for cargo and one for GitHub Actions, minor and patch grouped, after a three-day cooldown.

## Compatibility before 1.0

Kiseri keeps no backward compatibility before 1.0 (owner, 2026-12-29).

- A replaced name or shape is removed in the change that replaces it: no alias, no `#[deprecated]` item, no shim, no fallback to the old behavior. This covers the Rust API, the emitted SQL, and the CLI's commands, flags, and config keys.
- Do not keep a worse design, or ask about keeping one, because existing code uses it. The ask-first rules of `AGENTS.md` still hold for what the new shape is.
- A breaking change is a minor bump and never part of a patch release, because `"0.x"` in a user's `Cargo.toml` takes patches without asking. Its entry in the release notes starts with `Breaking:` and says what to change ("Release notes").
- Human docs state the policy where a user decides whether to depend on Kiseri: `README.md`, and the installation, limitations, and FAQ pages of the docsite.

## Comments and names

- A comment carries what the code cannot: a why, a contract, a trap. It never restates the next line.
- A comment in code or config (Rust, `Cargo.toml`, workflows, `justfile`) never cites a plan, a roadmap entry, a decision ID, or a doc file; it states the reason itself. The trail lives in the ledger and the commit message. Only files under `.agents/docs/` carry plan numbers.
- Names say what a thing does, never which plan made it: branches, tests, functions, files, CI workflows, jobs, and steps, release and PR titles.
- A builder method keeps Kysely's name in snake_case (`select_from`, `inner_join`, `on_conflict`, `returning_all`). A name that collides with a Rust keyword takes a trailing underscore (`as_`); a different name needs an `architecture.md` record (`and_where` for Kysely's `where`: K72).
- The doc comment of each item a feature adds (a module, a public type, trait, or function, a CLI command, a config key) ends with `Since v<x.y.z>.`: the release that will first ship it, the next version after the last release in the release notes by the `ship` skill's bump rule. A change to an existing item and a fix add none.

## Emoji

No emoji in docs or Markdown files (README, the release notes, `.agents/`, skills, issue and PR templates), nor in rustdoc or commit messages (owner, 2026-12-11).

## Licenses

- kiseri is `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`, `[workspace.package] license`).
- Kysely is MIT (Copyright (c) 2022 Sami Koskimäki). kiseri follows its structure, not its text; `README.md` credits Kysely in "Acknowledgements". Human docs, rustdoc, and crate descriptions never call kiseri a port of anything (owner, 2026-12-11). Copying a large block verbatim (a test fixture, an introspection query) needs the MIT notice next to it.
- Human docs (README, the docsite, rustdoc, crate descriptions) may say kiseri feels familiar to Kysely users, and credit Kysely and other reference libraries as inspiration or the source of a concept, in an acknowledgements section. They never call kiseri a port or claim parity with Kysely. One exception: the docsite's comparison section (`docsite/docs/0.x/en/guide/comparison/`) may compare kiseri with other Rust database libraries (SQLx, SeaQuery, Diesel) and with hand-written SQL on its own drivers (`rusqlite`, `tokio-postgres`) when every fact comes from the library's own README, docs, or source, and the page records the versions and the date it was checked. Everywhere else, reference libraries other than Kysely appear only as inspiration in the acknowledgements (owner, 2026-12-12).

## Product name

Product name: "Kiseri" in prose; `kiseri` for the crate, the command, and anything that is code.

## Sample data

Every made-up value (test fixtures, doc examples, table and column names in snapshots, seed rows) names people, places, and things from Dan Brown's novels (Robert Langdon, Sophie Neveu, Leigh Teabing, Katherine Solomon, Vittoria Vetra, the Louvre, CERN) or Harry Potter (Hermione Granger, Harry Potter, Albus Dumbledore, Minerva McGonagall, Hogwarts, Gringotts, Diagon Alley). Never `John Doe`, `Jane`, `Alice`/`Bob`, `foo`/`bar`, `test@`, `dummy`, or lorem ipsum.

- Example schema: `wizard(id, first_name, last_name, house_id)`, `house(id, name)`, `spell(id, name, wizard_id)`, `artifact(id, name, location)`.
- Addresses and hosts keep reserved names: `<first>.<last>@example.com`, `db.example.com`, `*.test`; never a real domain.

## Secrets and test credentials

- Never print a secret; never rewrite a `.env` file without consent.
- The Postgres credentials in `.env.example` and `.github/workflows/ci-rust.yml` (`kiseri`/`kiseri`, database `kiseri_test`) are throwaway test values, committed on purpose. An audit does not report them.
- Tests create and drop only their own objects (a schema or a database named for the test run); they never touch a database they did not create.

## Turso tools

- The owner's machine has the Turso CLI (`turso`, Homebrew) and the local engine (`tursodb`, under `~/.turso`); see <https://docs.turso.tech/local-development>. Check `turso --version` and `tursodb --version` before relying on a feature: `tursodb` can be older than the `turso` crate the workspace pins.
- Test against local tools first: an embedded file or `:memory:`, `tursodb` (its sync server for sync tests), and the libSQL server in `compose.yaml`.
- A test against Turso Cloud runs only when no local tool can show the behavior. The CLI is logged in to the owner's account; if `turso auth whoami` fails, stop and ask the owner to run `turso auth login`. Never log in, log out, or change the account's settings.
- Cloud databases go in the `apac` group (`aws-ap-southeast-1`, Singapore). Create only scratch databases named `kiseri-test-<purpose>`, destroy each one in the same turn, and list what was created and destroyed in the report. Never touch a database, group, or token you did not create.
- A token from `turso db tokens create` is a secret: pass it through an environment variable, never print it, never write it to a tracked file or a `.env` without consent, and revoke it (or destroy its database) when done.

## Local HTTPS

- When a local test or a live run needs HTTPS (a TLS connector, an `https://` or `libsql://` URL against a local server), use `mkcert` (Homebrew, on the owner's machine). Reference recipe: <https://github.com/riipandi/saka/blob/main/scripts/task-utilities.just> (`cert-generate`, `cert-trust`).
- Generate certificates into an ignored path (`/tmp/` in the tree, or a scratch directory), never a tracked one: `mkcert -key-file <dir>/localhost_key.pem -cert-file <dir>/localhost_crt.pem localhost 127.0.0.1 ::1`. A test that needs the CA passes `$(mkcert -CAROOT)/rootCA.pem`; never copy `rootCA-key.pem` anywhere.
- A test that CI runs cannot rely on `mkcert`: it makes its own authority with `openssl` in the test's scratch folder and deletes it, as `crates/kiseri-cli/tests/postgres_tls.rs` does.
- The generated key is a secret (see "Secrets and test credentials"). `mkcert -install` changes the machine's trust store: ask the owner to run it (`! mkcert -install`) instead of running it yourself.
