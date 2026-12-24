# ClickHouse driver: which client to build on (DR-3)

Researched 2026-12-23 for roadmap-00002 DR-3. Sources: crates.io, the `clickhouse` 0.15.3 source, ClickHouse's `SECURITY.md`, the owner's reference <https://clickhouse.com/docs/integrations/language-clients/rust>, and the tree at `cbde48e` (v0.8.0). Probes ran over HTTP against `clickhouse/clickhouse-server` 26.12.4.14, 26.3.83.10, and 26.8.73.10 (single node, UTC), both raw and through the crate. Nothing ran against ClickHouse Cloud, a cluster, or a replicated table. The scratch probes were not kept; their results are below. The SQL side is in `clickhouse-dialect.md`.

## Answer

Build `kiseri-clickhouse` on the official **`clickhouse` 0.15.3** (`default-features = false`, features `rustls-tls-ring` and `rustls-tls-webpki-roots`). It runs a statement verbatim (`Client::query_raw`), sends values as server-side parameters (`Query::param`), and returns raw bytes in any format (`fetch_bytes`), so a driver with no compile-time row type can sit on it. It adds six crates to the lock and no `aws-lc`.

Three facts shape the driver:

1. The server accepts at most 1,000 form fields, so a statement carries at most about 1,000 parameters. A larger insert must send its rows another way.
2. A placeholder names a type (`{p1:Int64}`), and the core's placeholder hook sees only the number.
3. HTTP is stateless and there are no transactions, so nothing on the server frees a migration lock when its owner dies.

## Candidates

| Crate | Version (published) | Protocol | License, MSRV | Verdict |
| --- | --- | --- | --- | --- |
| `clickhouse` | 0.15.3 (2026-10-13) | HTTP on `hyper` 1, tokio | MIT OR Apache-2.0, 1.89 | Pick. Official (ClickHouse/clickhouse-rs), 6.17M downloads in 90 days |
| `klickhouse` | 0.17.0 (2026-12-02) | Native TCP, tokio | MIT OR Apache-2.0, 1.88 | Community, 179k downloads in 90 days. Not built or probed |
| `clickhouse-arrow` | 0.2.1 (2025-12-14) | Native TCP, Arrow | Apache-2.0, none declared | A year without a release. Not built or probed |
| `clickhouse-rs` | 0.1.21 | Native TCP | MIT | Stale |
| `hyper` 1 directly | in the lock | HTTP | - | Would repeat the crate's pool, TLS, multipart parameters, and mid-stream error detection |

## Build facts for `clickhouse` 0.15.3

- Builds on Rust 1.90 (`cargo +1.90.0 check`), the workspace's MSRV. The README ties the MSRV to the second-to-last stable release at the start of each `0.x.0`, so a minor bump can outrun ours: pin with `=`.
- New to `Cargo.lock`: `clickhouse`, `clickhouse-macros` 0.3.0, `clickhouse-types` 0.1.4, `bnum` 0.13.0, `bstr` 1.14.0, `serde_derive_internals` 0.29.1. `hyper` 1.13.1, `hyper-util`, `hyper-rustls`, `webpki-roots`, and `url` are already there.
- `cargo tree -i aws-lc-rs` finds nothing with the features above. The feature `rustls-tls` alone would bring `aws-lc`.
- `cargo deny` with this repository's `deny.toml`: advisories, bans, and sources pass. The license check failed only on the unlicensed scratch crate.

## API the driver uses

| Need | API | Finding |
| --- | --- | --- |
| SQL verbatim | `Client::query_raw(sql)` | A `?` in the text stays a `?` |
| Parameters | `Query::param(name, value)` | Sent as `param_<name>` in a multipart body. Escapes quotes, backslashes, and tabs. The text `\N` stays text and does not become null |
| Raw parameter text | `Query::with_setting("param_p1", text)` | Goes into the multipart body too: 0.15.3 sends every setting named `param_*` there (`query.rs:265-272`). The text is sent as given, so the caller escapes it |
| Settings, `query_id` | `Query::with_setting` | - |
| Rows | `Query::fetch_bytes("RowBinaryWithNamesAndTypes")` | Names and types first, then rows. `BytesCursor::next` is cancel-safe per its doc |
| Type names | `clickhouse-types` | Parses `Nullable(Decimal(10, 2))` and the rest |
| Row data for an insert | `Client::insert_formatted_with(sql)` | Streams bytes in any format; `end()` returns `()` with no count |
| Written rows | `BytesCursor::summary()` | `written_rows` was right for `insert .. values` (100) and `insert .. select` (5,000). `Query::execute` drops the summary |
| Mid-stream error | - | The server answers 200 and then fails; the cursor returned `Error::BadResponse` with code 395 |

`Error::BadResponse(String)` holds the server's text, `Code: 60. DB::Exception: .. (UNKNOWN_TABLE) (version ..)`. There is no structured code, so the driver parses the number after `Code: `. A failed connection is `Error::Network`.

## Parameter limits and bulk inserts

`http_max_fields` is 1,000 and `http_max_field_value_size` is 131,072 bytes on a default server. Raising them in the URL has no effect, because the form is read first.

| Insert of 4 columns | Result |
| --- | --- |
| 250 rows as parameters (1,000 fields) | OK, 0.12 s |
| 260 rows as parameters | `Too many form fields` |
| 1,000 rows as parameters, SQL in the form | `Too many form fields`; at 5,000 rows, `Field value too long`, because the SQL text is a form field too |
| 100,000 rows as literals in `values` | OK, 0.11 s |
| 100,000 rows as `format JSONCompactEachRow` | OK, 0.08 s |

Other statements are bounded by `max_query_size` (262,144 bytes): an `in` list of 100,000 literals failed with code 62.

How each form treats values (`input_format_null_as_default = 0`):

| Value | Parameter in `values` | `JSONCompactEachRow` | `TabSeparated` |
| --- | --- | --- | --- |
| Null into a non-nullable column | Error 53 | Error 117 for `String`; **stored as `0`, no error**, for `Int32` | **Stored as an empty string, no error** |
| Text with a fraction into `DateTime` on 26.3 | **Stored as null, no error** (typed `String`); right when typed `DateTime64(6,'UTC')` | Error 27 | Error 27 |
| Bytes that are not UTF-8 | Works (`\xff`) | JSON cannot hold them | Works |
| `300` into `UInt8` | 44, no error | 44, no error | not probed |

Found while building the driver (2026-12-23, 26.8): `insert into t select * from input('c1 Nullable(Int64)') format JSONCompactEachRow` converts each value as a parameter is converted. A null fails with 349, a UTC time keeps its instant in a column with a time zone (the direct form reads it in the column's zone), and JSON or array text goes into a `JSON` or an `Array` column. It needs `insert_null_as_default = 0`. ClickHouse does not batch it with `async_insert`, which the direct form takes. The parameter limit in a multipart body is exactly 1,000, and a value fails somewhere between 131,073 and 300,000 bytes (`Field value too long`).

The overflow is ClickHouse's own behavior: the same happens with a literal. `TabSeparated` is out because of the silent null.

## Sessions, cancellation, errors

- **Sessions.** `session_id` gives temporary tables and `set`. A second statement on a busy session fails with code 373. On a cluster a session needs sticky routing (ClickHouse's docs).
- **Dropped connection.** With default settings a `select` whose client closed the socket was gone within two seconds, because writing its next block failed. With `wait_end_of_query=1` it kept running for the four seconds watched. A statement that writes nothing while it runs, such as a mutation, was not probed.
- **`KILL QUERY WHERE query_id = {id:String} ASYNC`** stopped a running query in 0.6 s. A second statement with a running `query_id` fails with code 216.
- **A second statement** in one request is refused for a `select` (code 62). After `insert .. values (..);` the trailing statement did not run, and no error came back.
- **Settings and read-only users.** A user with `readonly = 1` can send parameters but no setting (code 164), so a driver that always sends settings locks such a user out.

| Code | Name | Meaning for Kiseri |
| --- | --- | --- |
| 60 | `UNKNOWN_TABLE` | Missing table |
| 47 | `UNKNOWN_IDENTIFIER` | Missing column |
| 57 | `TABLE_ALREADY_EXISTS` | The migration lock is taken |
| 53, 349 | `TYPE_MISMATCH`, `CANNOT_INSERT_NULL_IN_ORDINARY_COLUMN` | Null in a non-nullable column (53 also covers other mismatches) |
| 469 | `VIOLATED_CONSTRAINT` | Check violation; the message carries the values |
| 62 | `SYNTAX_ERROR` | - |
| 159 | `TIMEOUT_EXCEEDED` | HTTP 408 |
| 164 | `READONLY` | - |
| 516 | `AUTHENTICATION_FAILED` | HTTP 403 |

There is no unique or foreign-key violation, because ClickHouse has neither constraint. Two rows with one primary key are both kept.

## Migration lock candidates

ClickHouse has no session lock, no unique key, and no `update .. returning`.

| Candidate | Finding |
| --- | --- |
| `create table` as a mutex | Atomic: 12 concurrent creators, one winner, the rest code 57. The same error on 26.3. A dead owner leaves the table behind |
| `KeeperMap` table | Refused on a default server (code 36: `keeper_map_path_prefix` is not set) |
| Insert a row, then read who is first | Not atomic without a coordinator; not probed |
| A lease on the table | Taking over a stale lock by `rename table` is atomic, but it cannot name which owner's table it moves, so two migrators can still pass |

## Server versions

ClickHouse's `SECURITY.md` on 2026-12-23 lists 26.12, 26.11, 26.10, 26.8, and 26.3 as supported. 26.3 and 26.8 are the long-term ones. Their images are 252 MB and 263 MB, native on Apple silicon.

## Prior art

Kysely ships no ClickHouse dialect. The community one, `founderpathcom/kysely-clickhouse` at `ae95a82` (2026-11-26), derives from the MySQL compiler, writes values into the SQL as escaped literals, sends plain inserts as JSON rows, rewrites `update` to `alter table .. update`, takes `written_rows` from the summary, and has an empty migration lock.

## Open questions

- ClickHouse Cloud and clusters: whether `create table` as a mutex, and a read after a write, hold across replicas.
- Whether closing the connection alone stops an `insert .. select`. A mutation goes on after `kill query` ends the wait for it (`tests/driver.rs`).
- The per-row cost of decoding `RowBinary` into `Value`.
