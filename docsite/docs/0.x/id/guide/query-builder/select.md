---
title: Select, subquery, dan set operation
description: Subquery dan ekspresi ber-alias, distinct on dan row lock, union beserta set operation lainnya, dan common table expression.
---

# Select, subquery, dan set operation

Bagian select di luar kolom dan filter pada [query builder](/guide/query-builder): subquery, `distinct_on` dan row lock, set operation, dan common table expression. Setiap snippet memakai `compile_only()`, jadi menampilkan SQL tanpa database.

## Subquery dan ekspresi ber-alias {#subqueries-and-aliased-expressions}

`as_` memberi alias pada subquery, raw SQL, atau ekspresi lain. Hasilnya dipakai di tempat kolom atau tabel. `select_expr` menerima closure yang mengembalikan ekspresi ber-alias untuk daftar select, dan closure itu menerima expression builder, sehingga `eb.select_from` memulai sebuah subquery. Pilihan kolom mengikuti urutan panggilan, jadi `select` dan `select_expr` bisa dicampur bebas:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .select("w.first_name")
    .select_expr(|eb| {
        [eb.select_from("spell as s")
            .select("s.name")
            .and_where_ref("s.wizard_id", "=", "w.id")
            .limit(1)
            .as_("first_spell")]
    })
    .and_where("w.first_name", "=", "Hermione")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", (select "s"."name" from "spell" as "s" where "s"."wizard_id" = "w"."id" limit $1) as "first_spell" from "wizard" as "w" where "w"."first_name" = $2
[I64(1), Text("Hermione")]
```

Subquery ber-alias juga bisa menjadi tabel. `select_from` dan setiap method join menerimanya di tempat nama tabel:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from(
        db.select_from("spell")
            .select(["wizard_id", "name"])
            .and_where("name", "like", "Expe%")
            .as_("s"),
    )
    .inner_join(db.select_from("wizard").select(["id", "first_name"]).as_("w"), "w.id", "s.wizard_id")
    .select(["w.first_name", "s.name as spell"])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", "s"."name" as "spell" from (select "wizard_id", "name" from "spell" where "name" like $1) as "s" inner join (select "id", "first_name" from "wizard") as "w" on "w"."id" = "s"."wizard_id"
[Text("Expe%")]
```

Alias di-quote sebagai identifier, jadi tidak bisa membawa SQL, dan alias kosong adalah error yang dikembalikan `compile()`. Query tanpa klausa `from` dimulai dengan `select_no_from`, yang menerima closure yang sama seperti `select_expr`.

## Distinct on dan row lock {#distinct-on-and-row-locks}

`distinct_on` mempertahankan row pertama dari setiap grup, sesuai cara Postgres membaca `order by`. Row lock `for_update`, `for_share`, `for_no_key_update`, dan `for_key_share` mengunci row yang dikembalikan sebuah select, dan `skip_locked` atau `no_wait` menentukan apa yang dilakukan terhadap row yang terkunci. Kekuatan lock ditulis sebelum `nowait` atau `skip locked`, apa pun urutan pemanggilannya. Daftar `of table` belum dibuat: lock mencakup setiap tabel dalam query. SQLite tidak punya kedua fitur ini, jadi compiler-nya menolaknya dengan `UnsupportedClause`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let first = db
    .select_from("wizard")
    .select(["house_id", "first_name"])
    .distinct_on(["house_id"])
    .order_by("house_id")
    .order_by("year")
    .compile()?;
let locked = db
    .select_from("spell")
    .select("name")
    .and_where("id", "=", 1)
    .for_update()
    .skip_locked()
    .compile()?;
println!("{}", first.sql);
println!("{}", locked.sql);
```

```text
select distinct on ("house_id") "house_id", "first_name" from "wizard" order by "house_id", "year"
select "name" from "spell" where "id" = $1 for update skip locked
```

## Set operation {#set-operations}

`union`, `union_all`, `intersect`, `intersect_all`, `except`, dan `except_all` menggabungkan sebuah select dengan query lain. Semuanya ditulis setelah klausa `having`, sehingga `order_by`, `limit`, atau `offset` yang menyusul berlaku untuk hasil gabungan, bukan untuk query pertama:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("first_name as name")
    .union(db.select_from("house").select("name"))
    .except(db.select_from("spell").select("name"))
    .order_by("name")
    .limit(5)
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "first_name" as "name" from "wizard" union select "name" from "house" except select "name" from "spell" order by "name" limit $1
[I64(5)]
```

Operand-nya adalah sebuah query. Sekali panggil menerima satu query, array atau `Vec` berisi beberapa query (satu operation untuk masing-masing), atau closure yang menerima `ExpressionBuilder` dan mengembalikan salah satunya. Query yang punya `order by` dan `limit` sendiri butuh tanda kurung di sekelilingnya, dan `eb.parens` menuliskannya. Parameter closure butuh tipenya, seperti pada snippet kedua:

```rust
use kiseri::{ExpressionBuilder, Kiseri};
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("house")
    .select("name")
    .union(|eb: &ExpressionBuilder| {
        eb.parens(eb.select_from("spell").select("name").order_by("name").limit(2))
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "name" from "house" union (select "name" from "spell" order by "name" limit $1)
[I64(2)]
```

SQLite tidak punya `intersect all` atau `except all`, dan tidak menerima operand dalam kurung, jadi `compile()` mengembalikan `Error::UnsupportedClause` untuk keduanya di sana, bukan mengirim SQL yang akan ditolak database.

## Common table expression {#common-table-expressions}

`with` pada `db` (atau `trx`) menambahkan common table expression dan mengembalikan creator yang membawa klausanya, sehingga `select_from`, `select_no_from`, `insert_into`, `update_table`, dan `delete_from` yang menyusul dimulai bersamanya. Namanya adalah nama tabel, dan bisa membawa kolomnya dalam tanda kurung. Query-nya adalah sebuah select. Panggil `with` lagi untuk ekspresi berikutnya, yang bisa membaca ekspresi sebelumnya. `with_materialized` dan `with_not_materialized` menulis `as materialized` dan `as not materialized`; kedua database menerimanya (SQLite sejak versi 3.35):

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .with(
        "gryffindors",
        db.select_from("wizard")
            .select(["id", "first_name"])
            .and_where("house_id", "=", 1),
    )
    .with_materialized(
        "seniors(id)",
        db.select_from("wizard").select("id").and_where("year", ">", 4),
    )
    .select_from("gryffindors")
    .inner_join("seniors", "seniors.id", "gryffindors.id")
    .select("gryffindors.first_name")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
with "gryffindors" as (select "id", "first_name" from "wizard" where "house_id" = $1), "seniors"("id") as materialized (select "id" from "wizard" where "year" > $2) select "gryffindors"."first_name" from "gryffindors" inner join "seniors" on "seniors"."id" = "gryffindors"."id"
[I64(1), I64(4)]
```

`with_recursive` membuat query bisa membaca tabel yang didefinisikannya. Setiap panggilan `with_recursive` menulis `with recursive` untuk seluruh klausa, berbeda dari Kysely, tempat hanya panggilan pertama yang menentukan:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .with_recursive(
        "counting(n)",
        db.select_no_from(|eb| [eb.lit(1).as_("n")]).union_all(
            db.select_from("counting")
                .select_expr(|eb| [eb.cmp("n", "+", 1).as_("n")])
                .and_where("n", "<", 5),
        ),
    )
    .select_from("counting")
    .select("n")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
with recursive "counting"("n") as (select 1 as "n" union all select "n" + $1 as "n" from "counting" where "n" < $2) select "n" from "counting"
[I64(1), I64(5)]
```

Nama di-quote sebagai identifier, tidak pernah ditulis sebagai SQL. Nama yang salah bentuk (nama kosong, daftar kolom yang tidak ditutup, kolom kosong) adalah error `InvalidReference` dari `compile()`. Common table expression berisi sebuah select; insert, update, atau delete di dalamnya belum dibuat.
