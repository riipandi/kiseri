---
status: living
created: 2026-12-16T20:04:00+07:00
updated: 2026-12-24T22:22:26+07:00
references: research/clickhouse.md, research/clickhouse-dialect.md, research/neon.md, research/rust-drivers.md, research/sqlx.md, research/kysely.md, archive/roadmap-00001-port-phases.md
---

# Roadmap: more database drivers

> Databases the owner wants Kiseri to support after the ones it shipped in v0.1.0 (SQLite, Postgres); Turso and libSQL (DR-7 and DR-8) have landed for v0.2.0, MySQL (DR-5) for v0.3.0, DuckDB (DR-2) for v0.6.0, SQL Server (DR-6) for v0.7.0, Neon (DR-1) for v0.8.0, and ClickHouse (DR-3) for v0.9.0. Every entry has landed. Recorded on the owner's request on 2026-12-16, before any research. Each entry gets researched before it becomes a plan; nothing below is verified about the target itself, only the links the owner gave and the state of this tree.

## Status

| ID | Entry | Status | Where | Updated |
| --- | --- | --- | --- | --- |
| DR-7 | Turso | landed (plan-00017; `kiseri-turso`, 5020331 to b525c37; ships in v0.2.0) | this file | 2026-12-18 |
| DR-8 | libSQL | landed (plan-00017; `kiseri-libsql`, 2bc3dd5 and cec0815; ships in v0.2.0) | this file | 2026-12-18 |
| DR-1 | Neon | landed (plan-00021; the `neon` feature of `kiseri-postgres`, 10b93d9 to 3f482fe; released in v0.8.0) | plan-00021 | 2026-12-23 |
| DR-2 | DuckDB | landed (plan-00019; `kiseri-duckdb`, cd69f7b to bbff31a; released in v0.6.0) | plan-00019 | 2026-12-22 |
| DR-3 | ClickHouse | landed (plan-00022; `kiseri-clickhouse`, 611ffc4 to 7f24751; released in v0.9.0) | plan-00022 | 2026-12-24 |
| DR-4 | MariaDB | landed (plan-00018 phases 16 to 20; ships in v0.4.0) | this file | 2026-12-21 |
| DR-5 | MySQL | landed (plan-00018; `kiseri-mysql`, 5edd4e8 to 83e4e6c, docs fbd8e1f; ships in v0.3.0) | this file | 2026-12-20 |
| DR-6 | MSSQL | landed (plan-00020; `kiseri-mssql`, cd3a619 to 56ae909; released in v0.7.0) | plan-00020 | 2026-12-23 |

## Release targets

Owner decision, 2026-12-17; moved on 2026-12-20 (plan-00018, D76 R4) and on 2026-12-23, when the owner put Neon before ClickHouse. v0.1.0 ships SQLite and Postgres only.

| Release | Databases |
| --- | --- |
| v0.2.0 | Turso, libSQL (DR-7, DR-8; crates `kiseri-turso`, `kiseri-libsql`) |
| v0.3.0 | MySQL (DR-5; crate `kiseri-mysql`) |
| v0.4.0 | MariaDB (DR-4; `MariadbDialect` in `kiseri-mysql`) |
| v0.6.0 | DuckDB (DR-2) |
| v0.7.0 | MSSQL (DR-6) |
| v0.8.0 | Neon (DR-1; the `neon` feature of `kiseri-postgres`, plan-00021 N1) |
| v0.9.0 | ClickHouse (DR-3) |

v0.3.1 (a fix) and v0.5.0 (multi-table writes, `explain`, and `modify_end`) add no database. A target is the release an entry aims for; research still comes first, and a finding can move it.

## What every entry builds on

A database in Kiseri is a `Dialect` (compiler, adapter, introspector) and a `Driver`, in a crate of its own (`kiseri-sqlite`, `kiseri-postgres`). The Postgres driver already takes a TLS connector through the `tls` feature and `PostgresDriverBuilder::tls` (`crates/kiseri-postgres/Cargo.toml:46-49`, roadmap-00001 RI-4). A new crate, a new dependency, and a new dialect are each ask-first (`AGENTS.md`), so every entry below goes through a plan.

## SQLite family

The crates `kiseri-turso` and `kiseri-libsql` had no API and `publish = false` at v0.1.0 (plan-00016, pick R1); both reuse the SQLite compiler and introspector from `kiseri-sqlite` built with `default-features = false`, and publish with v0.2.0. Phase 1 of the port deferred them until SQLite and Postgres shipped, which v0.1.0 did. `research/rust-drivers.md` holds the first findings on both crates.

### DR-7: Turso

- status: landed (plan-00017; commits 5020331, 56401fd, 969f649, d6b7d3b, b525c37; ships in v0.2.0) · updated 2026-12-18

An embedded database on the `turso` crate, Turso's Rust rewrite of SQLite. The owner's reference is <https://docs.turso.tech/llms.txt>. `research/rust-drivers.md` found that `turso` 0.8.4 does not build with default features on Rust 1.100 and installs a global allocator by default (unverified for later versions).

Landed: `kiseri-turso` on `turso =0.9.0-pre.10`, one connection on a thread of its own, with encryption, MVCC, and opt-in sync (`research/turso.md`, plan-00017, D75, K113 to K116). What stays open is in the plan's Phase 12 and `issues/issue-00009-cli-tls-connector-waits-for-libsql-hyper-1.md`.

### DR-8: libSQL

- status: landed (plan-00017; commits 2bc3dd5, cec0815, d8776ef for the CLI; ships in v0.2.0) · updated 2026-12-18

Remote libSQL databases (Turso Cloud, `libsql://` URLs with an auth token) on the `libsql` crate, and possibly its local and embedded-replica modes. The owner's reference is <https://docs.turso.tech/llms.txt>. Whether `libsql-ffi`'s C build can share a binary with rusqlite's bundled SQLite is unchecked (`research/rust-drivers.md`).

Landed: `kiseri-libsql` on `libsql =0.10.0` (`remote` only, no `tls`; `with_database` takes the caller's TLS connector), a pool of its own, and a migration lock row (`research/libsql.md`, plan-00017, D75, K117 to K120). The CLI reaches it over `http://`; `libsql://` and `https://` wait for `libsql` to move to `hyper` 1 (issue-00009).

## Postgres-compatible

### DR-1: Neon

- status: landed (plan-00021; 10b93d9 to 3f482fe; released in v0.8.0) · updated 2026-12-23

Neon is a hosted Postgres; the owner's reference is <https://neon.com/docs/guides/rust>. Researched on 2026-12-23 (`research/neon.md`): no new crate. `kiseri-postgres` with `tls` fits the direct endpoint. The pooled endpoint is PgBouncer in transaction mode, where a dropped query can cancel another client's query (issue-00014), migrations leak their lock, and a schema change leaves `select *` failing. Landed as `PostgresDriverBuilder::transaction_pooler`, `Driver::keeps_session` with `MigrationError::NoSession`, and the opt-in `neon` feature with built-in TLS (`architecture.md`, D79, K195 to K197); the live suite passed on both endpoints. One item stays open in issue-00014: a replaced column read under its old name.

## Embedded and analytical

### DR-2: DuckDB

- status: landed (plan-00019; `kiseri-duckdb`, cd69f7b to bbff31a; released in v0.6.0) · updated 2026-12-22

An embedded analytical database; the owner's reference is <https://duckdb.org/docs/2.0/clients/rust/overview>.

Researched on 2026-12-21 (`research/duckdb.md`, `research/duckdb-dialect.md`) and picked: `kiseri-duckdb` on the sync `duckdb` crate pinned at `=1.20001.0` (DuckDB 2.0.1, bundled), one connection on a worker thread per database, in v0.6.0 (`architecture.md`, D77, U1 to U10, P1 to P14, K158 to K171; plan-00019, phases 1 to 9). Landed as `DuckdbDialect` and `DuckdbDriver` with sequence keys, refusals for what DuckDB cannot run (savepoints, isolation levels, auto-increment, row locks, some foreign-key actions), the 2.0.1 transaction abort, and `duckdb:` URLs in the CLI behind an opt-in `duckdb` feature.

### DR-3: ClickHouse

- status: landed (plan-00022; `kiseri-clickhouse`, 611ffc4 to 7f24751; released in v0.9.0) · updated 2026-12-24

A column-oriented analytical server; the owner's reference is <https://clickhouse.com/docs/integrations/language-clients/rust>.

Researched on 2026-12-23 (`research/clickhouse.md`, `research/clickhouse-dialect.md`): the official `clickhouse` 0.15.3 client fits a driver with no compile-time rows and binds server-side parameters, at most 1,000 per statement. Most of the builder's SQL runs unchanged. Missing are transactions, `returning`, unique and foreign keys, and an update count, and some joins, null inserts, and set operations run but mean something else unless a setting or another spelling is used. plan-00022 holds the picks, D80 and K198 to K218 what was built.

## MySQL family

### DR-4: MariaDB

- status: landed (plan-00018 phases 16 to 20, `7625e34` to the docs commit; ships in v0.4.0) · updated 2026-12-21

The owner's reference is <https://mariadb.com/docs/connectors/other/mariadb-rust-connector-guide>. Researched on 2026-12-20: the guide names `mysql_async`, the base of the MySQL driver, and 15 differences from MySQL reach the compiler or introspector (`research/mysql.md`, `research/kysely-mysql.md`, section 7). It ships as `MariadbDialect` in the `kiseri-mysql` crate, with flavor detection, in v0.4.0 (`architecture.md`, D76, M1, M12, R2); v0.3.0's driver refused a MariaDB server (R3). Landed as `MariadbDialect`, `AnyMysqlDialect`, and `kiseri_mysql::connect(url).await` (K144 to K150), the suite on MariaDB 10.11, 11.4, and 11.8 in CI, and `mariadb://` in the CLI (K151).

### DR-5: MySQL

- status: landed (plan-00018; `kiseri-mysql`, 5edd4e8 to 83e4e6c, docs fbd8e1f; ships in v0.3.0) · updated 2026-12-20

The owner asked for research first, with SQLx as the reference (`research/sqlx.md` holds the existing SQLx notes). Kysely ships a MySQL dialect to follow for the compiler (`research/kysely.md` names the pinned commit).

Researched on 2026-12-20 (`research/mysql.md`, `research/kysely-mysql.md`) and picked: `kiseri-mysql` on `mysql_async` 0.37, tokio only, with the write-path builders, in v0.3.0 (`architecture.md`, D76, M1 to M16, P1 to P4; plan-00018, phases 1 to 13). Landed as `MysqlDialect` and `MysqlDriver` with TLS, the write-path builders, the polled `get_lock` migration lock, and `mysql://` in the CLI, tested on MySQL 8.4 and 9.7; a MariaDB server is refused until v0.4.0. Later releases: v0.3.1 (a fix), v0.4.0 (MariaDB), v0.5.0 (the rest of the builder surface).

## SQL Server

### DR-6: MSSQL

- status: landed (plan-00020; `kiseri-mssql`, cd3a619 to 56ae909; ships in v0.7.0) · updated 2026-12-22

The owner's references are the SQLx discussion <https://github.com/transact-rs/sqlx/discussions/1616>, <https://github.com/tiberius-rs/tiberius>, and <https://github.com/microsoft/mssql-rs>. The organisation names in the first two links are as the owner gave them; the research confirms where they resolve. Kysely ships an MSSQL dialect to follow for the compiler.

**Unlock:** research done and the owner picks it.
**First move:** research the maintenance, license, runtime coupling, and TLS of the candidate crates, and read Kysely's MSSQL dialect.

Researched on 2026-12-22 (`research/mssql.md`, `research/mssql-dialect.md`): the owner picked `tiberius` 0.13 with `rustls`, SQL Server 2022 and 2025, `limit`/`offset` as offset/fetch, and `returning` as `output` (plan-00020, U1 to U4; `architecture.md`, D78). The compose `mssql` service landed with the plan. The owner approved phases 1 to 3 on 2026-12-22 and accepted the open picks P1 to P15 as recommended. Landed as `MssqlDialect` and `MssqlDriver` on `tiberius =0.13.0` with a task per statement, cancellation by `KILL`, a session application lock for migrations, offset/fetch pagination and `output` for `returning`, refusals for what T-SQL cannot run (upserts, row locks, `lateral`, and the rest of K183), the suite and CI on 2022 and 2025, and `mssql://` URLs in the CLI, which is a default feature (`architecture.md`, D78, U1 to U4, P1 to P15, K172 to K194; plan-00020, phases 1 to 9).
