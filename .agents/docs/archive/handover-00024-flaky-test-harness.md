---
status: done
created: 2026-12-25T00:42:19+07:00
plan: plan-00023-flaky-test-harness
---

# Handover: two false test failures fixed, two issues wait for upstream

## What this session did

It reviewed every open issue, found the cause of issue-00008, and fixed it with issue-00013 under plan-00023 on `fix/flaky-test-harness` (PR #103). Both issues and the plan are archived. issue-00009 and issue-00011 gained the state of their upstream fixes. Nothing a user sees changed, so there is no release.

## Commits

- `b7db365` `test(cli): build the example runner once per test run`
- `5a6437d` `test(conformance): wait longer for a statement that ignores its cancel`

## What stayed open

- issue-00011: `mysql_async` has the fix on `master`. Upgrade at the first release after 0.37.1 and repeat the live run.
- issue-00009: at the next `libsql` release, look at its built-in `tls` feature before the connector bound. Not checked: whether `kiseri-libsql` can hit the `hyper` 0.14 pool deadlock that `libsql`'s commit `77daffda` fixes.
- issue-00002, issue-00012, issue-00014: unchanged, each with its trigger.

## The trap

The failure of issue-00008 was never reproduced through nextest, only in a simulation that replaced a freshly signed binary while it started. If "stopped by a signal" returns, look for another cargo command that builds the runner during the test run.
