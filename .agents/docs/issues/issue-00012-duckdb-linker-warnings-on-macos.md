---
status: considering
created: 2026-12-22T13:30:00+07:00
updated: 2026-12-22T13:30:00+07:00
summary: "On macOS, linking a crate that pulls libduckdb-sys prints 'unable to open object file' warnings for libduckdb_static_extension_autoregister.a; the build and every test pass. One item, parked until it hides a real failure or a duckdb upgrade."
count: 1
---

# DuckDB linker warnings on macOS

Found during plan-00019 (DuckDB, v0.6.0) and seen again in the v0.6.0 release gate.

## `ld` cannot open an object of `libduckdb_static_extension_autoregister.a`

- status: considering (trigger: the warning turns into an error, a CI runner shows it, or a `duckdb` upgrade)
  area: kiseri-duckdb, kiseri-cli (`duckdb` feature), build
  summary: `just verify` on aarch64-apple-darwin prints one warning per linked crate that depends on `libduckdb-sys`, for example `warning: (arm64) build/kiseri-duckdb/cc58dcce6ff7c34c/out/rustca7DuXD/libduckdb_static_extension_autoregister.a(cd7d7ccdd375e043-static_extension_autoregister_rs.o) unable to open object file: No such file or directory` (also for `kiseri-cli` built with `--all-features`). The archive names an object in a `rustc*` temporary directory that no longer exists when the linker reads the archive's debug map. The build exits 0, clippy `-D warnings` passes (the line comes from the linker, not rustc), and all tests pass, so the warning is cosmetic today. Not checked: whether it appears without the `kache` rustc wrapper, whether the Linux CI runners print it, and whether `duckdb` 1.20001.0's build script or ld64's debug-map step is the cause.
  plan: none
  trigger: a build where the warning comes with a failure or a missing symbol, the same line on CI, or the next `duckdb` upgrade (check the warning then).
  note: options when it triggers: (1) leave it, as today (recorded here and in handover-00020); (2) reproduce without `kache` and report upstream to `duckdb-rs`; (3) silence it with a linker flag, which hides real warnings too.
