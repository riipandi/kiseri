---
status: done
created: 2026-12-14T13:21:34+07:00
plan: plan-00004-cli-commands
---

# Handover: the kiseri CLI is built, documented, validated, and hardened

## What this session did

Ran plan-00004 (roadmap Phase 3) on `feat/cli-commands` (draft PR #14), phases 1 to 9. `kiseri` is now a library (`kiseri_cli`) and a binary. `init`, `completions`, the `migration:` commands (`create`, `run`, `rollback`, `reset`, `fresh`, `status`, `fix`), the `seed:` commands (`create`, `run`), the `database:` commands (`create`, `drop`, `reset`), and `sql` all run on SQLite files and Postgres. Configuration is `kiseri.toml` plus a `.env` beside it; the driver comes from the URL scheme and is a Cargo feature (`postgres`, `sqlite`). A folder with Rust migrations goes to `[migrations] runner`, a user binary that calls `kiseri_cli::run`. `execute` and the clap types let a user's own CLI take the commands.

Decisions are in `architecture.md`: D59 (`Context`, config, `.env`, URL dispatch), D60 (the `migration:` commands, the guard), D61 (the runner and `kiseri_cli::run`), D62 (`database:` commands, `migration:fresh`, `Session`), D63 (`kiseri sql`), D64 (seeds and `split_statements`). The kysely-ctl differences are K55 to K67. D12, D33, and D61 were brought in line with the tree in the closing commit (flags on D12, what `execute` reads in D33, `database:reset` in D61).

Ledger moves: roadmap Phase 3 is `landed (plan-00004, 678eeec)`; RI-6 (Rust seeds) and RI-7 (Windows runner testing) are new parked entries; `handover-00003` moved to `archive/` because this one is newer. The plan moved to `archive/` after phase 9.

Docs: `docsite/docs/guide/cli.md` is new (every command and flag, every `kiseri.toml` key, URL precedence, `.env` rules, the guard, exit codes, the runner and its trust model, embedding, features, known limits). `migrations.md`, `installation.md`, `comparison.md`, `roadmap.md`, `introduction.md`, the home page, both READMEs, and the changelog say the CLI works. Every shell snippet ran against SQLite files under `/tmp`, and both Rust snippets compiled and ran in a scratch crate with path dependencies.

## Commits (this slice)

- `f846e3b` phase 1, `feat(cli): parse commands and resolve kiseri.toml, .env, and the database URL`.
- `43828bc` phase 2, `feat(cli): run, roll back, reset, and inspect migrations`.
- `8089258` phase 3, `feat(cli): delegate Rust migrations to the user's binary`.
- `ffd8839` phase 4, `feat(cli): create, drop, and reset databases, and add migration:fresh`.
- `2fdfe53` `feat(cli): let rollback and reset ignore changed checksums` (the `--ignore-checksum` flag on both).
- `f06ce8b` and `4af489a` phase 6, `feat(cli): run one-off queries with kiseri sql` and its follow-up that decodes dates, UUIDs, and JSON.
- `678eeec` phase 5, `feat(cli): create and run seeds` (it landed after phase 6, which did not need the splitter).
- `03397d2` phase 7, `docs: document the kiseri CLI`.
- Phase 8: `docs: record the CLI as built and close plan-00004`, the commit that carries this file.
- `5352d1a` merge of `main` (brings `MigrationError::LockTimeout`), `780fbed` `docs: list the migration lock timeout error`.
- `b2441cd` `fix(cli): harden the remote guard, masking, and sql output` (security-review findings).
- `7cc5ef9` `fix(cli): keep rollback --to from applying migrations`.
- `f18eac3` `fix(cli): keep the command docs out of an embedder's help`.
- `1468a1a` `fix(cli): say nothing to drop when a Postgres database is missing`.
- Phase 9: the matrix green at `f18eac3` (see the plan's phase 9 note); the closing ledger commit archives the plan.
- Ledger commits: `9df65fe` (the plan) and `259feb6` (the owner's picks).

## What stayed open / the trap

Open threads:

1. Resolved: phase 9 ran green; the security review's findings landed in `b2441cd` and the owner kept the remote guard to D31's four commands (`migration:rollback` and `seed:run` stay unguarded). Not fixed, by choice: `migration:fix` checks a target name and renames later, so a file created in between is replaced (local race, no escalation).
2. `migration:rollback --to <name>` refuses a pending target (D60): it reads `status()` before `migrate_to`, so another process could apply the target in between; the check is a guard against a typo, not a lock.
3. Resolved: clap derive copied each command enum's doc comment into the embedder's `about` and `long_about`; the enums carry `#[command(about = None, long_about = None)]` and `tests/embed.rs` guards it.
4. `execute` reads only the `.sql` files of the folder. A project with Rust migrations has no way to embed them in its own clap CLI except `kiseri_cli::run`, whose command line is kiseri's. D33 first promised embedded migrations in `Context`; widening `execute` is a public API decision.
5. Postgres has no TLS in the CLI (RI-4 parks it), and `sqlite::memory:` with `--seed` runs the seeds on a second, empty database. Both are in the guide's known limits.
6. The pull request for `feat/cli-commands` (#14); merging and cutting v0.1.0 wait for the owner.

The traps:

- `Kiseri` has no public raw-execution method, so the CLI's `Session` (`session.rs`) builds DDL and the user's SQL as raw nodes. Names reach SQL only as identifier or table nodes; a new command that formats a name into text breaks that rule.
- A URL is printed only through `mask_url`, and an error never carries a `.env` value or a config line. A new message that includes the URL or a config key must keep that.
- The runner starts in the config directory and gets `-c <absolute config>`; `KISERI_RUNNER_ACTIVE` stops a runner that starts `kiseri` again. The CLI tests build `examples/migrate.rs` through cargo and ask it for the path, because cargo builds examples for a package and not for one `--test`.
- `just test-pg` now runs `kiseri-cli` too, and its tests create and drop their own databases with `database:create` and `database:drop`; `DATABASE_URL` must point at a server where the user may create databases.
- The docs show paths under `/home/harry/hogwarts` because the CLI prints absolute paths; the rest of each sample is real output. Re-run a snippet after any change to a message in `migration/`, `database.rs`, `seed.rs`, or `sql.rs`.
- Citations drift. Re-check a cited `file:line` after any edit to `context.rs`, `runner.rs`, or `seed.rs`; D59 to D64 name these files.
