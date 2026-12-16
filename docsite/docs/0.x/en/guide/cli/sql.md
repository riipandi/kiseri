---
title: The sql command
description: Run one SQL statement from the terminal and print the result as a table or as JSON.
---

# The `sql` command

:::warning Unreleased
The `sql` command works in the repository on SQLite and Postgres. Nothing is released yet, and names and flags can change before v0.1.0. [The `kiseri` command](/guide/cli) says how to build the binary from a checkout.
:::

`kiseri sql "<query>" [--json]` runs one statement and prints the result. The text is sent to the database as written, with no parameters, as `psql -c` does. It is not guarded: `sql` runs `drop table` as readily as `select`, against any database the URL names, so check the URL.

A result with rows prints as a text table: the column names, a rule of dashes, one line per row, and a row count. Each column is padded to its widest cell, and the last is not padded.

```text
rival  n  r    t    b
-----  -  ---  ---  ------
NULL   1  2.5  Ron  \xcafe
(1 row)
```

With `--json` the same statement prints one array with an object per row, keys in column order:

```json
[{"rival":null,"n":1,"r":2.5,"t":"Ron","b":"\\xcafe"}]
```

A repeated column name keeps both members, which a JSON object library would merge.

How a value prints:

| Value | Text | JSON |
| --- | --- | --- |
| `NULL` | `NULL` | `null` |
| Boolean | `true`, `false` | `true`, `false` |
| Integer, real | `1`, `2.5` (a real keeps its point: `1.0`) | a number. A NaN or infinite real is `null` |
| Text | As is, except that a line break, carriage return, and tab show as `\n`, `\r`, `\t`, so a row stays on one line, and any other control character or bidirectional override shows as `\u{1b}`, so a value cannot drive your terminal. Column names get the same treatment | A string |
| Blob | `\x` and lowercase hex, as Postgres prints a `bytea` | The same text as a string |
| Date, time, timestamp | ISO 8601. A `timestamptz` is RFC 3339 in UTC | A string |
| UUID | Hyphenated | A string |
| JSON, `jsonb` | Compact, keys sorted | A nested value, not a string |

Dates, UUIDs, and JSON come from Postgres columns. SQLite stores them as plain text or blobs and returns them that way. A Postgres column type `kiseri` has no value for fails with the driver's message; casting it in the query (`::text`) is the way around that.

A statement that returns no rows prints differently in the two modes. A statement the database counted (an `insert`, `update`, `delete`, or DDL) reports its count, and any other statement, such as a `select` that matched nothing, reports no rows. The JSON array stays on stdout so a script can always parse it, and the count goes to stderr:

| Statement | Text stdout | `--json` stdout | `--json` stderr |
| --- | --- | --- | --- |
| `select` with no match | `(0 rows)` | `[]` | empty |
| `update` that changed one row | `1 row affected` | `[]` | `1 row affected` |
| `create table` | `0 rows affected` | `[]` | `0 rows affected` |

A failed statement exits 1 with the database's own message:

```text
error: database error: near "selct": syntax error (code 1)
```
