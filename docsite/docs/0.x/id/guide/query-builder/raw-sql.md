---
title: Raw SQL
description: Masukkan raw SQL ke query di balik nama yang menyatakan bahwa itu raw, dan bind atau quote semua yang datang dari luar.
---

# Raw SQL

Cara menulis raw SQL di [query builder](/guide/query-builder) tanpa membuka celah injection. Setiap snippet memakai `compile_only()`, jadi menampilkan SQL tanpa database.

## Raw SQL

Raw SQL tetap tersedia di balik nama yang menyatakan bahwa itu raw. `sql::raw` memasukkan teks ke query apa adanya, jadi hanya menerima string literal. `String` tidak akan dikompilasi. Teks yang dibangun saat runtime butuh `AssertSqlSafe` yang eksplisit, yaitu janjimu bahwa teks itu tidak memuat input dari pengguna:

```rust {15,19}
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;
use kiseri::sql::{self, AssertSqlSafe};

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("spell")
    .select(["name"])
    .and_where("created_at", "<", sql::raw("now()"))
    .order_by(sql::raw("random()"))
    .compile()?;
println!("{}", query.sql);

let column = String::from("name");
let query = db
    .select_from("spell")
    .select(["id"])
    .order_by(sql::raw(AssertSqlSafe(format!("lower({column})"))))
    .compile()?;
println!("{}", query.sql);
```

```text
select "name" from "spell" where "created_at" < now() order by random()
select "id" from "spell" order by lower(name)
```

Helper `sql` lainnya mengikuti aturan yang biasa: `sql::val` meng-bind sebuah nilai, dan `sql::id`, `sql::ref_`, serta `sql::table` meng-quote nama.
