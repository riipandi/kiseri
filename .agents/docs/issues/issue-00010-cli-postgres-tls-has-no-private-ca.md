---
status: open
created: 2026-12-21T01:25:00+07:00
updated: 2026-12-21T05:00:00+07:00
summary: "The CLI's sslmode=verify-full checked a Postgres certificate only against the bundled webpki roots, so a server signed by a private CA could not be verified from the kiseri command (done in plan-00018 Phase 22, pending the release). Open: MySQL and MariaDB have no verify-ca, because mysql_async ignores verify_identity=false on rustls 0.23."
count: 2
---

# Private CA support in the CLI's Postgres TLS

Found by Phase 19 of plan-00018 (`feat(cli): connect to Postgres over TLS`).

## `verify-full` has no way to name a root certificate

- status: open
  area: kiseri-cli
  summary: `connector` in `crates/kiseri-cli/src/tls.rs` (line 82) builds the `verify-full` root store from `webpki_roots::TLS_SERVER_ROOTS` (line 84) and nothing else, and the URL's `sslrootcert` is not read: `open_postgres` (`crates/kiseri-cli/src/context.rs`, line 410) passes `tokio-postgres` the URL with only `sslmode` rewritten (`read`, line 60), so a server whose certificate chains to a private or corporate CA fails `verify-full` with a certificate error and there is no CLI setting that fixes it. `verify-ca` is refused (line 56), so `require`, which does not check the certificate, is the only mode that connects to such a server today. The same gap exists for `mysql://`: `mysql_async` reads a private root from `OptsBuilder` only, not from the URL (K141).
  plan: plan-00018 (P3; Phase 22)
  trigger: the owner picks the shape, then the work is one phase. The likely shape is `sslrootcert=<path>` in the URL, as libpq reads it, because it adds no CLI flag or config key: `read` takes it out of the URL (`tokio-postgres` rejects an unknown parameter), `connector` adds the PEM file's certificates to the root store through `rustls`'s `RootCertStore::add_parsable_certificates` (no new crate beyond a PEM reader, which needs the owner's approval), and `verify-ca` could follow. The pick is the owner's: a URL parameter, a `kiseri.toml` key, or a flag.
  picks: the owner chose (2026-12-21) `sslrootcert=<path>` in the URL, `verify-ca` supported, the same parameter on `mysql://` and `mariadb://`, and v0.5.0 (plan-00018 C1 to C4, Phase 22). The direct dependency on `rustls-pki-types` (`pem` feature) for PEM parsing is approved (C5).
  note: left out of plan-00018's first picks on purpose (P3 names `webpki-roots` only). The mask of the URL needs no change, since a path is not a secret, but the file must be read once and never echoed.

## `verify_identity=false` does not skip the host name check on `mysql_async` 0.37.1

- status: open
  area: kiseri-mysql, kiseri-cli
  summary: `mysql_async`'s `DangerousVerifier` (`src/io/tls/rustls_io.rs`, line 173) tolerates a name mismatch only when `e.to_string().contains("NotValidForName")`. With `rustls` 0.23.49, `webpki` reports a mismatch as `CertificateError::NotValidForNameContext`, which prints `certificate not valid for name ".."; certificate is only valid for ..` (`rustls/src/error.rs`, lines 587 and 671) and not the variant's name, so the check never matches and `verify_identity=false` has no effect. The live run of plan-00018 Phase 22 showed it: a `mysql://` URL to `127.0.0.1` with a certificate that names `localhost`, `require_ssl=true`, `verify_identity=false`, and the right `sslrootcert` fails with that message, while Postgres `verify-ca` through the same certificate connects. So MySQL and MariaDB have no `verify-ca`; `sslrootcert` there gives full verification (chain and host name). The v0.4.0 docs said `verify_identity=false` accepts a mismatched name; Phase 22 corrected them.
  plan: plan-00018 (Phase 22)
  trigger: a `mysql_async` release that matches the variant (or a pick below), or the owner picks. Options: (1) leave it and document it (done); (2) give `kiseri-mysql` and the CLI a way to name the host the certificate holds, through `SslOpts::with_danger_tls_hostname_override`, a new URL parameter and an invented rule; (3) send the fix upstream and wait for a release, or patch with a fork, which the dependency rules need approved.
  picks: the owner chose (2026-12-21, phase 22 review) option 1: ship as is, `verify-ca` is Postgres-only and documented (plan-00018 C6); `MysqlDriverBuilder::root_certificate` and `connect_with` stay public (C7); `sslrootcert` stays refused with Postgres `disable`, `prefer`, and `require` (C8); `rustls-pki-types` with `features = ["std"]` is approved (C5, C9). Nothing in the code changes.
