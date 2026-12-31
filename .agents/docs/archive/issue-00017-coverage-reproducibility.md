---
status: resolved
created: 2026-12-31T18:11:21+07:00
updated: 2026-12-31T20:44:08+07:00
summary: "Reconcile instrumented Turso sync timing and LLVM data before enforcing a coverage threshold."
count: 2
---

# Coverage reproducibility

Observations from [audit-00002](../audit/audit-00002-maintainer-baseline.md) at `3cc5412`. Neither establishes a product defect.

## Isolate the Turso sync timeout

- status: resolved (2026-12-31, plan-00025 phase 1: cause identified, bounded protocol recorded in audit-00002 C1; the defect itself is issue-00018)
  area: turso/tests

The instrumented all-feature sync binary with four threads exceeded a 115-second group limit. `crates/kiseri-turso/tests/sync.rs:163-188` was still waiting after 60 seconds. The case passed alone in 0.77 seconds; the five other ignored cases passed serially. The earlier uninstrumented sync recipe used a different feature selection. Compare the same all-feature build with and without instrumentation, varying only thread count against fresh local servers. Record timeouts separately from assertion failures. Close after identifying the cause or documenting a repeatable bounded measurement protocol.

## Reconcile LLVM function records

- status: resolved (2026-12-31, plan-00025 phase 2: two comparable exports, the three records belong to the registry crate `clickhouse`)
  area: coverage tooling

HTML export reported `3 functions have mismatched data` after combining profiles on macOS ARM64. The compiler was Rust 1.100.0 and LLVM tools came from stable Rust 1.101.0, both LLVM 23. This is not proof of the cause. Regenerate in a fresh target with matching `llvm-tools-preview`, keep only the exact instrumented binaries and successful profiles, and compare JSON and HTML denominators. Require a warning-free export or explicitly bound the affected records before setting thresholds.
