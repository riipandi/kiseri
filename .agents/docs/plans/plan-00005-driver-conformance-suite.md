---
status: approved
created: 2026-12-14T18:22:18+07:00
updated: 2026-12-14T20:14:52+07:00
phases:
    - id: 1
      title: Conformance harness and query execution cases
      status: done
      note: "kiseri-conformance (Harness, Fixture, Profile, conformance_tests!, seed, 9 cases) runs on SQLite and Postgres. Moved: SQLite execute.rs 7 (select_with_join_where_order_and_limit, select_group_by_having_distinct_offset_and_in_list, a_null_condition_matches_null_rows, take_first_variants, insert_reports_the_row_id_and_count, insert_with_returning_returns_rows, update_and_delete_report_their_counts); Postgres postgres.rs 2 (select_with_where_join_order_limit_and_offset, insert_update_and_delete_report_what_they_changed). Kept: SQLite execute.rs 11, all for phase 2 (storage-class decode, FromRow, syntax, missing table, five constraint kinds, decode error, second statement); Postgres postgres.rs 14, of which phase 2 takes 7 (int binding, numbers and bytes, FromRow, constraint kinds, json, uuid, dates) and the other 7 stay driver-only (debug output, connect, unreachable, malformed URL, busy pool, ten-thousand-row stream, write with returning stream). Start 102 SQLite and 63 Postgres; now 95 and 61 hand-written plus 9 conformance cases per driver. The cases need no product fix."
    - id: 2
      title: Values, row decoding, and error kinds
      status: done
      note: "16 more cases (25 in all): core Value round trips, quotes and Unicode, null and text decode, FromRow through execute_as, decode error column, syntax, missing table, unique, primary key, foreign key, not null, check, second statement; json, uuid, jiff generated only when the driver crate's feature is on. Profile gains native_value_types (D43), unique_violation_code, primary_key_violation_code, missing_table_code; no new K-row. Moved: SQLite execute.rs all 11, replaced by one SQLite-only test (error_messages_are_sqlites_own: SQLite's message text and the offset-without-limit syntax error) and values.rs 6 (file deleted); Postgres postgres.rs execute_as_decodes_rows_into_a_derived_struct and uuid_binds_to_uuid deleted. Postgres trimmed to what is driver-only: constraint_errors_carry_the_sqlstate_and_keep_the_detail_out_of_their_text (constraint, schema, detail), json_binds_to_a_json_column (plain json type), a_utc_instant_does_not_bind_to_a_zoneless_column. Kept whole as Postgres server-type tests: parameters_bind_to_int2_int4_and_int8_columns, numbers_text_and_bytes_round_trip. Now 79 SQLite and 59 Postgres hand-written tests plus 25 cases per driver (was 95 and 61). The shared second-statement case asserts only that the statement fails and nothing runs, no longer the SQLite Driver error variant. The cases need no product fix."
    - id: 3
      title: Transactions and connection pinning
      status: done
      note: "15 more cases (40 in all): commit on Ok, rollback on Err and on a user error, nested savepoints, a failed statement undone by a savepoint, a savepoint name that carries no SQL, settings, a dropped transaction, a dropped transaction future, committed and rolled back transactions refusing use, a failed statement aborting the transaction where the profile says so, a swallowed error, the outer db inside a transaction, a connection block pinning one connection (a temporary table lives only on the pinned connection). Profile gains single_connection (D6, K20), transaction_settings (D47: SQLite ignores both, as Kysely does), aborts_after_error (K23), and the dialect text endless_number and slow_number for phase 4; no new K-row. Fixture gains the driver (cases read chunks and hold connections through it) and Fixture::chunks; the Postgres harness runs a pool of two with a one-second wait (was eight, 300 ms) and SQLite waits 300 ms for its connection, so a leaked connection fails a case soon. cancels_on_server is not a field: the shared cancellation cases assert only that the connection comes back, and what the server saw stays in the Postgres tests. Moved: SQLite transaction.rs 12 (commit, rollback, user error, nested savepoints, savepoint name, settings, dropped transaction, dropped future, committed, rolled back, outer db busy, connection pin); Postgres transaction.rs 13 (those plus failed statement and savepoint, aborted commit, swallowed error, settings, outer db on another connection). Kept: SQLite transaction.rs the two on-conflict-rollback tests (SQLite DDL); connection.rs all 8 (acquire timeouts, waiters, worker order, file database); Postgres the pool accounting of a connection block (renamed a_connection_block_holds_one_connection_of_the_pool). The streams and cancellation tests in both transaction.rs files stay for phase 4. The Postgres SQLSTATE 25006 of a read-only write is no longer asserted: the case asserts a database error, and the code mapping is the error-kind cases. Now 67 SQLite and 46 Postgres hand-written tests plus 40 cases per driver (was 79 and 59). The cases need no product fix."
    - id: 4
      title: Streams and cancellation
      status: done
      note: "14 more cases (54 in all): every row one at a time, stream_as, ten thousand rows in bounded chunks (chunks of 100, and 3,000 ending in a short chunk, in order), an empty result, a zero chunk size, a failing statement ending the stream, a statement without rows, a write with returning, a stream inside a transaction, a dropped stream freeing the connection, a dropped chunk stream leaving its connection usable, a dropped long query (default, CancelQuery, KillSession), a dropped long stream, IgnoreQuery letting the statement finish. Fixture::chunks reads a query through the driver trait, which Kiseri does not expose; kiseri-conformance gains futures-core (already a workspace dependency) for Stream. Profile gains stream_reports_counts, which restates the new K69 and issue-00005 (the Postgres stream yields no chunk for a write without returning, so its count is lost: too large for a P5 fix, so the case asserts the current behavior), and the dialect text endless_number and slow_number. The cancel cases run three rounds each against the Postgres pool of two, and settle() then takes both connections at once, so a cancel that never ran fails the case and none is left to run after the runtime is dropped (without it a last victim slept 30 s and the schema drop waited). Mutation-checked: forcing IgnoreQuery in the long-query case fails it on Postgres. Moved: SQLite stream.rs all 6 (file deleted) and transaction.rs 7 (stream every row, stream_as, stream in a transaction, dropped stream, long query, long stream, IgnoreQuery); Postgres postgres.rs 2 (ten thousand rows in chunks, write with returning streamed) and transaction.rs 4 (stream every row, stream_as, stream in a transaction, dropped stream). Kept: SQLite the two on-conflict-rollback tests; Postgres what only the server can show, in cancellation.rs (renamed from transaction.rs): dropped query cancelled on the server, control connection and pool size, stale cancel on a reused connection (150 rounds), dialect default and builder override, IgnoreQuery keeping the statement running and the connection held (renamed), KillSession ending the backend, Error::Cancelled from another session, a query dropped inside a transaction; the pool accounting of a connection block moved to postgres.rs. Now 54 SQLite and 40 Postgres hand-written tests plus 54 cases per driver (was 67 and 46). The cases need no product fix."
    - id: 5
      title: Schema, introspection, and migrator cases
      status: done
      note: "34 more cases (88 in all): schema 6 (text default with a quote and a backslash, create table with defaults, check, unique, foreign key with cascade, create table as and drop, the alter table forms both support, indexes enforcing uniqueness, DDL inside a transaction and rolled back with it), introspection 3 (tables, views, and columns of the seed and a made table; the migration table hidden unless asked; through a transaction), migrator 25 (the table's columns, one batch, the next batch, up, rollback batch, down, to, reset, a failing migration, NO TRANSACTION, a failing down, a down that is missing, checksum, out of order, a missing file, duplicate versions, a file that does not parse, status without creating the table, hooks, three Rust migration cases, the table name, a folder, two migrators polled on one task). The migrations make owl, broom, and cauldron, since the seed owns house, wizard, and spell. Fixture gains schema (Postgres lists only its case's schema) and run (setup statements the builders cannot express, such as a view). No Profile field and no K-row: SQLite and Postgres agree on every asserted behavior, so the type names and a primary key's nullability, which differ, stay in the driver tests. Moved: SQLite schema.rs all 6 (file deleted), introspect.rs 1 (through a transaction), migration.rs 25 of 26; Postgres schema.rs 2 (both text defaults), introspect.rs 2 (migration table hidden, through a transaction), migration.rs 4 (up, down, and batches; a failing migration; two migrators; status without the table). Kept: SQLite introspect.rs 6 (schema names, exact type names, implicit and composite auto-increment, SQLite internal tables, compile-only dialect), migration.rs 1 (the Migrator table's type names), migrations_macro.rs 4 (the macro's output, not driver behavior); Postgres schema.rs 4 (identity, generated, deferrable; temporary tables and drop cascade, renamed; the PG alter forms; access method and index cascade, renamed), introspect.rs 2 (schema names, exact type names, enums, comments, partitions), migration.rs 7 (create index concurrently, a function block, the advisory lock held and released, a waiting migrator, a dropped run, a same-named table in another schema, the table's column types). Now 22 SQLite and 32 Postgres hand-written tests plus 88 cases per driver (was 54 and 40). The cases need no product fix."
    - id: 6
      title: Contributor docs and docsite sync
      status: pending
      note: —
    - id: 7
      title: Agent docs sync, ledger close, handover
      status: pending
      note: —
    - id: 8
      title: Final validation
      status: pending
      note: —
---

# Run one behavior suite against every driver

## Objective

Every driver crate writes its own integration tests today, so the SQLite and Postgres suites overlap without matching: a behavior proven on one driver is unproven on the other, and the Turso and libSQL drivers would copy the SQLite tests a third and fourth time. This plan writes the driver-facing behavior once, as cases generic over a harness, and runs it against SQLite and Postgres, with every intended difference between drivers declared in one profile instead of implied by a missing test. SQL-text tests (`crates/kiseri/tests/`) and driver-only behavior (the SQLite worker, the Postgres pool and advisory lock) stay where they are; the plan adds no public API to a published crate.

## Current state (verified in the tree, 2026-12-14)

- **Two hand-written suites.** `crates/kiseri-sqlite/tests/` holds 102 tests (`connection`, `execute`, `introspect`, `migration`, `migrations_macro`, `schema`, `stream`, `transaction`, `values`); `crates/kiseri-postgres/tests/` holds 63 (`introspect`, `migration`, `postgres`, `schema`, `transaction`), counted with `grep -c '#\[test\]\|#\[tokio::test'`.
- **The same behavior, tested on one side only.** SQLite tests an empty stream, a zero chunk size, a failing statement ending a stream, a statement without rows streaming its counts, take-first variants, a null condition, syntax and missing-table error kinds, decode errors naming the column, and a second statement in one query (`kiseri-sqlite/tests/stream.rs:68-105`, `execute.rs:94-358`); Postgres has none of these. Postgres tests a failed statement undone by a savepoint and a closure that swallows the error (`kiseri-postgres/tests/transaction.rs:187,316`); SQLite has neither.
- **Different seeds.** SQLite seeds `house (id, name, founder)`, `wizard (…, year)`, `spell (id, name, incantation)` (`kiseri-sqlite/tests/common/mod.rs:57-66`); Postgres seeds `wizard (…, age)` and `spell (…, mana, power)` in a schema per test (`kiseri-postgres/tests/common/mod.rs`). A case cannot be shared until the data is.
- **Different runners.** SQLite tests are plain `#[test]` functions driving futures with a hand-written `block_on` (`kiseri-sqlite/tests/common/mod.rs:16`); Postgres tests are `#[tokio::test]`, run with `--include-ignored` against `DATABASE_URL` (`justfile` `test-pg`).
- **Kysely runs one suite over every dialect.** `DIALECTS` (`test/node/src/test-setup.ts:109` at the pinned commit `5c32a230`) drives each test file, which loops `for (const dialect of DIALECTS)` (`transaction.test.ts:40`) and branches on the dialect where behavior differs. This plan follows that shape.
- **Dialects live in the driver crates** (since PR #20): each driver's harness builds its `Kiseri` with `kiseri_sqlite::SqliteDialect` or `kiseri_postgres::PostgresDialect`; `kiseri-conformance` depends on `kiseri` only, so it never names a dialect and adds no cycle.
- **Empty drivers.** `kiseri-turso` and `kiseri-libsql` expose no API yet; they will be the first drivers written against the suite.

## Decisions

- **P1 (2026-12-14): cases are `async fn`s generic over a `Harness` trait; a `conformance_tests!` macro turns each into one test per driver.** The harness gives a fresh seeded `Kiseri` per case (SQLite: in memory, or a file where a case needs two connections; Postgres: a schema per case, as `common/mod.rs` does now) and runs a future on the driver's runtime (SQLite: the existing `block_on`; Postgres: a tokio runtime). One generated `#[test]` per case keeps failures named by case and lets nextest run them in parallel. Rejected: one `#[test]` looping over all cases (the first failure hides the rest); a `Box<dyn Fn>` registry (loses the test names).
- **P2 (2026-12-14): one seed for every driver.** `house`, `wizard`, `spell`, with the same columns and rows on each driver, written as each dialect's DDL text in the suite (types differ: `integer primary key` against `int4 generated always as identity`). Cases read the seed through the builders, so they never hard-code a dialect.
- **P3 (2026-12-14): differences are declared in a `Profile`, not skipped.** The harness returns a `Profile` whose fields name each intended difference: `single_connection` (the outer `db` inside a transaction returns `ConnectionBusy` on SQLite and takes another connection on Postgres, D6), `transaction_settings` (isolation level and access mode reach Postgres; SQLite ignores them), `aborts_after_error` (Postgres refuses statements after a failure until a rollback or savepoint), `cancels_on_server` (Postgres cancels with `pg_cancel_backend`; SQLite interrupts its worker), and the storage of `uuid`, `json`, and dates (a 16-byte blob and text on SQLite, native types on Postgres). A case asserts the behavior its profile names, so a new driver that differs must say how. Every field cites the `architecture.md` decision or K-row that already records the difference; a field with no record is a new difference and gets a K-row in its phase.
- **P4 (2026-12-14): a duplicate test is deleted when its case lands.** Each phase removes the driver tests its cases replace and keeps the driver-only ones (SQLite worker ordering and acquire timeouts, Postgres pool timeouts, the advisory lock, `create index concurrently`, `kill session` and the pool). Each phase note lists which tests moved and which stayed, so the count of behaviors never drops.
- **P5 (2026-12-14): a gap the suite exposes is fixed in its own commit when it is small, otherwise filed.** Running a SQLite-only case on Postgres (or the reverse) may fail. A fix of a few lines lands as `fix(<crate>): …` before the phase commit, with the case as its test; anything larger goes to `.agents/docs/issues/` and the case asserts the current behavior with a comment naming the trap, never `#[ignore]`.
- **No Kysely difference expected.** The suite is test code and follows Kysely's own structure; it changes no behavior. A difference a case uncovers is recorded as a K-row in the phase that finds it.

## Approval

The owner approved all phases (1 to 8) on 2026-12-14 with the picks below.

## Owner picks (decided 2026-12-14)

- **Q1: a new workspace crate `crates/kiseri-conformance`** with `publish = false`, a dev-dependency of each driver crate; the owner granted the new crate. Rejected: a `conformance` module in `kiseri` behind a feature (test helpers become published API); files included with `#[path]` (a driver crate's packaged tests stop building).
- **Q2: not published.** `publish = false` until a driver outside this repository needs it; the harness will change while Turso and libSQL are written. Rejected: publishing with the first release (freezes the harness early).

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| How to add a driver to the suite | `CONTRIBUTING.md`, a "Drivers" section | implement `Harness`, call `conformance_tests!`, fill the `Profile` |
| The suite as a test layer | `.agents/docs/rust.md`, "Tests"; `shape.md`, layout and commands | which tests live in the suite, which stay per driver |
| The decision | `architecture.md`, a new D entry (P1 to P5 as built) | the harness, the profile, the deletion rule |
| Profile fields | `architecture.md`, each field next to the decision or K-row it restates | no new difference without a K-row |

## Execution rules

- **Atomic commit per phase**, each with the message its heading names, pushed to this plan's draft pull request; the owner's go-ahead names the phases it covers.
- **Execution waits for the owner's go-ahead.** The closing ledger commit rides the last phase; merging waits for the owner.
- **No product change without a failing case**: product code changes only under P5, each in its own `fix` commit.
- **No new dependency.** The suite uses what the driver crates already use (`tokio`, `kiseri` with `macros`, `serde_json`, `uuid`, `jiff`).
- **Tests never touch a database they did not create**: Postgres cases create and drop their own schema, as today.
- **Per-phase validation runs before each phase's commit**: `just verify`, `just test-sqlite`, `just test-pg`, and `just hack` (the value-type cases are feature-gated).

## Phases

1. **Conformance harness and query execution cases.** The `kiseri-conformance` crate (Q1, `publish = false`), `Harness`, `Profile`, `conformance_tests!`, the shared seed, both driver harnesses; cases for select with join, where, order, limit, and offset; group by, having, distinct, `in`; a null condition; take-first variants; insert, update, and delete counts; `returning`. Delete the replaced tests in `kiseri-sqlite/tests/execute.rs` and `kiseri-postgres/tests/postgres.rs`. Validation: every case passes on both drivers; the phase note lists moved and kept tests; `grep` shows no case left in both places. _Commit: `test: run query execution cases against every driver`._
2. **Values, row decoding, and error kinds.** Core `Value` round trips and the `json`, `uuid`, and `jiff` variants behind their features (storage per `Profile`); text with quotes and Unicode is bound; `#[derive(FromRow)]` through `execute_as`; decode errors naming the column; syntax, missing table, unique, primary key, foreign key, not null, and check violations mapped to `DatabaseErrorKind`; a second statement in one query is rejected. Validation: both drivers, with and without the value features (`just hack`). _Commit: `test: check values, row decoding, and error kinds on every driver`._
3. **Transactions and connection pinning.** Commit on `Ok`, rollback on `Err` and on a user error; nested savepoints; a failed statement undone by a savepoint (`aborts_after_error`); a closure that swallows an error; a savepoint name cannot carry SQL; settings (`transaction_settings`); dropped transaction and dropped transaction future; committed, rolled back, and aborted transactions refusing more use; the outer `db` inside a transaction (`single_connection`); a `connection` block pins one connection. Validation: both drivers. _Commit: `test: check transactions and connection pinning on every driver`._
4. **Streams and cancellation.** Every row one at a time, `stream_as`, bounded chunks over ten thousand rows, an empty result, a zero chunk size, a failing statement ending the stream, a statement without rows, a stream inside a transaction, a dropped stream freeing the connection; a dropped long query interrupted (`cancels_on_server`), `IgnoreQuery` letting a statement finish. Validation: both drivers; the long-query cases finish within their existing time bounds. _Commit: `test: check streams and cancellation on every driver`._
5. **Schema, introspection, and migrator cases.** Create table with columns, defaults, and constraints; a text default with a quote and a backslash; create table as, drop table; the alter table forms both dialects support; indexes enforcing uniqueness; DDL inside a transaction; schema names and table metadata through the introspector, the migration table hidden unless asked; the `Migrator`'s batches, rollback forms, a failing migration leaving no row and no DDL, `NO TRANSACTION`, checksums, out-of-order and missing migrations, status, hooks, Rust migrations, a configurable table name, two migrators at once. Validation: both drivers; the Postgres-only lock and `create index concurrently` tests still pass in place. _Commit: `test: check schema, introspection, and migrations on every driver`._
6. **Contributor docs and docsite sync.** `CONTRIBUTING.md` gains the "Drivers" section (P1 to P3 in a contributor's words, with the commands). The docsite has no page for contributors and the suite changes no user-visible behavior; `docsite/docs/guide/drivers.md` gets one sentence saying every driver passes the same behavior suite, only if a sentence there would otherwise claim less. Validation: `just docsite-build`, `rumdl check`. _Commit: `docs: explain how a driver joins the conformance suite`._
7. **Agent docs sync, ledger close, handover.** `architecture.md` D entry and any K-row a case uncovered; `rust.md` "Tests"; `shape.md`; issues filed under P5; index rows; the next handover. Validation: claims diff-checked against the tree; `grep -c '^- status'` agrees with the index. _Commit: `docs: record the driver conformance suite and close plan-00005`._
8. **Final validation.** The matrix below over the tree as it stands. _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Suite on SQLite | `just test-sqlite` | every case, plus the SQLite-only tests |
| Suite on Postgres | `just test-pg`, three runs in a row | every case, plus the Postgres-only tests; no flake |
| Full workspace | `just verify` | 0 warnings, all tests |
| Features | `just hack` | value cases with and without `json`, `uuid`, `jiff` |
| Coverage kept | the phase notes' moved and kept lists against the 102 SQLite and 63 Postgres tests at the start | no behavior dropped |
| Packaging | `cargo package --workspace` | every published crate packages; the suite crate is not published (Q2) |
| E2E | n/a: the suite is the integration layer | — |

## Explicitly out of scope

- Turso and libSQL drivers; they join the suite when they are written.
- SQL-text tests in `crates/kiseri/tests/` (already ported from Kysely per file).
- CLI tests in `crates/kiseri-cli/tests/`.
- Publishing the suite (Q2).
