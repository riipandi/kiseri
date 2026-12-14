# CLI migrate runner

A migrate runner: the binary a project writes so `kiseri migration:run` can reach Rust migrations. The `kiseri` binary cannot run `.rs` migrations itself, so `[migrations] runner` in `kiseri.toml` names a command that starts a binary like this one. The binary builds its `Migration::rust` list and hands it, with the command line, to `kiseri_cli::run`. Read [`src/main.rs`](src/main.rs) top to bottom.

It is not self-contained like the SQLite examples: it needs a project with a `kiseri.toml` and a `migrations/` folder that holds `.rs` files, and it takes the same command line as `kiseri`. From a project directory:

```sh
cargo run -p example-cli-migrate-runner -- -c kiseri.toml migration:run
```

Or point the project at the built binary:

```toml
[migrations]
runner = "cargo run --quiet -p example-cli-migrate-runner --"
```

The CLI tests (`crates/kiseri-cli/tests/rust_migrations.rs`) use this binary as their runner. That is why one migration fails on purpose: with `KISERI_EXAMPLE_FAIL` set, `000003_escape_azkaban.rs` drops a table that was never created, so the tests can check a failing Rust migration.
