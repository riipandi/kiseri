# Streaming

Reading a large result a chunk at a time with `stream` and `stream_as`, so the rows are never all in memory, and stopping early. `kiseri` returns a `futures_core::Stream`; the example polls it by hand, so it needs only `futures-core`. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-streaming
```

Output:

```text
streamed 500 rows, the last one is Charm 500
1: Charm 1
2: Charm 2
3: Charm 3
5 rows with id above 495
```
