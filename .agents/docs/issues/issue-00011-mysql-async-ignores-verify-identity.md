---
status: considering
created: 2026-12-21T04:17:12+07:00
updated: 2026-12-21T04:17:12+07:00
summary: "mysql_async 0.37.1 does not honour verify_identity=false on rustls 0.23, so MySQL and MariaDB have no verify-ca in the CLI or the driver; sslrootcert there verifies the host name too. One item, parked until a mysql_async release or an owner pick."
count: 1
---

# `mysql_async` ignores `verify_identity=false`

Found by the live run of plan-00018 Phase 22 (`feat(cli): verify TLS against a private root CA`, PR #83), and split out of issue-00010 when that issue closed.

## `verify_identity=false` does not skip the host name check on `mysql_async` 0.37.1

- status: considering (trigger: a `mysql_async` release whose check matches `NotValidForNameContext`, or the owner picks option 2 or 3 below)
  area: kiseri-mysql, kiseri-cli
  summary: `mysql_async`'s `DangerousVerifier` (`src/io/tls/rustls_io.rs`, line 173) tolerates a name mismatch only when `e.to_string().contains("NotValidForName")`. With `rustls` 0.23.49, `webpki` reports a mismatch as `CertificateError::NotValidForNameContext`, which prints `certificate not valid for name ".."; certificate is only valid for ..` (`rustls/src/error.rs`, lines 587 and 671) and not the variant's name, so the check never matches and `verify_identity=false` has no effect. The live run of plan-00018 Phase 22 showed it: a `mysql://` URL to `127.0.0.1` with a certificate that names `localhost`, `require_ssl=true`, `verify_identity=false`, and the right `sslrootcert` fails with that message, while Postgres `verify-ca` through the same certificate connects. So MySQL and MariaDB have no `verify-ca`; `sslrootcert` there gives full verification (chain and host name). The v0.4.0 docs said `verify_identity=false` accepts a mismatched name; Phase 22 corrected them.
  plan: plan-00018 (Phase 22, archived)
  trigger: a `mysql_async` release that matches the variant (or a pick below), or the owner picks. Options: (1) leave it and document it (done); (2) give `kiseri-mysql` and the CLI a way to name the host the certificate holds, through `SslOpts::with_danger_tls_hostname_override`, a new URL parameter and an invented rule; (3) send the fix upstream and wait for a release, or patch with a fork, which the dependency rules need approved.
  note: the owner chose option 1 on 2026-12-21 (plan-00018 C6): ship as is. `verify-ca` is Postgres-only, and the docs (CLI configuration, limitations, MySQL driver page) say that `sslrootcert` on MySQL and MariaDB checks the host name as well. The v0.4.0 pages that said `verify_identity=false` accepts a mismatched name were corrected in v0.5.0 (K156).
