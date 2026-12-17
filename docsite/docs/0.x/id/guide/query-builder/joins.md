---
title: Join
description: Gabungkan tabel dengan inner, left, right, full, cross, dan lateral join, beberapa kondisi per join, serta update from dan delete using.
---

# Join {#joins}

Semua method join pada [query builder](/guide/query-builder), beserta SQL hasil kompilasinya. Setiap snippet memakai `compile_only()`, jadi menampilkan SQL tanpa database.

## Join {#joins}

`inner_join`, `left_join`, `right_join`, dan `full_join` menerima sebuah tabel dan dua kolom untuk dibandingkan, sedangkan `cross_join` menerima sebuah tabel. Untuk lebih dari satu kondisi, `inner_join_on`, `left_join_on`, `right_join_on`, dan `full_join_on` menerima closure. `JoinBuilder`-nya punya `on(lhs, op, rhs)` untuk sebuah nilai, `on_ref(lhs, op, rhs)` untuk sebuah kolom, `on_expr(|eb| ..)` untuk ekspresi yang dibangun seperti `and_where_expr`, dan `on_true()`. Setiap panggilan digabung dengan panggilan sebelumnya memakai `and`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard as w")
    .left_join_on("house as h", |join| {
        join.on_ref("h.id", "=", "w.house_id")
            .on("h.name", "in", ["Gryffindor", "Hufflepuff"])
            .on_expr(|eb| eb.or([eb.cmp("w.year", ">=", 5), eb.cmp("w.last_name", "=", "Diggory")]))
    })
    .select(["w.first_name", "h.name as house"])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "w"."first_name", "h"."name" as "house" from "wizard" as "w" left join "house" as "h" on "h"."id" = "w"."house_id" and "h"."name" in ($1, $2) and ("w"."year" >= $3 or "w"."last_name" = $4)
[Text("Gryffindor"), Text("Hufflepuff"), I64(5), Text("Diggory")]
```

Closure yang tidak menambahkan kondisi apa pun adalah error yang dikembalikan `compile()`, sedangkan Kysely menulis join tanpa `on`. Tabel pada setiap method join bisa berupa subquery ber-alias, seperti pada [Subquery dan ekspresi ber-alias](/guide/query-builder/select#subqueries-and-aliased-expressions).

### Lateral join {#lateral-joins}

`inner_join_lateral` dan `left_join_lateral` menerima sebuah tabel dan closure yang sama, dan `cross_join_lateral` menerima sebuah tabel. Subquery yang digabungkan bisa membaca tabel sebelumnya, sehingga bisa mengambil row pertama dari setiap grup, sesuatu yang tidak bisa dilakukan join biasa. Lateral join yang tidak punya kondisi pencocokan memakai `on_true()`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("house as h")
    .inner_join_lateral(
        db.select_from("wizard")
            .select("first_name")
            .and_where_ref("wizard.house_id", "=", "h.id")
            .order_by("year")
            .limit(1)
            .as_("w"),
        |join| join.on_true(),
    )
    .select(["h.name as house", "w.first_name"])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "h"."name" as "house", "w"."first_name" from "house" as "h" inner join lateral (select "first_name" from "wizard" where "wizard"."house_id" = "h"."id" order by "year" limit $1) as "w" on true
[I64(1)]
```

SQLite tidak punya `lateral`, jadi `compile()` mengembalikan `Error::UnsupportedClause` di sana, bukan SQL yang akan ditolak SQLite.

### Update from dan delete using

`update_table(..).from(table)` membaca tabel lain di assignment dan filter, dan `delete_from(..).using(table)` melakukan hal yang sama untuk delete. Panggilan kedua menambahkan tabel lain, dan method join di atas bisa dipakai bersama keduanya. Join pada query tanpa `from` (atau, pada delete, tanpa `using`) adalah error dari `compile()`; urutan pemanggilan tidak berpengaruh:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let update = db
    .update_table("wizard")
    .from("house")
    .set_expr("last_name", |eb| eb.ref_("house.founder"))
    .and_where_ref("house.id", "=", "wizard.house_id")
    .and_where("wizard.first_name", "=", "Draco")
    .compile()?;
let delete = db
    .delete_from("wizard")
    .using("house")
    .and_where_ref("house.id", "=", "wizard.house_id")
    .and_where("house.name", "=", "Slytherin")
    .compile()?;
for query in [update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
update "wizard" set "last_name" = "house"."founder" from "house" where "house"."id" = "wizard"."house_id" and "wizard"."first_name" = $1
[Text("Draco")]
delete from "wizard" using "house" where "house"."id" = "wizard"."house_id" and "house"."name" = $1
[Text("Slytherin")]
```

SQLite menjalankan `update ... from`, termasuk dengan join, tetapi tidak punya `using` pada `delete`, jadi bentuk itu mengembalikan `Error::UnsupportedClause` di sana. Di SQLite, filter dengan subquery di `where` sebagai gantinya.
