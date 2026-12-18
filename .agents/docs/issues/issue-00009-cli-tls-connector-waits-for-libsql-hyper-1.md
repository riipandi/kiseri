---
status: considering
created: 2026-12-18T16:42:09+07:00
updated: 2026-12-18T16:42:09+07:00
summary: "The CLI cannot open libsql:// and https:// URLs: the one TLS connector that fits libsql 0.10.0 (hyper-rustls 0.24, rustls 0.21) brings seven advisories, so the CLI refuses them until libsql moves to hyper 1. One item."
count: 1
---

# The CLI's TLS connector for libSQL

Found by Phase 8 of plan-00017 (`feat(cli): reach Turso and libSQL databases`).

## `libsql://` and `https://` are refused by the CLI

- status: considering (trigger: `libsql` ships a release that uses `hyper` 1)
  area: kiseri-cli
  summary: `open_libsql` (`crates/kiseri-cli/src/context.rs`) refuses a URL that needs TLS before it connects, because `LibsqlDriver::with_database` takes a `libsql::Database` built with a connector, and the connector must satisfy `libsql` 0.10.0's `hyper` 0.14 bound (`libsql` 0.10.0 is the latest release). The owner approved `hyper-rustls` 0.24 for it (2026-12-18), but `cargo deny` and `cargo audit` with that graph reported seven advisories beyond the `h2` one already ignored: RUSTSEC-2026-0346 and 0349 on `rustls` 0.21.12, RUSTSEC-2026-0098, 0099, 0104, and 0382 on `rustls-webpki` 0.101.7, and RUSTSEC-2026-0381 on `webpki-roots` 0.25.4. `hyper-rustls` 0.27 and `tokio-rustls` 0.26 are clean but implement `hyper` 1's traits, which `libsql`'s connector bound does not accept. The owner chose to wait (option c): no dependency and no ignore.
  plan: plan-00017 (D75, T15)
  trigger: a `libsql` release on `hyper` 1. Then add `hyper-rustls` 0.27 (ring, web roots) to `kiseri-cli`'s `libsql` feature only, build the `libsql::Database` in `open_libsql`, convert `libsql://` to `https://`, drop the RUSTSEC-2026-0258 ignore in `deny.toml`, and run the handshake against a Turso Cloud scratch database, which no run has done yet. Until then `http://` works, such as a local `sqld` or a proxy in front of the database.
  note: the interim writer of a TLS connector on `tokio-rustls` 0.26 for `hyper` 0.14 (about 60 lines, new dependencies) was the other option and was not picked.
