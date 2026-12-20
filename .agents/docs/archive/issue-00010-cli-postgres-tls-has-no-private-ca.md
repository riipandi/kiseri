---
status: resolved
created: 2026-12-21T01:25:00+07:00
updated: 2026-12-21T04:17:12+07:00
summary: "The CLI's sslmode=verify-full checked a Postgres certificate only against the bundled webpki roots, so a server signed by a private CA could not be verified. Landed in plan-00018 Phase 22 (v0.5.0): sslrootcert on postgres://, mysql://, and mariadb:// URLs, and sslmode=verify-ca on Postgres. The MySQL verify-ca limit moved to issue-00011."
count: 2
---

# Private CA support in the CLI's Postgres TLS

Found by Phase 19 of plan-00018 (`feat(cli): connect to Postgres over TLS`).

## `verify-full` has no way to name a root certificate

- status: resolved (plan-00018 Phase 22, `9b43347`, PR #83; `root_cert.rs` and `tls.rs`, K156, K157; the CLI configuration, limitations, and MySQL driver pages in both languages; live run against Postgres 17 and MySQL 8.4 with a private CA: `verify-full` and `verify-ca` connect with `sslrootcert` and fail without it, and `verify-full` fails on a host name the certificate lacks while `verify-ca` connects)
  area: kiseri-cli
  summary: `connector` in `crates/kiseri-cli/src/tls.rs` (line 82) builds the `verify-full` root store from `webpki_roots::TLS_SERVER_ROOTS` (line 84) and nothing else, and the URL's `sslrootcert` is not read: `open_postgres` (`crates/kiseri-cli/src/context.rs`, line 410) passes `tokio-postgres` the URL with only `sslmode` rewritten (`read`, line 60), so a server whose certificate chains to a private or corporate CA fails `verify-full` with a certificate error and there is no CLI setting that fixes it. `verify-ca` is refused (line 56), so `require`, which does not check the certificate, is the only mode that connects to such a server today. The same gap exists for `mysql://`: `mysql_async` reads a private root from `OptsBuilder` only, not from the URL (K141).
  plan: plan-00018 (P3; Phase 22)
  trigger: the owner picks the shape, then the work is one phase. The likely shape is `sslrootcert=<path>` in the URL, as libpq reads it, because it adds no CLI flag or config key: `read` takes it out of the URL (`tokio-postgres` rejects an unknown parameter), `connector` adds the PEM file's certificates to the root store through `rustls`'s `RootCertStore::add_parsable_certificates` (no new crate beyond a PEM reader, which needs the owner's approval), and `verify-ca` could follow. The pick is the owner's: a URL parameter, a `kiseri.toml` key, or a flag.
  picks: the owner chose (2026-12-21) `sslrootcert=<path>` in the URL, `verify-ca` supported, the same parameter on `mysql://` and `mariadb://`, and v0.5.0 (plan-00018 C1 to C4, Phase 22). The direct dependency on `rustls-pki-types` with `features = ["std"]` for PEM parsing is approved (C5, C9).
  note: left out of plan-00018's first picks on purpose (P3 names `webpki-roots` only). The mask of the URL needs no change, since a path is not a secret, but the file must be read once and never echoed.

## `verify_identity=false` does not skip the host name check on `mysql_async` 0.37.1

- status: resolved (documented, and moved to issue-00011 where the limit stays tracked: the owner chose to ship it as is, plan-00018 C6, 2026-12-21)
  area: kiseri-mysql, kiseri-cli
  summary: found by the live run of Phase 22: `mysql_async` tolerates a name mismatch only when the error text holds `NotValidForName`, which `rustls` 0.23 no longer writes, so `verify_identity=false` is a no-op and MySQL and MariaDB have no `verify-ca`. `sslrootcert` there gives full verification. The full evidence is in issue-00011.
  plan: plan-00018 (Phase 22)
  picks: the owner chose (2026-12-21, phase 22 review) option 1: ship as is, `verify-ca` is Postgres-only and documented (C6); `MysqlDriverBuilder::root_certificate` and `connect_with` stay public (C7); `sslrootcert` stays refused with Postgres `disable`, `prefer`, and `require` (C8); `rustls-pki-types` with `features = ["std"]` is approved (C5, C9). Nothing in the code changed.
