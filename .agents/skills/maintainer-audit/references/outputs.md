# Evidence and handoff

Use the next ledger numbers across live and archived records. Keep the report, inventory, issue rollup and plan linked from `.agents/docs/index.md`. Write English files and summarize in the maintainer's language.

## Report

1. Snapshot, scope, exclusions, previous baseline and decision (ready, blocked or insufficient evidence).
2. Findings ordered by priority. Each needs an ID, observed vs expected behavior, file:line, a repeatable check, user impact, severity, priority, confidence, effort, status, remediation and acceptance criterion. Group by cause. Do not promote style preferences or unavailable tools to product defects.
3. Per-crate observations and the checklist result matrix. Use `ID | status | evidence | remaining work`. Separate inspected source, executed checks and hypotheses. Name skipped databases and failing tests. State which input versions changed since the prior inventory and why if known.
4. Scorecard weights: correctness 20, defensive controls 15, Rust practices 15, dependency governance 15, reliability 10, architecture 10, testing 5, performance 5, public API/DX 5. Report evidence by dimension. Do not invent a numeric score for missing evidence or average away a failed mandatory contract.
5. Inventory reconciliation by source. Show duplicate versions and their parents separately from unused dependencies. Note absent schema validation, upstream checks or unmeasured distribution scope.

Severity describes impact (critical/high/medium/low/info), priority describes order (P0 stop, P1 next, P2 scheduled, P3 optional), confidence describes evidence (high/medium/low), effort is XS through XL. Keep open, deferred and verified fixes distinct. Report a clean review as no confirmed findings within the observed scope.

## Plan

Use `agent-docs` plan frontmatter, `awaiting-approval`, all phases pending. Map every confirmed finding to a phase or an explicit deferral. Separate evidence collection from changes. Include the first failing check, allowed paths, owner decisions, rollback, acceptance test, suggested commit, bilingual docsite impact, ledger close, handover and final gate. Do not create work to satisfy a score. If nothing needs repair, record that outcome instead of inventing phases.

## Workflow regression cases

- Full checkout: no questionnaire, no repairs, all four tracked lock inputs accounted for on the v0.10.0 fixture, both pnpm documents and composite actions included.
- Missing cache or database: affected rows blocked, other checks continue, no installs, no false pass.
- Scoped request: report the named area separately; never infer workspace readiness. Existing dirty files and the previous report stay unchanged.
