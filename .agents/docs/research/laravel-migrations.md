# Laravel (PHP): migration design

updated: 2026-12-11T22:00:00+07:00

Read from `laravel/framework` tag `v13.46.0`, commit `7129f8a374a0fa604800440050edb827a3d9113e` (2026-12-08). Paths are relative to `src/Illuminate/Database/`. Source reading only; nothing was run. The Rust framework's take is in `laravel-rust-migrations.md`.

## Facts

- **Discovery and order.** Files `<path>/*_*.php`, keyed by basename, sorted by name (`Migrations/Migrator.php:599-632`). Pending means not in `getRan()`; no ordering check, so an older file added late runs silently in the next batch (`:152-174`).
- **Table.** `migrations(id increments, migration string, batch integer)`, no unique index on `migration`, no timestamp (`Migrations/DatabaseMigrationRepository.php:161-173`). Ran order is `batch, migration`; rollback order is the reverse (`:46-96`).
- **Batches.** `max(batch) + 1` per run (`:141-154`); `migrate --step` gives each migration its own batch (`Migrator.php:215-217`).
- **Transactions.** Only `up()`/`down()` is wrapped, only when the grammar supports schema transactions (Postgres, SQL Server; SQLite and MySQL do not: `Schema/Grammars/Grammar.php:31`) and `$withinTransaction` is true (`Migrator.php:454-458`). The row is logged after, outside the transaction (`:255-260`): a crash between the two leaves applied, unrecorded DDL.
- **Per migration.** Anonymous classes with `$connection`, `$withinTransaction`, `shouldRun()` (`Migrations/Migration.php:12-37`); a skipped migration is not logged and is re-evaluated each run (`Migrator.php:246-254`). Events: `MigrationsStarted/Ended`, `MigrationStarted/Ended/Failed`, `NoPendingMigrations`, `SchemaLoaded`.
- **Rollback.** Default last batch; `--step=N` last N migrations (wins over `--batch`); `--batch=N` one batch (`Migrator.php:297-308`). A logged name with no file warns and keeps its row (`:333-337`). `migrate:reset` runs every `down` (`:359-395`); `migrate:refresh` is reset or rollback `--step`, then `migrate` (`Console/Migrations/RefreshCommand.php:61-75`).
- **`migrate:fresh`.** `db:wipe` (Postgres: drop tables in the current schema, skipping `spatial_ref_sys`, `Schema/PostgresBuilder.php:16-35`; SQLite: truncate the file, `Schema/SQLiteBuilder.php:97-109`), then `migrate`. Drops nothing if the migrations table is missing (`Console/Migrations/FreshCommand.php:81-90`).
- **`--pretend`.** A recording connection returns empty results and the SQL log; nothing is recorded (`Migrator.php:473-512`, `Connection.php:677-689`).
- **Production guard.** `--force` skips a confirm prompt shown only when the environment is `production` (`Console/ConfirmableTrait.php:20-55`).
- **Status.** Iterates files, not rows: `[batch] Ran`, `Pending`, `Skipped`; a ran row with no file is never shown (`Console/Migrations/StatusCommand.php:108-128`). `--pending=<code>` sets the exit code for CI.
- **Concurrency.** No lock by default. `migrate --isolated` takes a cache mutex (`framework/command-migrate`, one hour; `Console/CacheCommandMutex.php:43-114`). Without it two runs can apply and log the same migration twice.
- **Squash.** `schema:dump` shells out to `pg_dump`/`sqlite3`, includes the migrations rows; `--prune` deletes the migrations directory (`Console/DumpCommand.php:26-102`). On an empty database `migrate` loads the dump first (`Console/Migrations/MigrateCommand.php:140-157,292-325`).
- **Seeds.** Untracked classes; `db:seed --class`, a root `DatabaseSeeder` calling others (`Seeder.php:42-115`), `migrate --seed`.
- **`make:migration`.** `Y_m_d_His_<snake_name>.php`, bumped one second on collision (`Migrations/MigrationCreator.php:180,231-246`); `create_x_table` and `add_y_to_x_table` pick the create or update stub (`Console/Migrations/TableGuesser.php:7-35`).

## Comparison

| | Laravel 13.46 | Kysely 0.29.9 + ctl 0.22 | SQLx 0.9.1 | Laravel for Rust 0.3.0 |
| --- | --- | --- | --- | --- |
| Table | `migrations(id, migration, batch)` | `kysely_migration(name PK, timestamp)` + lock table (`migrator.ts:394-423`) | `_sqlx_migrations(version PK, description, installed_on, success, checksum, execution_time)` | as Laravel |
| Out of order | runs silently | error unless `allowUnorderedMigrations` (`migrator.ts:700-712`) | applied, no check | runs; status flags it |
| Ran row, file missing | warn, skip | error (`migrator.ts:686-698`) | error unless `ignore_missing` | status flags it |
| Rollback | last batch, `--step`, `--batch`, reset | one step, `migrateTo`; ctl requires `--all` (`rollback.mts:14-17`) | one, or to a version | none |
| Down | `down()` | optional `down` | `.down.sql` | forward-only |
| Transaction | per migration, body only, row outside | one for the whole run on transactional DDL; global `disableTransactions` (`migrator.ts:555-583`) | per migration, row inside; `-- no-transaction` | per migration, row inside |
| Lock | opt-in cache mutex | lock table + Postgres advisory lock | Postgres advisory lock | none |
| Dry run | `--pretend` with SQL | none | `--dry-run`, list only | `to_sql()` |
| Integrity | none | none | SHA-384, dirty state | none |
| Squash | dump + prune | none | `migrate skip` | dump only |
| Seeds | classes, `--seed` | ctl `seed make|run|list`, untracked | none | `db:seed`, `inventory` |

## Verdicts

Kysely speaks on table shape, ordering, locking, and transaction scope; it is silent on batches, dry run, checksums, squash, and seeds.

| Laravel idea | Verdict | Why |
| --- | --- | --- |
| Batches with rollback by last batch, `--step`, `--batch` | adopt (`architecture.md`, D25) | kysely-ctl's own comment expects batches; `--to` replaces `--batch` |
| Permissive out-of-order runs | reject | Kysely errors by default and wins |
| Row logged outside the transaction | reject | crash window; keep the row inside |
| `fresh` drop-all and `reset`/`refresh` | adopt (D12, D31) | `migration:fresh` and `migration:reset`; confirm unless local or `--force` |
| `--pretend` recording executor | defer | list-only dry run first; reads inside migrations return empties |
| `--isolated` cache mutex | reject | Kysely's database lock covers every host |
| `schema:dump` with external tools | reject for v1 | a `baseline` command (SQLx `skip`) is the cheap alternative |
| `shouldRun`, events, per-migration connection | reject | public trait items with no Kysely precedent |
| `make` timestamp naming | reject | the owner chose goose's naming, sequential by default (`architecture.md`, D11) |
| `make` stub guessing (`create_x_table`, `add_y_to_x_table`) | adopt | picks a create or alter template from the name |
| `status --pending=<code>` for CI | adopt | cheap, useful in pipelines |
