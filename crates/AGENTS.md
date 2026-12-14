# crates/

The published crates. Rules: `.agents/docs/rust.md`; decisions: `.agents/docs/architecture.md`.

- Dependency direction: `kiseri` depends on no database driver and only on `kiseri-macros` (optional, `macros` feature); `kiseri-sqlite`, `kiseri-postgres`, `kiseri-turso`, and `kiseri-libsql` depend on `kiseri` only; `kiseri-cli` may depend on all of them. A driver crate never depends on another driver crate's driver. `kiseri-conformance` (`publish = false`) depends on `kiseri` only and is a dev-dependency of each driver crate.
- Only `kiseri-postgres` and `kiseri-cli` use tokio; every other crate is runtime-neutral (`kiseri-sqlite` has `tokio` as a dev-dependency, to run the README example as a doc test).
- A database's compiler, adapter, introspector, and `Dialect` live in its driver crate (`src/dialect/`, exported at the crate root), and the driver behind the crate's default `driver` feature (`rusqlite`; `tokio-postgres`, `deadpool-postgres`, and `tokio`); `kiseri` keeps the traits and `DefaultQueryCompiler`. Turso and libSQL will use the SQLite dialect through `kiseri-sqlite` with `default-features = false`. A new dialect needs only public items of `kiseri` (`introspection::query`, `driver::NoDriver`, `migration::DEFAULT_MIGRATION_TABLE`). `kiseri` has `kiseri-sqlite` and `kiseri-postgres` as path-only dev-dependencies for its integration tests, so its unit tests cannot use them.
- Values are always bound as parameters; identifiers always pass through the dialect's quoting. A raw-SQL helper says so in its name and its doc.
- Dependencies are declared once in `[workspace.dependencies]` with the full `"x.y.z"` and only the features used; each crate sets `[lints] workspace = true` and inherits the `[workspace.package]` fields.
- Public items are documented (`missing_docs` is an error under clippy); the rest is `pub(crate)` (`unreachable_pub = "deny"`). `unsafe` is denied.
- Every crate shares the workspace version; `cargo publish --workspace` publishes them in dependency order.
- A driver that wraps a synchronous library (`kiseri-sqlite`) keeps the connection on one `std::thread`, replies through a waker-based oneshot, streams through a bounded channel, and ties the connection's availability to the connection value. Traps: `.agents/docs/rust.md`, "Traps".
- A migration runs on one pinned connection, in its own transaction with its recorded row (`rust.md`, "Rust code"); the Postgres lock is polled with `pg_try_advisory_lock`, never a blocking `pg_advisory_lock`, and a dropped run kills its session so the lock never returns to the pool. `kiseri::migrations!` needs `println!("cargo:rerun-if-changed=migrations");` in the user's `build.rs`: a macro cannot track a new file on Rust 1.100.
- Query logging: core emits the `tracing` events (feature `tracing` on `kiseri`); a driver crate has no logging code and no feature for it.
- Postgres binding and portals: a `Value` binds by the server's parameter type (`tokio-postgres` binds `i64` to `int8` only), and a portal needs a transaction (`rust.md`, "Traps").
- `kiseri-cli` adds no migration logic: every command drives the core `Migrator`. A name reaches the CLI's own SQL only as an identifier or table node (`Session`), and a database URL is printed only through `mask_url`.
- Before claiming done: the `rust-verify-harden` skill.
