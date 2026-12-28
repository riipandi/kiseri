---
status: partial
created: 2026-12-29T03:34:56+07:00
plan: plan-00024-whole-system-audit-repairs
---

# Handover: audit approved and pushed, phase 1 waits for a new session

## What this session did

It ran the whole-system audit on `chore/whole-crate-audit` at `f8437d5` and wrote `audit/audit-00001-whole-system.md`. It filed `issues/issue-00015-whole-system-audit-findings.md` and wrote `plans/plan-00024-whole-system-audit-repairs.md`. Commit `8fc2858` (`docs: record the whole-system audit repairs`) landed the plan, the issue, and the index rows. Draft PR: <https://github.com/riipandi/kiseri/pull/111>.

On 2026-12-29 the owner approved every recommendation: plan-00024 as written, and D6 yes (`migration:rollback` takes `--force` and `guard::confirm`, amending D31). The owner asked to push the audit results and rebase the branch, and asked that plan-00024 phase 1 run in a new session. This session recorded the picks: plan-00024 `in-progress`, audit-00001 `approved`, issue-00015 F-06 `open` with D6 yes. Production code was not changed.

## Commits (this slice)

- `8fc2858` `docs: record the whole-system audit repairs` — plan-00024, issue-00015, and `index.md`.
- The follow-up commit on this branch records the approval, the audit report, this handover, and the archive of `handover-00024`.

## What stayed open / the trap

Next session starts plan-00024 phase 1 only: refuse a second statement on the MySQL/MariaDB text protocol (`crates/kiseri-mysql/src/driver.rs:194`, `:217`, `:387`, `:487`). Agent: `engineer`. Records: K138. Validation: `just test-mysql` and `just test-mariadb`; a driver test that `rollback; drop table ...` fails and the table remains. Commit message: `fix(mysql): refuse a second statement on the text protocol`. The owner's go-ahead covers phase 1's commit and its push to PR #111. Do not start phases 2-8.

The trap: `needs_text_protocol` matches only the first word, so `rollback; drop table ...` takes `query_drop` and `mysql_async` 0.37.1 runs both statements (`CLIENT_MULTI_STATEMENTS`). The conformance case uses `create view ...; drop table spell`, which takes the binary path, so the suite stays green. Keep transaction control on the text protocol (MySQL error 1295); refuse any text that is not exactly one allowed control statement after the `release` rewrite. Also: `just test-pg` and the other URL-gated recipes fail until the compose throwaway URL variables are exported when `.env` is absent; do not print those values. Do not name `.env` in a shell command. Claude Haiku subagents failed this week's usage; a `tester` or `committer` run needs a listed Grok slug such as `grok-4.7-high`.

## Suggested skills

- `rust-verify-harden`: after the phase 1 driver change, before it claims done.
- `security-review`: the phase touches raw SQL on the MySQL text path.
- `agent-docs`: phase status, issue notes, and the index row after phase 1 lands.
