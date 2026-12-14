# Transactions

A closure that commits on `Ok` and rolls back on `Err`, a rollback you can see, and a transaction you end yourself, with a savepoint to undo part of it. Inside a transaction use `trx`, not `db`: SQLite has one connection and the transaction holds it. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-transactions
```

Output:

```text
after commit: ["Harry Potter", "Hermione Granger"]
rolled back: UNIQUE constraint failed: deposit.owner (code 2067)
after rollback: ["Harry Potter", "Hermione Granger"]
after savepoint: ["Harry Potter", "Hermione Granger", "Luna Lovegood"]
after drop: ["Harry Potter", "Hermione Granger", "Luna Lovegood"]
after commit, using it again: the transaction is already committed
```
