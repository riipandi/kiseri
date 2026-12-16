---
title: libSQL (planned)
description: "The planned libSQL support in Kiseri: what it will be, and where it stands."
---

# libSQL (planned)

:::warning Planned for v0.2.0
No crate API exists yet, so nothing here can be used.
:::

Remote Turso Cloud databases, through the crate `kiseri-libsql` on `libsql`. Like Turso, it will take the SQLite dialect from `kiseri-sqlite` with `default-features = false` and add a driver for the `libsql` client.

## Supported versions

No minimum is set, and nothing is tested. `kiseri-libsql` does not depend on `libsql` yet, and no server version is required or checked for a remote Turso Cloud database. The versions will be stated here, and in the [table of supported versions](/guide/limitations#supported-database-versions), when the driver has an API.

Until then, [Limitations](/guide/limitations) lists what this means for you. If you need a driver for another database or client library now, [Building your driver](/guide/drivers/building) shows how to write one.
