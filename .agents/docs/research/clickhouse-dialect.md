# ClickHouse SQL against Kiseri's compiler (DR-3)

Researched 2026-12-23 on server 26.12.4.14; forms marked † were also run on 26.3.83.10 and 26.8.73.10. The driver side is in `clickhouse.md`. Kysely has no ClickHouse dialect, so Kysely is silent on every row here.

## Forms that run but mean something else

These are the dangerous ones: no error, different rows.

| Form | On ClickHouse | What restores the meaning |
| --- | --- | --- |
| `left`, `right`, `full join` | An unmatched side gives `0` or `''`, not null | Setting `join_use_nulls = 1` † |
| `a union all b order by x limit 1` | `order by` and `limit` apply to `b` only (two rows came back) | Wrap: `select * from (a union all b) order by x limit 1`. Parenthesized operands do not help (code 62) |
| Null into a non-nullable column | The column's default is stored | Setting `input_format_null_as_default = 0`, then error 53 † |
| `"name" text` in `create table` | Not nullable; every other database makes it nullable | Setting `data_type_default_nullable = 1` † (the primary key then needs `not null`, or error 44), or write `Nullable(String)` |
| `primary key` | A sort key, not unique | Nothing |
| `300` into `UInt8` | 44 | Nothing |
| `sum("n") as "n" .. where "n" > 1` | The alias wins over the column: error 184 | Another alias |

A bare `intersect` or `except` keeps duplicates (`[1, 1, 2]` intersected with `[1, 1, 3]` gives two rows; run on 26.8 in Phase 2 of plan-00022), so the printer writes `distinct`. With `all`, the results match the standard.

## Queries

| Form | Result |
| --- | --- |
| Double-quoted identifiers; `""` and `\"` inside them | Run. A backslash escapes inside identifiers and strings, so both must be escaped. An empty identifier is code 62 |
| `union` with no `all` or `distinct` | Refused on 26.12 (code 558) unless `union_default_mode` is set; with it set to `DISTINCT` it runs †. `union distinct` runs with no setting |
| CTEs, `with recursive`, column lists, `as materialized` | Run. A recursive CTE takes `union all` only (code 1 with `union distinct`) |
| Windows, `filter (where ..)`, `distinct on`, `count(distinct ..)` | Run |
| `is distinct from`, `ilike`, `regexp`, `between`, tuple `in`, empty `in ()` | Run |
| `limit`, `offset` alone, `nulls last` | Run, with parameters |
| Correlated `exists`, scalar subquery | Run |
| `(values ..) as t(a, b)` | Runs on 26.8 and 26.12; code 62 on 26.3 |
| `cast(x as text)` of a null | Errors 349 and 70 without `cast_keep_nullable = 1` |
| `lateral` | Code 344 without an experimental setting |
| `for update`, `merge into` | Code 62 |
| `json_object`, `json_extract` | Unknown functions. A `JSON` column is read as `"js"."wand"` |
| `explain select ..` | Runs; `explain (format json)` is code 62 |

## Parameters

`{p1:Int64}`, `String`, `Bool`, `Float64`, `Nullable(String)`, `Date32`, and `DateTime64(6, 'UTC')` work as parameter types in a `select`. `Int64` was also run in `limit` and `offset`, and `Int64` and `String` in `update` and `delete`.

- A `String` compares with `Date`, `UUID`, and `Decimal` columns, and a `String` in `values` converts into `Date`, `Decimal`, `UInt64`, `UUID`, and `JSON` columns.
- A `String` with a fraction against a `DateTime` column fails on 26.3 (code 53) and is stored as null by an insert there, so a time value needs `DateTime64(6, 'UTC')`.
- `Nullable(Nothing)` works for null on 26.12 only (code 48 on 26.3 and 26.8). `Nullable(String)` stores a null in `Int32`, `Date`, `UUID`, `DateTime`, `Decimal`, `Bool`, and `Float64` columns on all three. `"n" is not distinct from {p:Nullable(String)}` fails with code 43 for an integer column.

## Writes

| Form | Result |
| --- | --- |
| `insert .. values` with several rows, `default` as a value, `insert .. select` | Run |
| `insert .. default values`, any `returning` | Refused (codes 62 and 27) |
| `update "t" set .. where ..` | Code 48 on a plain table †: it needs `enable_block_number_column` and `enable_block_offset_column` set on the table. With them it runs; the target takes no alias |
| `alter table "t" update .. where ..` | Runs on any `MergeTree` table †. A key column cannot change (code 420) |
| `delete from "t" where ..` | Runs †, with a subquery too |
| `update` or `delete` with no `where` | Code 62; `where true` runs |
| `with` before an `update` or a `delete`, an alias on the target, `explain alter table` | Code 62 |
| Affected rows | `written_rows` is right for inserts and 0 for `update` and `delete` |
| Read after write, one node | 40 rounds of insert, read, delete, read: no stale read |

A mutation returns before it finishes unless `mutations_sync` is set (default 0); `lightweight_deletes_sync` defaults to 2.

## Schema

| Form | Result |
| --- | --- |
| `create table` with no engine | `MergeTree`, ordered by the primary key, or by nothing when there is none † |
| `varchar(n)`, `text`, `integer`, `bigint`, `boolean`, `timestamp`, `double precision`, `decimal(p, s)`, `date` | Accepted; `varchar(n)` is `String` and `timestamp` is `DateTime` (whole seconds) |
| `uuid`, `json` | `uuid` is an unknown type: the names are case-sensitive (`UUID`). `json` runs on 26.3 and 26.8 |
| `int2`, `int4`, `int8`, `float4`, `float8`, `timestamptz`, `timetz`, `jsonb`, `serial` | Unknown types (code 50) on 26.3 and 26.8 |
| `timestamp(3)`, `datetime(3)`, `time(3)` | `DateTime64(3)`, `DateTime64(3)`, `Time64(3)` |
| Migration table as Kiseri writes it | Runs unchanged |
| `check` constraint | Runs and is enforced; a `check` on a column is code 62 |
| `not null` in `add column`, `modify column`, and `alter column .. type` | Code 62 on 26.3, runs on 26.8. In `create table` it runs on both, after a `default` too |
| `generated always as` on a column | Code 62; ClickHouse writes `materialized` or `alias` |
| `unique`, `references`, `foreign key`, a named `primary key` constraint | Code 62 |
| `alter column .. set default`, `drop default`, `set not null` | Code 62; `modify column` runs |
| `create index` | Needs `type` (code 80). `type minmax` runs; `drop index "i" on "t"` runs |
| `alter table` add, drop, rename column, `alter column .. type`, `modify column`, add and drop a check | Run |
| `alter table .. rename to` | Code 62; `rename table a to b` runs |
| `create view`, `create or replace view`, `create materialized view`, `create table .. as select` | Run |
| `create temporary table` | Runs, and needs a session to be of use |
| `create schema`, `drop .. cascade` | Code 62; `create database` runs |

An engine, `order by`, or `partition by` clause fits after the columns, where `CreateTableBuilder::modify_end` writes. A type such as `LowCardinality(String)` goes through `sql::raw`.

## Transactions

`begin transaction` is code 48 (`Transactions are not supported`), `savepoint` is code 62.

## Introspection

`system.tables` gives the name, engine, and comment; `system.columns` gives the type with `Nullable(..)`, the default kind and expression, the comment, and the position. `currentDatabase()` is the schema. `information_schema` exists too.

## Conformance

The 119 shared cases assume more than ClickHouse has: 17 are in `transaction.rs`, and others need a unique violation, a generated key, or a row count from an update. `Profile` (`crates/kiseri-conformance/src/harness.rs`) has no field for a database without transactions, without unique keys, or without counts.
