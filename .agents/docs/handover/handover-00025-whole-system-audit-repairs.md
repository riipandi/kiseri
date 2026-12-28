---
status: partial
created: 2026-12-29T03:50:52+07:00
plan: plan-00024-whole-system-audit-repairs
---

# Handover: audit repairs landed; final validation waits

## What this session did

Plan-00024 phases 1 to 7 landed on `chore/whole-crate-audit` and were pushed to draft PR <https://github.com/riipandi/kiseri/pull/111>. MySQL and MariaDB refuse a second statement on the text protocol. URL and `sslmode` errors omit the rejected value. DDL writes values as immediates. `mask_url` hides a `password=` value after `#`. `migration:rollback` takes `--force` and confirms like reset (D6, D31). `migrations!` and `seeds!` refuse a folder that leaves the crate and refuse a symlink; `read_sql_dir` refuses a symlink; the CLI refuses a migrations or seeds folder that leaves the project. The compiler accepts a JSON `ArrayLocation` only as an integer or `#-` plus digits. The two production `expect` calls carry `INVARIANT` comments.

Phase 7 recorded those repairs in K138, K139, K61, D31, D32, `rust.md`, and the human docs in both languages, and archived issue-00015. `just format-check` and `docsite/scripts/check-locales.mjs` passed.

The earlier session ran the whole-system audit on `f8437d5`, filed issue-00015, wrote plan-00024, and recorded the owner's approval.

## Commits (this slice)

- `e0e2af2` `fix(mysql): refuse a second statement on the text protocol`
- `dc048e1` `fix(cli): omit URL parameter values from errors`
- `8424391` `fix(core): write DDL values as immediates`
- `1d283c2` `fix(cli): mask a fragment password and confirm rollback`
- `4b46160` `fix(macros): keep migration folders inside the crate`
- `2e1e83d` `chore(core): close the audit hygiene and stale records`
- `24a1843` `docs: record the whole-system audit repairs`
- The follow-up docs commit on this branch points the plan, `index.md`, and this handover at `24a1843`.

## What stayed open / the trap

Phase 8, the final validation matrix, waits. Merging PR #111 waits for the owner's review.

The scanner prefers refusal when quote rules are doubtful: a backslash does not escape a quote, because a later `sql_mode` change could turn escapes off. A caller who changes `sql_mode` after connect (`ANSI_QUOTES`, `NO_BACKSLASH_ESCAPES`) is not fully modelled. Nested `/* */` comments do not nest on either server. `just test-pg` and the other URL-gated recipes fail until the compose throwaway URL variables are exported when the local env file is absent; do not print those values. Do not name that file in a shell command. `migrations_macro` lives in `kiseri-sqlite`, not `kiseri`. Library `read_sql_dir` has no project-root argument; leaving the project is a CLI check. `schema.output` outside the project stays out of scope.

## Suggested skills

- `rust-verify-harden`: the phase 8 matrix.
- `agent-docs`: plan archive and index rows after phase 8 is green.
