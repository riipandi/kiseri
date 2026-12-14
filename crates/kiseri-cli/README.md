# kiseri-cli

The `kiseri` command for [kiseri](https://crates.io/crates/kiseri): migrations, seeds, and one-off queries.

> **Status:** early. `kiseri init`, `kiseri completions <shell>`, the `migration:` commands (`create`, `run`, `rollback`, `reset`, `fresh`, `status`, `fix`), and the `database:` commands (`create`, `drop`, `reset`) work, and a folder with Rust migrations runs through your own binary (`kiseri_cli::run`); the seed and sql commands are declared but not implemented yet. See the [project README](https://github.com/riipandi/kiseri#readme) for the roadmap.

## Install

```sh
brew install riipandi/tap/kiseri   # Homebrew (macOS, Linux)
cargo binstall kiseri-cli          # prebuilt binary through cargo-binstall
cargo install kiseri-cli           # build from source
```

Every channel installs the same binary, `kiseri`.

## Planned commands

Commands are grouped as `<group>:<verb>`. The first is `kiseri migration:create <name>`, which writes the next migration file (`000001_create_wizard_table.sql`, holding both the up and down SQL). The rest of the `migration:`, `seed:`, and `database:` groups follow.

## License

Licensed under either of [Apache License 2.0](https://github.com/riipandi/kiseri/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/riipandi/kiseri/blob/main/LICENSE-MIT) at your option.
