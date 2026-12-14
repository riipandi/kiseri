# Insert, update, delete

Writing rows: multi-row `insert_into`, `returning`, `update_table` with `set`, `delete_from`, and the counts that `execute_result` reports. A statement without `returning` gives counts; with it, the same statement gives rows back. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-insert-update-delete
```

Output:

```text
InsertResult { insert_id: Some(3), num_inserted_or_updated_rows: Some(3) }
new row Daedalus Mask has id 4
UpdateResult { num_updated_rows: 1 }
Cryptex has 1 visit
Priory Keystone is now at Rosslyn Chapel
DeleteResult { num_deleted_rows: 2 }
deleted the rest: ["Cryptex", "Priory Keystone"]
```
