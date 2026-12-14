---
title: Seeds
description: "Write and run seed files with seed:create and seed:run, and how a seed is read and applied."
---

# Seeds

:::warning Unreleased
The seed commands work in the repository on SQLite and Postgres. Nothing is released yet, and names and flags can change before v0.1.0. [The `kiseri` command](/guide/cli) says how to build the binary from a checkout.
:::

## seed:create

`kiseri seed:create <name>` writes `<name>.sql` in the seeds folder, creating the folder if needed. The name is snake case, as for a migration. A seed has no version prefix, because seeds run in name order. The file starts with two comment lines and is never overwritten.

## seed:run

`kiseri seed:run [--only <name>]` runs every `.sql` file of the seeds folder, sorted by file name.

A seed has no markers: the whole file is the script. Statements are split as in a migration's up section, so `-- +kiseri-statement-begin` and `-- +kiseri-statement-end` keep a function body in one statement. The `-- +kiseri-up`, `-- +kiseri-down`, and `-- +kiseri-no-transaction` markers are an error in a seed.

Each seed runs in its own transaction. The first failing statement rolls that seed back and stops the run; seeds before it stay applied.

```text
seeded  sort_houses  (0 ms)
```

On a failure, stderr gets `failed  <name>  (rolled back)` and then the `error:` line. Without any seed files the command prints `no seeds to run`.

Every seed is read and split before the first one runs, so a file that does not parse stops the command with nothing changed. `--only` takes the file name with or without `.sql`, and fails when no seed has that name. An `.rs` file in the folder is an error, even when `--only` names another seed: [seeds are SQL only](/guide/cli#known-limits). Nothing records that a seed ran, so write each one to be safe to run again.
