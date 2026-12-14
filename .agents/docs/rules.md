# Rules

updated: 2026-12-15T02:12:51+07:00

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
| A public item | its rustdoc, and `README.md` when the front page example changes |
| A user-visible change (API, emitted SQL, CLI) | the `[Unreleased]` section of `CHANGELOG.md` (Keep a Changelog) |
| Any user-visible change (a feature, a fix, a status change) | the pages of `docsite/docs/` that describe it, in the same change, with every Rust snippet run before it lands |
| A CLI command, flag, or config key | `docsite/docs/` (the Rspress site, published to GitHub Pages) and the command's `--help` |
| Product purpose, users, principles | `PRODUCT.md` |
| Setup or contribution steps | `CONTRIBUTING.md` |
| A new or moved agent document | `index.md` |

## Dependencies

- A new dependency needs the owner's approval. Declared once in `[workspace.dependencies]` with the full version and only the features used (`rust.md`, "Rust code").
- Approved so far (owner, 2026-12-11), each landing with the first code that uses it:
  - Drivers: `tokio-postgres` and `deadpool` (core, no runtime; `kiseri-postgres`), `rusqlite` (`kiseri-sqlite`), `turso` (`kiseri-turso`), `libsql` (`kiseri-libsql`); `tokio` for `kiseri-postgres` and `kiseri-cli`, and as a dev-dependency of `kiseri-sqlite` for the README doc test (owner, 2026-12-12).
  - Runtimes for `kiseri-postgres` (owner, 2026-12-14): `async-io` and `async-net`, optional behind `runtime-smol`; `deadpool` (core) replaced `deadpool-postgres`, which is removed.
  - Core: `thiserror`, `futures-core`; feature-gated `jiff`, `uuid`, `serde_json`, `tracing`; `sha2` for migration checksums.
  - Macros: `syn` 3, `quote`, `proc-macro2` (`kiseri-macros`).
  - CLI: `clap` (derive), `clap_complete`, `toml`, `serde`, and `serde_json` (writes the JSON of `kiseri sql`; owner, 2026-12-14). `kiseri-cli` turns on the `json`, `uuid`, and `jiff` features of `kiseri` and `kiseri-postgres` so Postgres columns of those types print. `.env` files are read by kiseri's own parser, not `dotenvy`.
  - Tests: `insta` for SQL snapshots.
  - Docsite (dev dependencies, pinned exactly): `@fontsource-variable/geom` and `@fontsource-variable/jetbrains-mono`, the self-hosted fonts (owner, 2026-12-12).
- No backward compatibility (early-stage project): a replaced name or shape is removed, not aliased.
- Supply chain: `cargo deny check` (advisories, bans, licenses, sources; `deny.toml`) is part of `just verify`. `.github/dependabot.yml` opens one weekly pull request for cargo and one for GitHub Actions, minor and patch grouped, after a three-day cooldown.

## Comments and names

- A comment carries what the code cannot: a why, a contract, a trap. It never restates the next line.
- A comment in code or config (Rust, `Cargo.toml`, workflows, `justfile`) never cites a plan, a roadmap entry, a decision ID, or a doc file; it states the reason itself. The trail lives in the ledger and the commit message. Only files under `.agents/docs/` carry plan numbers.
- Names say what a thing does, never which plan made it: branches, tests, functions, files, CI workflows, jobs, and steps, release and PR titles.
- A builder method keeps Kysely's name in snake_case (`select_from`, `inner_join`, `on_conflict`, `returning_all`). A name that collides with a Rust keyword takes a trailing underscore (`as_`); a different name needs an `architecture.md` record (`and_where` for Kysely's `where`: K72).
- The doc comment of each item a feature adds (a module, a public type, trait, or function, a CLI command, a config key) ends with `Since v<x.y.z>.`: the release that will first ship it, the next version after the last `CHANGELOG.md` release by the `ship` skill's bump rule. A change to an existing item and a fix add none.

## Emoji

No emoji in docs or Markdown files (README, `CHANGELOG.md`, `.agents/`, skills, issue and PR templates), nor in rustdoc or commit messages (owner, 2026-12-11).

## Licenses

- kiseri is `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`, `[workspace.package] license`).
- Kysely is MIT (Copyright (c) 2022 Sami Koskimäki). kiseri follows its structure, not its text; `README.md` credits Kysely in "Acknowledgements". Human docs, rustdoc, and crate descriptions never call kiseri a port of anything (owner, 2026-12-11). Copying a large block verbatim (a test fixture, an introspection query) needs the MIT notice next to it.
- Human docs (README, the docsite, rustdoc, crate descriptions) may say kiseri feels familiar to Kysely users, and credit Kysely and other reference libraries as inspiration or the source of a concept, in an acknowledgements section. They never call kiseri a port or claim parity with Kysely. One exception: the docsite's comparison section (`docsite/docs/0.x/guide/comparison/`) may compare kiseri with other Rust database libraries (SQLx, SeaQuery, Diesel) and with hand-written SQL on its own drivers (`rusqlite`, `tokio-postgres`) when every fact comes from the library's own README, docs, or source, and the page records the versions and the date it was checked. Everywhere else, reference libraries other than Kysely appear only as inspiration in the acknowledgements (owner, 2026-12-12).

## Sample data

Every made-up value (test fixtures, doc examples, table and column names in snapshots, seed rows) names people, places, and things from Dan Brown's novels (Robert Langdon, Sophie Neveu, Leigh Teabing, Katherine Solomon, Vittoria Vetra, the Louvre, CERN) or Harry Potter (Hermione Granger, Harry Potter, Albus Dumbledore, Minerva McGonagall, Hogwarts, Gringotts, Diagon Alley). Never `John Doe`, `Jane`, `Alice`/`Bob`, `foo`/`bar`, `test@`, `dummy`, or lorem ipsum.

- Example schema: `wizard(id, first_name, last_name, house_id)`, `house(id, name)`, `spell(id, name, wizard_id)`, `artifact(id, name, location)`.
- Addresses and hosts keep reserved names: `<first>.<last>@example.com`, `db.example.com`, `*.test`; never a real domain.

## Secrets and test credentials

- Never print a secret; never rewrite a `.env` file without consent.
- The Postgres credentials in `.env.example` and `.github/workflows/ci-rust.yml` (`kiseri`/`kiseri`, database `kiseri_test`) are throwaway test values, committed on purpose. An audit does not report them.
- Tests create and drop only their own objects (a schema or a database named for the test run); they never touch a database they did not create.
