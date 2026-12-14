---
status: done
created: 2026-12-14T20:35:46+07:00
updated: 2026-12-15T00:17:54+07:00
phases:
    - id: 1
      title: Space a unary minus before its operand
      status: done
      note: "`unary_operation` spaces a `-` before an operand that starts with `-`; snapshots on both dialects; K70; issue-00001 resolved"
    - id: 2
      title: Decode errors name the variant, not the integer
      status: done
      note: "`bool` and the integer decoders no longer put the number in the message; issue-00002 item resolved"
    - id: 3
      title: Cancel threads stop when the SQLite worker is gone
      status: done
      note: "the worker's drop guard sets `Inner::worker_gone` and the cancel loop stops on it; unit test kills the worker; issue-00002 item resolved"
    - id: 4
      title: A deadline for Postgres cleanup tasks
      status: cancelled
      note: moved to plan-00008 (owner, 2026-12-14), which adds the deadline through the runtime trait's timer instead of tokio's `time` feature
    - id: 5
      title: The introspector hides a renamed migration table
      status: done
      note: "`DatabaseMetadataOptions::migration_table` hides the configured table in both introspectors (name bound; `schema.table` form; SQLite honors `main` only); conformance case on both drivers; K71; issue-00004 resolved"
    - id: 6
      title: Measure the hot-path copies and the prepare round trip
      status: done
      note: "`just bench` runs the ignored timing tests of both drivers in release; numbers in issue-00002: the SQLite clone is half the driver overhead of a 1 MiB value and nothing for a small one, the Postgres prepare is about half the per-query time on localhost; the item stays considering with a trigger"
    - id: 7
      title: Docsite sync
      status: done
      note: "schema.md documents `migration_table` (and the struct literal now needs `..Default::default()`), migrations.md points to it, CHANGELOG has the four lines; the cleanup deadline is not documented because phase 4 moved to plan-00008; the decode, unary minus, and cancellation pages already matched the tree"

    - id: 8
      title: Agent docs sync, ledger close, handover
      status: done
      note: "K70 and K71 match the tree; architecture.md, rust.md updated (SQLite cancel thread, case counts 87 and 90, decode text, K71 name check); issue-00001 and issue-00004 archived, issue-00002 stays (two items considering); handover-00007 written, handover-00006 archived"

    - id: 9
      title: Final validation
      status: done
      note: "`just verify` (715 tests), `just test-sqlite`, `just test-pg` three runs, `just hack`, `cargo nextest run -p kiseri`, `just bench`, `rumdl check`, `just docsite-build` green; `just hack` first failed on the ungated Postgres bench test, fixed by gating it on the `driver` feature; live CLI run with `table = \"schema_history\"`: `migration:run` records into it, `migration:fresh` drops it with the rest, no `kiseri_migration` created; the CLI matrix row was corrected"
---

# Close the open items of issues 1, 2, and 4

## Objective

Three issue files still carry open or parked items that the owner wants settled now, ahead of their triggers: one compiler edge (issue-00001), four driver and core leftovers from the execution audit (issue-00002), and the introspector listing a renamed migration table (issue-00004). Five items get a fix, one gets a measurement instead of a fix, and every item ends resolved or carries numbers that decide its next step. Issue-00003 and issue-00005 are out of scope.

## Current state (verified in the tree, 2026-12-14)

- **Unary minus** (issue-00001): `unary_operation` writes no space after `-` (`crates/kiseri/src/query_compiler/default_query_compiler.rs:963-969`), so `-` over the immediate `-1` compiles to `--1`, a line comment. No builder makes a unary minus today; Kysely's `visitUnaryOperation` has the same code.
- **Decode errors** (issue-00002): `FromValue` for `bool` and the integer types puts the integer it read into the message (`crates/kiseri/src/row.rs:194`, `row.rs:206`); every other decode error names only the variant (`row.rs:154`). Tests match the current text (`row.rs:339`, `row.rs:343`).
- **Dead SQLite worker** (issue-00002): the cancel thread loops until `finished >= seq` or the driver drops (`crates/kiseri-sqlite/src/driver.rs:463`); if the worker thread died, `finished` never advances and each aborted query leaves a thread waking every 5 ms.
- **Postgres cleanup** (issue-00002): `settle` and `abort` await the server with no deadline (`crates/kiseri-postgres/src/driver.rs:198`, `:213`), and `spawn_cleanup` drops the `JoinHandle` (`:179`). The workspace enables tokio with `macros` and `rt` only (`Cargo.toml:44`).
- **Hot path** (issue-00002): SQLite clones the SQL and each text or blob parameter for its worker (`crates/kiseri-sqlite/src/driver.rs:377`, `:405`, `src/worker.rs:29`); Postgres prepares every statement before running it (`crates/kiseri-postgres/src/driver.rs:415`, `:572`, `:639`), per D46. Nothing has been measured.
- **Renamed migration table** (issue-00004): `DatabaseMetadataOptions` has one field, `with_internal_tables` (`crates/kiseri/src/introspection/mod.rs:40-43`); both introspectors hide only `DEFAULT_MIGRATION_TABLE`. The CLI already knows the configured name (`crates/kiseri-cli/src/context.rs:233`, `kiseri.toml` `table`), so the issue's trigger (the CLI reads the configured name) has fired.

## Decisions

- **P1: a unary minus is followed by a space when its operand's text starts with `-`.** Text that does not start with `-` stays as it is (`-x`), so no existing snapshot changes. This differs from Kysely, which writes `--1`, so it gets a K-row.

- **P2: decode errors for `bool` and the integers say `found integer`.** They no longer show the number, and `bool` words it through `mismatch` like every other type. This matches the other decode messages, and no database value reaches a log.

- **P3: a cancel thread ends when the worker is gone.** It ends once its send to the worker fails, or once the driver marks the worker dead in `Inner`; the executor picks whichever needs less code. The test kills the worker through a `#[cfg(test)]` hook in the crate's unit tests, never through a public item.

- **P4 (moved to plan-00008, 2026-12-14): Postgres cleanup has a fixed internal deadline.** The owner made `kiseri-postgres` runtime-agnostic; plan-00008 sets the deadline with its runtime trait's `sleep`, so the tokio `time` feature below is not added. Original text: `kiseri-postgres` turns on tokio's `time` feature, a feature of a dependency the crate already has. `settle` and `abort` run under `tokio::time::timeout`; on expiry the client is discarded, never returned to the pool. The deadline is a private constant (30 s) with no public setting; making it configurable waits for `connect_with` (architecture.md, open decision 2). The test is a unit test in the crate that shortens the deadline under `cfg(test)` and stalls a connection through a local TCP proxy that stops forwarding.

- **P5: `DatabaseMetadataOptions` gains `migration_table: Option<String>`.** `None` hides `kiseri_migration`, as today. `Some(name)` hides that name instead and accepts the `schema.table` form that `Migrator::table` accepts. `with_internal_tables: true` still lists every table. The CLI passes its configured name wherever it introspects. This is a new public field (`Since v0.1.0.`), and a difference from Kysely, which hides only its default names, so it gets a K-row; issue-00004 is resolved by it.

- **P6: measure before changing anything on the hot path.** Each driver crate gets a timing test with no new dependency: an `#[ignore]` test that uses `std::time::Instant`, run by a new `just bench` recipe. It times:
  - SQLite with small text, large text, and large blob parameters;
  - Postgres with one statement repeated, with the extra prepare in place.

  The numbers go into issue-00002, and the item stays `considering` with a trigger based on them. No statement cache is built in this plan.

## Approval

The owner approved every remaining phase (1 to 3 and 5 to 9) on 2026-12-14. Phase 4 stays cancelled; it moved to plan-00008.

## Owner picks (decided 2026-12-14)

- **Q1 (issue-00004):** a public `migration_table` field on `DatabaseMetadataOptions` (P5). Rejected: filtering in the CLI only, which leaves library users of the introspector seeing the table; leaving it as Kysely does.
- **Q2 (Postgres cleanup, superseded by plan-00008):** add the deadline now with tokio's `time` feature (P4). Rejected: keeping it parked until `connect_with`.
- **Q3 (hot path):** benchmark first (P6). Rejected: a bounded Postgres statement cache now; leaving it out of scope.
- **Q4 (decode errors):** drop the integer (P2). Rejected: keeping it.

## Execution rules

- One atomic commit per phase, with the message its heading names, pushed to this plan's draft pull request. The owner's go-ahead names the phases it covers.
- A fix phase carries its test in the same commit; a compiler change carries SQL snapshots (text and parameters) for both dialects.
- No dependency change: the tokio `time` feature of P4 moved to plan-00008 as a runtime-neutral timer. No new crate.
- Each phase updates its issue item, adding the status, the commit, and the evidence.
- Per-phase validation: `just verify`; `just test-sqlite` for phases 2, 3, 5, and 6; `just test-pg` for phases 2, 5, and 6.

## Phases

1. **Space a unary minus before its operand.** P1 in `default_query_compiler.rs`, with a snapshot test per dialect for `-` over `-1` and over a column. Add the K-row and resolve the issue-00001 item. _Commit: `fix(core): space a unary minus before a negative operand`._
2. **Decode errors name the variant, not the integer.** P2 in `row.rs`; update the tests at `row.rs:339` and `:343`; resolve the issue-00002 item. _Commit: `fix(core): leave the integer out of decode errors`._
3. **Cancel threads stop when the SQLite worker is gone.** P3, tested with a worker killed in the crate's unit tests: the cancel thread exits and no query hangs. Resolve the issue-00002 item. _Commit: `fix(sqlite): stop cancel threads when the worker is gone`._
4. **A deadline for Postgres cleanup tasks (cancelled; moved to plan-00008).** P4, with the stalled-connection unit test. `cargo tree -p kiseri-postgres -e features` shows `time` on tokio. Resolve the issue-00002 item. _Commit: `fix(postgres): give cleanup tasks a deadline`._
5. **The introspector hides a renamed migration table.** P5 in `crates/kiseri/src/introspection/mod.rs`, in both introspectors, and in the CLI's introspection calls. Add a conformance case in `kiseri-conformance`: a renamed table is hidden, listed with `with_internal_tables`, and the default name shows when a renamed one is configured. Add the K-row and resolve issue-00004. _Commit: `feat(core): hide a renamed migration table from the introspector`._
6. **Measure the hot-path copies and the prepare round trip.** P6: the timing tests and `just bench`, with the numbers recorded in issue-00002 together with the machine and the build profile. _Commit: `test: time the driver hot paths`._
7. **Docsite sync.** Update `docsite/docs/` where it describes introspection options, decode errors, or cancellation cleanup; check each page and update it only where it now says less than the tree, or something different. Run every changed Rust snippet. Add a CHANGELOG `[Unreleased]` line for P1, P2, P3, and P5 (P4 moved to plan-00008, so no deadline is documented). Validation: `just docsite-build`, `rumdl check`. _Commit: `docs: describe the renamed migration table option`._
8. **Agent docs sync, ledger close, handover.** Update `architecture.md` (the K-rows), `rust.md`, and `shape.md` (`just bench`). Close or archive the issue files whose items are all settled, update the index rows, and write the next handover. _Commit: `docs: close plan-00007`._
9. **Final validation.** Run the matrix below. _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Full workspace | `just verify` | 0 new warnings, all tests |
| SQLite | `just test-sqlite` | the conformance suite and the SQLite-only tests, including the dead-worker test |
| Postgres | `just test-pg`, three runs | no flake |
| Features | `just hack` | every feature combination builds |
| Snapshots | `cargo nextest run -p kiseri` | the unary minus snapshots on both dialects |
| CLI | a live `kiseri` run against a scratch SQLite database under `/tmp` with `table = "schema_history"` | `migration:run` records into `schema_history`; `migration:fresh`, the CLI's only introspection call, lists it with `with_internal_tables` and drops it (corrected 2026-12-15: the CLI never lists tables with hiding on, so "omits" was a wrong expectation) |
| Bench | `just bench` | runs, prints its timings, and the numbers are in issue-00002 |

## Explicitly out of scope

- A Postgres statement cache, and changes to how SQLite hands values to its worker (they wait on the P6 numbers).
- The Postgres cleanup deadline (plan-00008).
- Issue-00003 and issue-00005.
