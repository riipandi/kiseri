# FromRow

Decoding rows into your own structs with `#[derive(FromRow)]`: matching columns by field name, `Option` for nullable columns, the `rename`, `default`, `try_from`, and `flatten` attributes, and the `_as` execute methods. The derive needs the `macros` feature of `kiseri`, which this crate enables. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-from-row
```

Output:

```text
1 Harry Potter: wand Some("Holly")
2 Luna Lovegood: wand None
Luna Lovegood is in year 4 (id 2, owl "")
take first: true
take first or throw: the query returned no row
no column `first_name` in the row
```
