---
title: Turso (planned)
description: "The planned Turso support in Kiseri: what it will be, and where it stands."
---

# Turso (planned)

:::warning Planned for v0.2.0
The driver is written and tested in the repository, but the crate is not published, so you cannot add it from crates.io yet.
:::

An embedded Turso database (Turso's Rust rewrite of SQLite), through the crate `kiseri-turso` on `turso`. It takes the SQLite dialect from `kiseri-sqlite` without its driver: build that crate with `default-features = false` and you get the SQLite compiler, adapter, and introspector with no C library. `kiseri-turso` adds the driver.

## Supported versions

No minimum is set. `kiseri-turso` depends on `turso` at the exact pre-release `0.9.0-pre.10`, the first version that can interrupt a running statement, and the driver is tested against that version only. The version will be stated here, and in the [table of supported versions](/guide/limitations#supported-database-versions), when the crate is published.

Until then, [Limitations](/guide/limitations) lists what this means for you. If you need a driver for another database or client library now, [Building your driver](/guide/drivers/building) shows how to write one.
