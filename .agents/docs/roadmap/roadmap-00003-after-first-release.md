---
status: living
created: 2026-12-18T09:49:07+07:00
updated: 2026-12-21T01:39:14+07:00
references: archive/roadmap-00001-port-phases.md, architecture.md
---

# Roadmap: after the first release

> Improvements parked after v0.1.0, each with the unlock that would take it. The port's phases closed with v0.1.0 (archive/roadmap-00001); its parked entries moved here with their IDs. New databases live in roadmap-00002.

## Status

| ID | Entry | Status | Where | Updated |
| --- | --- | --- | --- | --- |
| RI-7 | Windows runner testing | parked (owner-deferred 2026-12-15; unlock: a Windows user or a Windows CI target) | `architecture.md` D61 | 2026-12-14 |
| RI-8 | Views, schemas, and custom types in the schema builders | parked (owner-deferred 2026-12-18; unlock: the owner picks it) | `architecture.md` K34 | 2026-12-18 |
| RI-9 | TLS in the `kiseri` CLI | landed for Postgres (plan-00018 phase 19; ships in v0.4.0), with a private root CA (phase 22; ships in v0.5.0); libSQL TLS stays parked on `libsql` moving to `hyper` 1 | this file | 2026-12-21 |
| RI-10 | Postgres `numeric`, array, `interval`, and `inet` values | parked (owner-deferred 2026-12-18; unlock: the owner picks it) | this file | 2026-12-18 |
| RI-11 | Release the connection after a `stream_as` decode error | landed (plan-00018 phase 14, 4f68c2b; ships with v0.3.1) | this file | 2026-12-20 |
| RI-12 | Harden the release workflow | landed (plan-00018 phase 2, 6c00624; ships with v0.3.0) | this file | 2026-12-20 |
| RI-13 | Check public API changes with `cargo-semver-checks` | landed (plan-00018 phase 2, 6c00624; ships with v0.3.0) | this file | 2026-12-20 |

## Moved from the port roadmap

RI-7 was parked from the CLI phase; RI-8 to RI-10 were left out of v0.1.0 on 2026-12-18 (plan-00016, picks R2, R4, and R5). The docsite roadmap page lists RI-8 to RI-10 under "Not scheduled yet", and `limitations.md` says what a user does meanwhile.

### RI-7: Windows runner testing

- status: parked (owner-deferred 2026-12-15; unlock: a Windows user or a Windows CI target) · updated 2026-12-15

The runner that hands Rust migrations to the user's binary (`crates/kiseri-cli/src/runner.rs`) splits its command line without a shell and starts the program with `std::process::Command`. The tests have run on macOS and Linux only; Windows path and quoting rules are unchecked.

**Unlock:** a report from a Windows user, or the owner adding a Windows target to CI. **First move:** run `tests/rust_migrations.rs` on Windows and fix what fails, starting with `split` and the program lookup.

### RI-8: Views, schemas, and custom types in the schema builders

- status: parked (owner-deferred 2026-12-18; unlock: the owner picks it) · updated 2026-12-18

The schema builders cover tables and indexes (`create_table`, `alter_table`, `create_index`, `drop_*`); `crates/kiseri/src/schema/` has no builder for a view, a schema, a type, or a comment. Kysely has them (`create_view`, `create_schema`, `create_type`), and K34 records the gap. The introspectors already read views. Until then a raw statement (`sql::raw(..).execute(&db)`, plan-00016 R3), a SQL migration file, or `kiseri sql` runs that DDL.

**Unlock:** the owner picks it; it grows the public builder API, so it goes through a plan. **First move:** read Kysely's `create-view-builder.ts`, `create-schema-builder.ts`, and `create-type-builder.ts` at the pinned commit and write down which options SQLite and Postgres can run.

### RI-9: TLS in the `kiseri` CLI

- status: landed (plan-00018, phase 19, `2a4cbb2`; the CLI reaches Postgres over TLS in v0.4.0, on `tokio-postgres-rustls` with `ring` and `webpki-roots`, K152; the CLI already reaches MySQL over TLS in v0.3.0, K141); a private root CA through `sslrootcert`, and `verify-ca` on Postgres, landed in plan-00018 phase 22 (v0.5.0, K156; issue-00010), and `verify-ca` on MySQL and MariaDB is issue-00011 · updated 2026-12-21

The CLI connects to Postgres through `PostgresDriver::connect`, which builds its pool with `NoTls` (`crates/kiseri-postgres/src/pool.rs:137`), so a URL with `sslmode=require` fails. The library already takes a connector through the `tls` feature and `PostgresDriverBuilder::tls` (RI-4); the binary bundles none, and bundling one is a new dependency (`rules.md`, "Dependencies").

**Landed:** the owner approved `tokio-postgres-rustls` with `rustls` and `webpki-roots`, and the URL's `sslmode` picks the connector (`crates/kiseri-cli/src/tls.rs`; `docsite/docs/0.x/en/guide/cli/configuration.md`, "Postgres over TLS"). TLS to libSQL is still refused (issue-00009), and a private root CA landed in v0.5.0 (`sslrootcert`, K156).

**Unlock (as written before):** the owner approves a TLS crate (`postgres-native-tls` or `tokio-postgres-rustls`, with the build and size cost of each). **First move:** compare the two against the CLI's release archives (Linux through zigbuild), then build the driver with `PostgresDriverBuilder::tls` from the URL's `sslmode`.

### RI-10: Postgres `numeric`, array, `interval`, and `inet` values

- status: parked (owner-deferred 2026-12-18; unlock: the owner picks it) · updated 2026-12-18

`Value` has no decimal, array, interval, or network variant (`crates/kiseri/src/value.rs:12-47`). A `numeric` column reads as its exact decimal text (`crates/kiseri-postgres/src/decode.rs:68`); an array, `interval`, or `inet` column fails the row with `Error::Decode`. Text does not bind to a `numeric` column. A new `Value` variant touches every dialect, `FromRow`, and `schema:generate`.

**Unlock:** the owner picks it; it changes a public enum, so it goes through a plan, and a decimal type needs a crate choice (a new dependency). **First move:** list which Postgres types the conformance suite should round-trip, then decide between new `Value` variants and an opaque variant that keeps the text form.

## Found while releasing v0.1.0

### RI-11: Release the connection after a `stream_as` decode error

- status: landed (plan-00018 phase 14, 4f68c2b: a decode error drains the remaining chunks and frees the connection, with a conformance case on every driver; ships with v0.3.1) · updated 2026-12-20

A row that `stream_as` cannot decode ends the stream while the driver query still runs, so the stream holds its connection until it is dropped, and the drop cancels the query and aborts an enclosing transaction. A database error does not have this problem since `514aaae`, which frees the connection when the stream ends. The rustdoc of `stream` and `running-queries/streams.md` document the decode case.

**Unlock:** a user report, or the owner picks it. **First move:** decide between draining the remaining chunks after a decode error (frees the connection, reads the rest of the result) and keeping today's behavior; then add a conformance case on both databases.

### RI-12: Harden the release workflow

- status: landed (plan-00018 phase 2, 6c00624: 17 actions pinned by SHA with their tags, the tap and crates.io tokens moved to the steps that use them, the formula placeholder check made to fail the step; ships with v0.3.0) · updated 2026-12-20

`.github/workflows/release.yml` pins its actions by major tag (`@v7`, `@v2`), not by commit SHA, and the `homebrew` job sets the tap token in job-level `env`, so every step of that job can read it. The v0.1.0 run (`50166825641`) passed with both as they are.

**Unlock:** the owner picks it. **First move:** pin each action to the SHA of its current tag with the tag in a comment, and move the tap token to the one step that pushes.

### RI-13: Check public API changes with `cargo-semver-checks`

- status: landed (plan-00018 phase 2, 6c00624: a non-blocking `Public API changes` job in `ci-rust.yml`; on this branch it reports the node struct fields and the `ModifyColumn` variant, which the v0.3.0 release notes list as `Breaking:`; ships with v0.3.0) · updated 2026-12-20

v0.1.0 is the first published version, so from v0.2.0 on a release can be compared with the last one on crates.io. Before 1.0 a breaking change raises the minor number (`ship/references/release.md`, "Version"), so a check would confirm the bump, not block it.

**Unlock:** the owner picks it; the tool is a new CI dependency. **First move:** run `cargo semver-checks --workspace --baseline-version 0.1.0` locally against the v0.2.0 branch and see what it reports.
