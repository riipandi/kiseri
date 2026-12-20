---
status: open
created: 2026-12-21T01:25:00+07:00
updated: 2026-12-21T03:30:00+07:00
summary: "The CLI's sslmode=verify-full checks a Postgres certificate only against the bundled webpki roots, so a server signed by a private CA cannot be verified from the kiseri command. One item, targeted at v0.5.0 (plan-00018 Phase 22)."
count: 1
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
