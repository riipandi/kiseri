---
title: Query builder
description: Susun query select, insert, update, dan delete, kompilasi menjadi SQL dengan parameter yang di-bind, lalu jalankan di SQLite atau Postgres.
---

# Query builder {#query-builder}

Query adalah method chain yang terbaca seperti SQL yang dihasilkannya. Kamu memilih dialect sekali, menyusun query, lalu memanggil `compile()`. Snippet di bagian ini memakai `compile_only()`, dialect tanpa driver, sehingga menampilkan SQL tanpa butuh database. Dialect berasal dari crate database-nya (`kiseri_postgres::PostgresDialect`, `kiseri_sqlite::SqliteDialect`); pakai dengan `default-features = false` untuk melewati driver, seperti yang ditunjukkan [Driver](/guide/drivers#compile-only-use-without-the-driver). Untuk menjalankan query, beri dialect sebuah driver: lihat [Menjalankan query](/guide/running-queries).

```rust {10}
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .inner_join("house as h", "h.id", "w.house_id")
    .select(["w.first_name", "h.name as house"])
    .and_where("h.name", "=", "Gryffindor")
    .order_by("w.first_name")
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

Hasilnya adalah SQL dan parameternya. Nama asrama dikirim sebagai parameter `$1` dan tidak pernah muncul di teks SQL:

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" where "h"."name" = $1 order by "w"."first_name"
[Text("Gryffindor")]
```

`compile()` mengembalikan `CompiledQuery`: field `sql` berisi teksnya, `parameters` berisi daftar nilai sesuai urutan placeholder, dan tree asal SQL itu disimpan di `query` untuk diperiksa.

Select tidak melakukan apa pun sampai kamu menjalankan atau mengompilasinya. Mulai v0.11.0, compiler memberi peringatan (`unused_must_use`) kalau kamu menyusun select lalu tidak memakainya. Kalau crate kamu menolak warning, peringatan itu menjadi error: panggil `execute()` atau `compile()`, atau tambahkan `let _ =` di depannya kalau memang sengaja dibuang. Builder insert, update, dan delete tidak memberi peringatan ini.

## Satu query, dua dialect {#one-query-two-dialects}

Query tree-nya sama untuk setiap dialect. Dialect yang menentukan gaya placeholder. Dengan `SqliteDialect::compile_only()`, chain yang sama menghasilkan `?` sebagai ganti `$1`:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;

let db = Kiseri::new(SqliteDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .inner_join("house as h", "h.id", "w.house_id")
    .select(["w.first_name", "h.name as house"])
    .and_where("h.name", "=", "Gryffindor")
    .order_by("w.first_name")
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" inner join "house" as "h" on "h"."id" = "w"."house_id" where "h"."name" = ? order by "w"."first_name"
[Text("Gryffindor")]
```

## Kenapa `and_where` {#why-and_where}

Method filter pada builder select, update, dan delete adalah `and_where`, bukan `where`:

- **`where` adalah keyword Rust.** Ia tidak bisa menjadi nama method, dan `where_` dengan garis bawah di belakang terbaca janggal.
- **Namanya menjelaskan apa yang dilakukan chaining.** Panggilan kedua digabung dengan `and`, jadi `.and_where("last_name", "=", "Potter").and_where("age", ">", 17)` menghasilkan `where "last_name" = $1 and "age" > $2`.
- **`having` tetap memakai namanya**, karena bukan keyword. Panggilannya digabung dengan `and` dengan cara yang sama.
- **Tidak ada `or_where`.** Untuk `or`, kelompokkan kondisi dalam closure dengan `and_where_expr` dan `eb.or`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select(["first_name"])
    .and_where_expr(|eb| eb.or([eb.cmp("year", "=", 4), eb.cmp("last_name", "=", "Diggory")]))
    .compile()?;
println!("{}", query.sql);
```

```text
select "first_name" from "wizard" where ("year" = $1 or "last_name" = $2)
```

SeaQuery memakai nama `and_where` yang sama. Kysely, yang menjadi acuan bentuk Kiseri, menamai method-nya `where`.

## Error muncul dari `compile()` {#errors-surface-from-compile}

Method builder tidak pernah gagal, jadi sebuah chain tetap berupa chain. Kesalahan pada input, seperti operator yang tidak ada, referensi yang tidak bisa di-parse, atau `select` tanpa kolom apa pun, disimpan dan dikembalikan oleh `compile()` sebagai `Error`. Kesalahan pertama yang menang:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let error = db
    .select_from("wizard")
    .select_all()
    .and_where("house_id", "~~", 1) // [!code error]
    .compile()
    .unwrap_err();
println!("{error}");
println!("{error:?}");

let error = db.select_from("wizard").compile().unwrap_err();
println!("{error}");
```

```text
invalid operator `~~`
InvalidOperator { operator: "~~" }
select from `wizard` has no selection
```

## Menjalankan query

Builder yang sama menjalankan query begitu dialect punya driver. `compile()` memberi SQL dan parameter, dan `execute()` mengirimnya ke database lalu mengembalikan row. [Menjalankan query](/guide/running-queries) membahas method execute, membaca row, `#[derive(FromRow)]`, dan stream. [Transaksi](/guide/transactions), [driver](/guide/drivers), [error](/guide/operations/errors), dan [pembatalan](/guide/operations/cancellation) punya halamannya sendiri.

## Halaman di bagian ini

| Halaman | Baca ini kalau |
| --- | --- |
| [Insert, update, delete, dan merge](/guide/query-builder/writes) | Kamu menulis row, menyelesaikan konflik dengan `on_conflict`, atau melakukan merge di Postgres |
| [Join](/guide/query-builder/joins) | Kamu menggabungkan tabel, memakai beberapa kondisi atau lateral join, atau update from dan delete using |
| [Select, subquery, dan set operation](/guide/query-builder/select) | Kamu memakai subquery, `distinct_on`, row lock, `union` beserta saudaranya, atau common table expression |
| [Expression, function, dan JSON](/guide/query-builder/expressions) | Kamu melakukan cast, membandingkan range, memanggil function atau aggregate, menulis `case`, atau membaca kolom JSON |
| [Raw SQL](/guide/query-builder/raw-sql) | Tidak ada yang cocok di builder dan kamu menulis sepotong SQL sendiri |
