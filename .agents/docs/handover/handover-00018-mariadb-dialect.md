---
status: done
created: 2026-12-21T01:38:34+07:00
plan: plan-00018-mysql-and-mariadb
---

# Handover: MariaDB, the async `Context::connect`, and Postgres TLS shipped in v0.4.0

## Outcome

Released 2026-12-21: PR #78 merged at `449432e`, the release PR #80 at `821266a`, tag `v0.4.0`. The release workflow published all eight crates to crates.io, the archives and `kiseri.rb` to the GitHub Release, the Homebrew tap, and `ghcr.io/riipandi/kiseri:0.4.0` for amd64 and arm64. The open threads below that name the merge or the release are closed; issue-00010 is now plan-00018 Phase 22 (v0.5.0).

## What this session did

Executed plan-00018 phases 16 to 20 on `feat/mariadb-dialect` (draft PR #78). `kiseri-mysql` has `MariadbDialect`, `AnyMysqlDialect`, and `kiseri_mysql::connect(url).await`, which reads `select version()` and returns the matching dialect (K144 to K148). The conformance suite runs on MariaDB 10.11, 11.4, and 11.8, locally and in CI (`just test-mariadb`). The CLI accepts `mariadb://`, reads the flavor from the server for every MySQL-family URL, and reaches Postgres over TLS by the URL's `sslmode`. `Context::connect` is `async`, the one breaking change of the release. The docsite has a full MariaDB page and every CLI, limitations, roadmap, FAQ, comparison, and drivers page updated in both languages.

Ledger moves in this slice: plan-00018 phases 16 to 20 `done` (the plan stays `in-progress` for v0.5.0, phases 21 and 22); roadmap-00002 DR-4 and roadmap-00003 RI-9 `landed`; issue-00010 opened; handover-00016 and handover-00017 marked `done` and moved to `archive/` (v0.3.0 and v0.3.1 shipped); `index.md` current.

## Commits (this slice)

- `7625e34` (phase 16) `MariadbDialect`, flavor detection, `connect` (K144 to K148). `4e3d4c6` (phase 17) the suite on MariaDB, `just test-mariadb`, CI on 10.11, 11.4, and 11.8. `73ab3b6` the validation rule names the MariaDB suite.
- `15c0f89` `Clause::ForShare` and `Clause::JsonOperatorChain`, refused by MariaDB (K149, K150): the owner approved the two new public variants.
- `f039b7d` (phase 18) `mariadb://` in the CLI (K151). `b2e64aa` `feat(cli)!:` `Context::connect` is `async`, so library and binary read the flavor alike; the owner picked this over a sync `connect` that guesses from the scheme.
- `2a4cbb2` (phase 19) Postgres TLS in the CLI (K152; new direct dependencies `tokio-postgres-rustls`, `rustls`, `webpki-roots`, approved). `124a814` issue-00010, the missing private CA.
- This commit (phase 20) `docs: document MariaDB and Postgres TLS in the CLI`: the docsite in both languages, the READMEs, `PRODUCT.md`, the ledger, and this handover.

## Owner picks that changed the plan

- **`for share` and the `->` and `->>` chain are refused on MariaDB (2026-12-21).** Two new `#[non_exhaustive]` variants of `Clause`, `Since v0.4.0`, so the compiler says so when the query compiles and not when the server answers 1064.
- **`Context::connect` is async (2026-12-21).** A breaking change to a v0.1.0 item, listed under **Breaking** in the release notes.
- **`prefer` is the CLI's Postgres default, with libpq's meaning (2026-12-21).** TLS when offered and no certificate check; `verify-full` is the strict mode; `allow` and `verify-ca` are refused so a stricter mode is never run as a looser one. A private CA is not supported (issue-00010).

## Validation (the v0.4.0 rows)

| Check | Result |
| --- | --- |
| `just verify` (fmt, check, clippy `-D warnings`, nextest, deny) | exit 0 |
| `cargo hack check --workspace --each-feature` | exit 0 |
| `cargo +1.90.0 check --workspace --all-features` | exit 0 |
| `just test-sqlite`, `test-pg`, `test-turso`, `test-libsql` | exit 0 each |
| `just test-mysql` | exit 0; 217 passed, 0 ignored |
| `just test-mariadb` | exit 0; 125 passed, 0 ignored, 115 conformance cases on MariaDB 11.4 |
| MariaDB 10.11 and 11.8 | the suite ran locally in phase 17 and runs in CI |
| `cargo deny check` | clean |
| `cargo audit` | one advisory, RUSTSEC-2026-0258 (`h2` 0.3.27 via `libsql`), the same one `deny.toml` ignores with its reason |
| `cargo publish --workspace --dry-run --locked --no-verify` | eight crates package. Without `--no-verify` the verify build of `kiseri-mysql` fails: it compiles against the published `kiseri` 0.3.1, which lacks `Clause::ForShare`. It passes once the release commit moves the workspace to 0.4.0 |
| Docsite | `rumdl check` clean; `check-locales.mjs` "locales match"; `just docsite-build` builds 156 pages with no dead-link report |
| CLI live runs | MariaDB 11.4 and MySQL 8.4: `migration:*`, `seed:run`, `sql`, `database:*`. Postgres over TLS against a throwaway `hostssl`-only server: `require` and `prefer` encrypt, `verify-full` fails on the self-signed certificate, `verify-ca` and `allow` are refused, no password leaked |
| Docsite snippets | the MariaDB page's snippets ran against MariaDB 11.4 in a scratch crate with path dependencies |
| Semver | `cargo-semver-checks` is not installed locally, and CI's job assumes a minor bump while the version is still 0.3.1, so neither shows the `Context::connect` change. The release run should use `cargo semver-checks --workspace --release-type minor` after the bump |

## State of the tree

- Branch `feat/mariadb-dialect`, draft PR #78, CI green on the commits before this one. `main` carries v0.3.1. The version is still 0.3.1 and `## Unreleased` of `releases.md` holds the MariaDB and CLI entries, including the **Breaking** bullet.
- MySQL 8.4 (`127.0.0.1:3306`), MariaDB 11.4 (`127.0.0.1:3307`), Postgres, and libSQL containers were left running.

## What stays open

- **The merge and the v0.4.0 release** wait for the owner's word (`ship`; steps in `.agents/skills/ship/references/release.md`). The release commit moves the workspace and the `kiseri*` path dependencies to 0.4.0, `## Unreleased` becomes `## v0.4.0`, and the install snippets and image tags that still say 0.3 move with it.
- **issue-00010:** a private CA for the CLI's Postgres `verify-full`. The owner picks the shape (`sslrootcert` in the URL is the likely one).
- **issue-00008 (runner test flake)** is still open.
- **Phases 21 and 22 (v0.5.0)** are pending.

## Traps

- **`just test-mysql` and `just test-mariadb` stop with "set MYSQL_URL" or "set MARIADB_URL"** when the variable is not exported. An agent must not read or source `.env`: export the compose URLs on the command line, with the right ports (3306 and 3307); an unquoted list of URLs in zsh does not word-split and sends MariaDB runs to MySQL.
- **A MariaDB `json` column is `longtext`**, so it decodes to text, and the conformance profile marks it. `sleep()` cancels unevenly after `KILL QUERY` on MariaDB, so its cancellation case reads a long sequence instead.
- **`Context::open` reaches the server** for a MySQL-family URL, so a CLI test against an unreachable host now fails at the connect and not at the first statement.
- **The pool's flavor warning is only a log line:** `MysqlDialect` on a MariaDB server runs, and a `returning` then fails at the server.
