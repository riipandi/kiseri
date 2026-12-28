---
status: partial
created: 2026-12-29T03:50:52+07:00
plan: plan-00024-whole-system-audit-repairs
---

# Handover: phase 1 refused a text-protocol second statement

## What this session did

Plan-00024 phase 1 landed on `chore/whole-crate-audit` as `e0e2af2` (`fix(mysql): refuse a second statement on the text protocol`) and was pushed to draft PR <https://github.com/riipandi/kiseri/pull/111>. Compiled caller SQL that takes the MySQL text protocol must now be exactly one allowed control statement after the `release` rewrite. `rollback; drop table ...` is refused before anything is sent, and the table remains, on MySQL 8.4 and MariaDB 11.4. Driver-owned `Job::text` SQL (`begin`, `commit`, `rollback`, session setup, `KILL QUERY`) is unchanged. `CLIENT_MULTI_STATEMENTS` stays on. Transaction control stays on the text protocol.

`just test-mysql` and `just test-mariadb` passed, including `a_second_statement_on_the_text_protocol_is_refused_and_the_table_remains` in `crates/kiseri-mysql/tests/driver.rs` and `tests/mariadb.rs`. Issue-00015 F-01 is resolved. Human docs, K138, and `rust.md` wait for phase 7, as the plan says.

The earlier session ran the whole-system audit on `f8437d5`, filed issue-00015, wrote plan-00024, and recorded the owner's approval. Draft PR: <https://github.com/riipandi/kiseri/pull/111>.

## Commits (this slice)

- `e0e2af2` `fix(mysql): refuse a second statement on the text protocol` — the driver check, the unit and driver tests, and the phase 1 ledger rows.
- The follow-up docs commit on this branch points the plan, issue-00015, `index.md`, and this handover at `e0e2af2`.

## What stayed open / the trap

Phases 2-8 wait for a go-ahead that names them. Do not start them. Merging PR #111 waits for the owner's review.

The scanner prefers refusal when quote rules are doubtful: a backslash does not escape a quote, because a later `sql_mode` change could turn escapes off. A caller who changes `sql_mode` after connect (`ANSI_QUOTES`, `NO_BACKSLASH_ESCAPES`) is not fully modelled. Nested `/* */` comments do not nest on either server. `just test-pg` and the other URL-gated recipes fail until the compose throwaway URL variables are exported when the local env file is absent; do not print those values. Do not name that file in a shell command. Claude Haiku and Opus subagents failed this week's usage; a `tester`, `committer`, or `engineer` run needs a listed Grok slug such as `grok-4.7-high`.

## Suggested skills

- `agent-docs`: phase status, issue notes, and the index row after each later phase lands.
- `security-review`: later phases that touch URL errors, `mask_url`, or migration folder paths.
- `rust-verify-harden`: after each later Rust phase, before it claims done.
