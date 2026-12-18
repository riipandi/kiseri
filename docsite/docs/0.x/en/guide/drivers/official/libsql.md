---
title: libSQL (planned)
description: "The planned libSQL support in Kiseri: what it will be, and where it stands."
---

# libSQL (planned)

:::warning Planned for v0.2.0
The driver is written and tested in the repository, but the crate is not published, so you cannot add it from crates.io yet.
:::

Remote libSQL databases (a `libsql-server` or Turso Cloud), through the crate `kiseri-libsql` on `libsql`. It takes the SQLite dialect from `kiseri-sqlite` without its driver and adds a driver for the `libsql` client.

## Migrations

A remote database has a pool of connections, and one of them holds no lock for the others, so the migrator keeps a lock in the database itself. It creates the table `kiseri_migration_lock` with one row, takes the lock before a run, and frees it after. A second migrator on the same database waits, trying every 100 milliseconds, and gives up with a lock timeout after an hour.

A run that dies, for example when you press Ctrl-C, leaves the lock behind. The next run takes it over once it is an hour old. To free it sooner, run this statement on the database:

```sql
update kiseri_migration_lock set locked_at = 0;
```

A single migration that runs longer than an hour can lose its lock to another run, so split such a migration or run it alone.

## Supported versions

No minimum is set. `kiseri-libsql` depends on `libsql` at the exact version `0.10.0`, and the driver is tested against that version and a recent `libsql-server` only. No server version is required or checked. The versions will be stated here, and in the [table of supported versions](/guide/limitations#supported-database-versions), when the crate is published.

Until then, [Limitations](/guide/limitations) lists what this means for you. If you need a driver for another database or client library now, [Building your driver](/guide/drivers/building) shows how to write one.
