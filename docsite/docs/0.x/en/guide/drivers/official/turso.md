---
title: Turso (planned)
description: "The planned Turso support in Kiseri: what it will be, and where it stands."
---

# Turso (planned)

:::warning Planned for v0.2.0
No crate API exists yet, so nothing here can be used.
:::

An embedded Turso database (Turso's Rust rewrite of SQLite), through the crate `kiseri-turso` on `turso`. It will take the SQLite dialect from `kiseri-sqlite` without its driver: build that crate with `default-features = false` and you get the SQLite compiler, adapter, and introspector with no C library. `kiseri-turso` adds the driver.

## Supported versions

No minimum is set, and nothing is tested. `kiseri-turso` does not depend on `turso` yet, so no engine version is chosen. The version will be stated here, and in the [table of supported versions](/guide/limitations#supported-database-versions), when the driver has an API.

Until then, [Limitations](/guide/limitations) lists what this means for you. If you need a driver for another database or client library now, [Building your driver](/guide/drivers/building) shows how to write one.
