---
status: open
created: 2026-12-15T02:03:39+07:00
updated: 2026-12-15T02:03:39+07:00
summary: "tokio-postgres 0.7.19 gates MakeTlsConnect behind its `runtime` feature, which plan-00008 turns off, so the builder's `tls(connector)` cannot take a MakeTlsConnect<Socket> as P4 says; one open item, a decision for plan-00008 phase 3."
count: 1
---

# The TLS connector trait needs tokio-postgres's runtime feature

Found by plan-00008 phase 2, while moving the driver to `Config::connect_raw`.

## MakeTlsConnect is absent without the runtime feature

- status: open
  area: kiseri-postgres/pool
  summary: `tokio_postgres::tls::MakeTlsConnect` and `impl MakeTlsConnect for NoTls` carry `#[cfg(feature = "runtime")]` (`tokio-postgres-0.7.19/src/tls.rs:38`, `:85`). The feature is only `tokio/net` and `tokio/time` (`Cargo.toml`, `[features]`), but those are exactly what plan-00008 forbids in a smol build, and P6 turns the feature off. `TlsConnect` and `TlsStream` are not gated, and `Config::connect_raw` and `CancelToken::cancel_query_raw` take a `TlsConnect`. So the driver connects and cancels with `NoTls` as a `TlsConnect<Socket>`, but a TLS connector that implements `MakeTlsConnect<Socket>` (`tokio-postgres-rustls`, `postgres-native-tls`) cannot be named, and phase 3's `tls(connector)` has no bound to use. Between phase 2 and phase 3 the driver has no TLS.
  options:
    1. A kiseri trait (a factory from the host name to a `TlsConnect<Socket>`), implemented by the user for their connector in about ten lines: keeps tokio's `net` and `time` out of every build, but no connector crate fits as it is, and kiseri owns one more public trait.
    2. A feature `tls` that turns on `tokio-postgres/runtime` and a `tls(connector)` bound of `MakeTlsConnect<Socket>`: the existing connector crates fit, and tokio's `net` and `time` code is compiled only with that feature (no tokio runtime is started or needed); the `cargo tree` check of plan-00008 holds for builds without `tls`. [recommended: smallest API, drop-in with the ecosystem]
    3. Turn `runtime` back on for every build: simplest, but the no-tokio-runtime promise would then read "no tokio `rt`" only.
  plan: plan-00008 phase 3 (the builder) is blocked on the pick.
  trigger: the owner picks an option before phase 3 starts.
