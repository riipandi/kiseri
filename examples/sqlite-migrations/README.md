# Migrations

SQL files read from the `migrations/` folder plus one migration written inline, applied by the `Migrator` in a batch, inspected with `status`, and rolled back. The folder is resolved through `CARGO_MANIFEST_DIR`, so the example runs from any directory. Read [`src/main.rs`](src/main.rs). To compile the migrations into the binary instead, see [`sqlite-embedded-sql-migrations`](../sqlite-embedded-sql-migrations/README.md) and [`sqlite-embedded-rust-migrations`](../sqlite-embedded-rust-migrations/README.md).

```sh
cargo run -p example-sqlite-migrations
```

Output (shortened):

```text
before:
  00000001_create_house_table Pending
  00000002_create_wizard_table Pending
  00000003_add_wand_column Pending
migrate to latest:
  ran 00000001_create_house_table (Up) in 0 ms
  ran 00000002_create_wizard_table (Up) in 0 ms
  ran 00000003_add_wand_column (Up) in 0 ms
3 applied, batch 1
again: 0 applied
rollback batch:
  ran 00000003_add_wand_column (Down) in 0 ms
  ran 00000002_create_wizard_table (Down) in 0 ms
  ran 00000001_create_house_table (Down) in 0 ms
3 rolled back
```
