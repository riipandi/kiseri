---
status: resolved
created: 2026-12-22T21:47:17+07:00
updated: 2026-12-25T00:42:19+07:00
summary: "The shared conformance case ignore_query_lets_the_statement_finish waits 10 s for the slow statement to commit and fails on a runner that needs longer. Fixed in 5a6437d: the deadline is 60 s."
count: 1
---

# The `IgnoreQuery` conformance case flakes on slow runners

Found while closing plan-00020 (SQL Server, v0.7.0), where the case runs a statement whose cost depends on the server.

## The 10 second deadline can be shorter than the slow statement

- status: resolved (2026-12-25; plan-00023 phase 2, `5a6437d`: the deadline is 60 s for every driver)
  area: kiseri-conformance (`cases/stream.rs`), kiseri-mssql profile
  summary: `ignore_query_lets_the_statement_finish` starts a slow `update` with `CancelStrategy::IgnoreQuery`, drops it, then polls until three rows read `Done`. The poll gives up after 10 s (`crates/kiseri-conformance/src/cases/stream.rs:425`, `"the statement never finished"`). The statement's cost is the profile's `slow_number`, which on SQL Server is a cross join of `sys.all_objects` with itself (`crates/kiseri-mssql/tests/conformance.rs:34`). On a runner that is slow enough (the amd64 image under Rosetta, a loaded CI host) the statement can outlast 10 s and the case then fails, though the driver is right. It passed on SQL Server 2022 and 2025 in CI for the plan's last run and on every other driver. Not checked: the failing run's log (it was not kept), and how long the statement takes on a slow host.
  measured (2026-12-25): the SQL Server statement took 1.3 to 1.6 s in three runs on the local 2022 container (amd64 under emulation, idle).
  plan: plan-00023 phase 2 (the owner asked for the fix before the trigger fired)
  trigger: a second failure of this case, on CI or locally. Then raise the deadline, or let the profile carry it. `waitfor delay` cannot give the statement a fixed time: it is a statement, and `slow_number` has to be an expression.
  note: the DuckDB twin (`crates/kiseri-duckdb/tests/connection.rs:106`) has no deadline of its own: it waits for the statement through the connection.
