# Value types

JSON, UUID, and date and time values: how SQLite stores each one and how it reads back. The crate turns on the `json`, `uuid`, and `jiff` features of `kiseri` and `kiseri-sqlite`; they are off by default. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-value-types
```

Output:

```text
id, as bytes: 16
profile, as text: {"carries":["letters","parcels"],"species":"snowy owl"}
hatched, as text: 1980-07-31
first flight, as text: 1991-07-31T08:00:00Z
id: 6ba7b810-9dad-11d1-80b4-00c04fd430c8
species: "snowy owl"
hatched: 1980-07-31
first flight: 1991-07-31T08:00:00Z
```
