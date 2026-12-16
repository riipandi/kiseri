---
title: Turso and libSQL (planned)
description: "The planned Turso and libSQL drivers: which crates they will be, what they will build on, and where they stand."
---

# Turso and libSQL (planned)

:::warning Planned
Neither driver has an API yet, so nothing here can be used.
:::

| Database | Crate | Built on | Status |
| --- | --- | --- | --- |
| Turso (embedded) | `kiseri-turso` | `turso` | Planned for v0.2.0: no API yet |
| Turso Cloud (remote) | `kiseri-libsql` | `libsql` | Planned for v0.2.0: no API yet |

Turso and libSQL are planned for v0.2.0, after v0.1.0 ships SQLite and Postgres. They will take the SQLite dialect from `kiseri-sqlite` without its driver: build the crate with `default-features = false` and you get the SQLite compiler, adapter, and introspector with no C library. The new crates add the driver for their own client library.

## Supported versions

No minimum is set, and nothing is tested. `kiseri-turso` and `kiseri-libsql` do not depend on `turso` or `libsql` yet, so no engine version is chosen. For libSQL against a remote Turso Cloud database, no server version is required or checked either. The versions will be stated here, and in the [table of supported versions](/guide/limitations#supported-database-versions), when the drivers have an API.

Until then, [Limitations](/guide/limitations) lists what this means for you. If you need a driver for another database or client library now, [Building your driver](/guide/drivers/building) shows how to write one.
