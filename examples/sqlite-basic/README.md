# Basic

The first steps: open an in-memory database, create a table with the schema builder, insert rows, select them, and read the values out of a `Row`. It is the shortest example and the one the others build on. Read [`src/main.rs`](src/main.rs) top to bottom.

```sh
cargo run -p example-sqlite-basic
```

Output:

```text
sql: select "id", "first_name", "wand" from "wizard" order by "id"
1: Harry, wand: Some("Holly and phoenix")
2: Hermione, wand: Some("Vine and dragon")
3: Neville, wand: None
columns ["last_name"], first value Granger
```
