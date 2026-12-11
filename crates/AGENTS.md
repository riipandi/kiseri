# crates/

The published crates. Rules: `.agents/docs/rust.md`; decisions: `.agents/docs/architecture.md`.

- Dependency direction: `kiseri` depends on no other kiseri crate and on no database driver; `kiseri-sqlite`, `kiseri-turso`, and `kiseri-postgres` depend on `kiseri` only; `kiseri-cli` may depend on all of them. A driver crate never depends on another driver crate.
- As in Kysely, `kiseri` carries every dialect's compiler, adapter, and introspector (`DefaultQueryCompiler`, then the SQLite and Postgres overrides); a driver crate holds only its `Driver` and connection, and picks the compiler. Turso uses the SQLite compiler.
- Values are always bound as parameters; identifiers always pass through the dialect's quoting. A raw-SQL helper says so in its name and its doc.
- Dependencies are declared once in `[workspace.dependencies]` with the full `"x.y.z"` and only the features used; each crate sets `[lints] workspace = true` and inherits the `[workspace.package]` fields.
- Public items are documented (`missing_docs` is an error under clippy); the rest is `pub(crate)` (`unreachable_pub = "deny"`). `unsafe` is denied.
- Every crate shares the workspace version; `cargo publish --workspace` publishes them in dependency order.
- Before claiming done: the `rust-verify-harden` skill.
