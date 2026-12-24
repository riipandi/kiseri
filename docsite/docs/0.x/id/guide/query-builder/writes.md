---
title: Insert, update, delete, dan merge
description: Tulis row dengan insert, update, dan delete, selesaikan konflik dengan on_conflict, lakukan merge di Postgres, dan pakai method tulis MySQL, beserta SQL yang dihasilkan masing-masing.
---

# Insert, update, delete, dan merge

Statement write pada [query builder](/guide/query-builder): `insert_into`, `update_table`, `delete_from`, `on_conflict`, dan `merge_into`, serta method tulis yang hanya dijalankan MySQL. SQL Server juga tidak punya `returning` dan `on conflict`: ia menulis `returning` sebagai `output` dan menolak bentuk upsert (lihat [SQL Server](/guide/drivers/official/mssql#output)). ClickHouse tidak punya keduanya, dan menulis update sebagai `alter table .. update` (lihat [ClickHouse](/guide/drivers/official/clickhouse#mutations)). Setiap snippet memakai `compile_only()`, jadi menampilkan SQL tanpa database.

## Insert, update, dan delete

`insert_into`, `update_table`, dan `delete_from` memulai statement lainnya. Setiap nilai di-bind:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let insert = db
    .insert_into("wizard")
    .values([("first_name", "Hermione".into()), ("last_name", "Granger".into())])
    .returning("id")
    .compile()?;

let update = db
    .update_table("wizard")
    .set("house_id", 1)
    .and_where("last_name", "=", "Potter")
    .compile()?;

let delete = db.delete_from("spell").and_where("wizard_id", "=", 7).compile()?;

for query in [insert, update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
insert into "wizard" ("first_name", "last_name") values ($1, $2) returning "id"
[Text("Hermione"), Text("Granger")]
update "wizard" set "house_id" = $1 where "last_name" = $2
[I64(1), Text("Potter")]
delete from "spell" where "wizard_id" = $1
[I64(7)]
```

Query select juga menerima `select_all`, `distinct`, `group_by`, `having`, `limit`, dan `offset`, serta [join](/guide/query-builder/joins).

Untuk menyisipkan row hasil sebuah query, sebutkan kolomnya dan berikan sebuah select ke `expression`. Ia menggantikan `values`, dan `values` menggantikannya. Memilih nilai yang bukan kolom dilakukan lewat `select_expr` dengan `eb.val(..)`; [common table expression](/guide/query-builder/select#common-table-expressions) juga bisa menjadi sumbernya:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .with(
        "gryffindors",
        db.select_from("wizard").select("first_name").and_where("house_id", "=", 1),
    )
    .insert_into("alumnus")
    .columns("first_name")
    .expression(db.select_from("gryffindors").select("first_name"))
    .returning("id")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
with "gryffindors" as (select "first_name" from "wizard" where "house_id" = $1) insert into "alumnus" ("first_name") select "first_name" from "gryffindors" returning "id"
[I64(1)]
```

## Upsert {#upserts}

`on_conflict` menerima closure atas sebuah `OnConflictBuilder`. Pilih target dengan `column`, `columns`, `constraint`, atau `expression`, lalu satu aksi: `do_nothing()`, atau `do_update_set()` dengan `set` dan `set_expr` untuk assignment-nya. `eb.ref_("excluded.founder")` membaca row yang tidak jadi disisipkan. `and_where` sebelum aksi memfilter index target konflik; setelah `set`, ia memfilter update-nya:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .insert_into("house")
    .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
    .on_conflict(|oc| {
        oc.column("name")
            .do_update_set()
            .set_expr("founder", |eb| eb.ref_("excluded.founder"))
            .and_where("house.founder", "!=", "Godric Gryffindor")
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
insert into "house" ("name", "founder") values ($1, $2) on conflict ("name") do update set "founder" = "excluded"."founder" where "house"."founder" != $3
[Text("Gryffindor"), Text("Godric Gryffindor"), Text("Godric Gryffindor")]
```

Bentuk yang tidak bisa dijalankan database adalah error `InvalidOnConflict` dari `compile()`: dua jenis target, tanpa aksi, kedua aksi sekaligus, atau `do_update_set` tanpa assignment. `constraint("house_name_key")` menulis `on conflict on constraint "house_name_key"`, yang dijalankan Postgres dan ditolak SQLite dengan `UnsupportedClause`. Di SQLite, `insert .. select .. from ..` yang diikuti `on conflict` butuh `where true` setelah query-nya, karena SQLite membaca `on` sebagai bagian dari sebuah join.

SQLite juga punya aksi insert sendiri. `or_abort`, `or_fail`, `or_ignore`, `or_replace`, dan `or_rollback` pada sebuah insert menulis `insert or ignore into ...`, dan `replace_into` pada `db` menulis `replace into`. Postgres menolaknya dengan `UnsupportedClause`. DuckDB menjalankan `or_ignore` dan `or_replace` dan menolak `or_abort`, `or_fail`, dan `or_rollback`, dan ia menolak `replace_into` juga:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;

let db = Kiseri::new(SqliteDialect::compile_only());

let ignore = db
    .insert_into("house")
    .values([("name", "Hufflepuff".into())])
    .or_ignore()
    .compile()?;
let replace = db
    .replace_into("house")
    .values([("id", 1.into()), ("name", "Gryffindor".into())])
    .compile()?;
println!("{}", ignore.sql);
println!("{}", replace.sql);
```

```text
insert or ignore into "house" ("name") values (?)
replace into "house" ("id", "name") values (?, ?)
```

## Penulisan di MySQL {#mysql-writes}

MySQL tidak punya `returning` maupun `on conflict`, dan punya method tulis sendiri. `ignore` pada insert menulis `insert ignore into`, yang melewati row yang melanggar unique key. Ini terpisah dari `or_ignore`, bentuk SQLite yang ditolak MySQL. `on_duplicate_key_update(column, value)` mengubah row yang sudah ada sebagai ganti insert, dan `on_duplicate_key_update_expr(column, |eb| ..)` menerima ekspresi. Setiap panggilan menambah satu assignment, seperti `set` pada update. `order_by` dan `limit` pada update atau delete menentukan row mana yang berubah, dan `limit` di-bind sebagai parameter. Snippet ini dikompilasi untuk MySQL dengan dialect `compile_only()` dan tidak menjalankan apa pun:

```rust
use kiseri::Kiseri;
use kiseri_mysql::MysqlDialect;

let db = Kiseri::new(MysqlDialect::compile_only());

let ignore = db
    .insert_into("house")
    .ignore()
    .values([("name", "Hufflepuff".into()), ("founder", "Helga Hufflepuff".into())])
    .compile()?;

let upsert = db
    .insert_into("house")
    .values([("name", "Gryffindor".into()), ("founder", "Godric Gryffindor".into())])
    .on_duplicate_key_update("founder", "Godric Gryffindor")
    .on_duplicate_key_update_expr("updated_at", |eb| eb.fn_().call("now", ()))
    .compile()?;

let update = db
    .update_table("wizard")
    .set("house_id", 1)
    .and_where("last_name", "=", "Weasley")
    .order_by("first_name")
    .limit(2)
    .compile()?;

let delete = db.delete_from("owl").order_by("id").limit(1).compile()?;

for query in [ignore, upsert, update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
insert ignore into `house` (`name`, `founder`) values (?, ?)
[Text("Hufflepuff"), Text("Helga Hufflepuff")]
insert into `house` (`name`, `founder`) values (?, ?) on duplicate key update `founder` = ?, `updated_at` = now()
[Text("Gryffindor"), Text("Godric Gryffindor"), Text("Godric Gryffindor")]
update `wizard` set `house_id` = ? where `last_name` = ? order by `first_name` limit ?
[I64(1), Text("Weasley"), I64(2)]
delete from `owl` order by `id` limit ?
[I64(1)]
```

SQLite, Postgres, dan DuckDB menolak `ignore`, `on_duplicate_key_update`, serta `order_by` dan `limit` pada update atau delete dengan `UnsupportedClause`: library SQLite yang disertakan juga menolaknya, dan Postgres memakai `on_conflict`. `returning` ditolak di MySQL karena alasan yang sama, jadi baca `insert_id` dari hasilnya, yaitu id pertama dari insert multi-row. MariaDB menjalankan `returning` pada insert dan delete, dan menolaknya pada update. Lihat [driver MySQL](/guide/drivers/official/mysql#limits) untuk daftar lengkap yang ditolak MySQL, dan [driver MariaDB](/guide/drivers/official/mariadb#runs) untuk yang dijalankan MariaDB.

### Beberapa tabel dalam satu statement {#multi-table}

`update_table` dan `delete_from` menerima array atau `Vec` berisi tabel kalau kamu menyebut lebih dari satu. Update lalu menyebut semuanya sebelum `set`, dan `where` yang menghubungkan tabel-tabel itu. Delete menyebut tabel tempat row dihapus setelah `from`, dan `using` menyebut tabel asal row, yang di-join seperti biasa. Keduanya bentuk MySQL dan MariaDB. Daftar itu berisi nama tabel dengan alias opsional, bukan subquery:

```rust
use kiseri::Kiseri;
use kiseri_mysql::MysqlDialect;

let db = Kiseri::new(MysqlDialect::compile_only());

let update = db
    .update_table(["wizard", "house"])
    .set("wizard.year", 7)
    .set("house.founder", "Godric Gryffindor")
    .and_where_ref("wizard.house_id", "=", "house.id")
    .and_where("house.name", "=", "Gryffindor")
    .compile()?;

let delete = db
    .delete_from(["wizard", "house"])
    .using("wizard")
    .inner_join("house", "house.id", "wizard.house_id")
    .and_where("house.name", "=", "Slytherin")
    .compile()?;

for query in [update, delete] {
    println!("{}", query.sql);
    println!("{:?}", query.parameters);
}
```

```text
update `wizard`, `house` set `wizard`.`year` = ?, `house`.`founder` = ? where `wizard`.`house_id` = `house`.`id` and `house`.`name` = ?
[I64(7), Text("Godric Gryffindor"), Text("Gryffindor")]
delete from `wizard`, `house` using `wizard` inner join `house` on `house`.`id` = `wizard`.`house_id` where `house`.`name` = ?
[Text("Slytherin")]
```

Postgres, SQLite, dan DuckDB menolak keduanya dengan `UnsupportedClause`. MySQL sendiri menolak `order_by`, `limit`, dan `returning` pada bentuk ini, dan errornya datang dari server.

## Merge into {#merge-into}

`merge_into(table)` membandingkan tabel target dengan sebuah sumber dan bertindak atas setiap row sesuai cara row itu cocok. `using` menyebut sumber dan kondisi `on` (`using_on` menerima closure untuk lebih dari satu kondisi). Setiap `when_matched`, `when_not_matched`, atau `when_not_matched_by_source` memulai sebuah cabang, dan method `then_*` yang menyusul mengakhirinya, sehingga sebuah cabang selalu punya aksi. Cabang tanpa aksi tidak ada di tipe-tipenya, dan merge tanpa cabang sama sekali adalah error `InvalidMerge` dari `compile()`.

`then_delete` dan `then_do_nothing` tidak menerima argumen. `then_update_set` dan `then_insert_values` menerima closure yang menambahkan `set(column, value)` atau `set_expr(column, |eb| ..)`. Kolom di sini adalah nama polos, karena Postgres menolak `"owl"."name"` di sisi kiri `set`. Setiap method `when_*` punya bentuk `_and`, `_and_ref`, dan `_and_expr` yang menambahkan kondisi, seperti `and_where`. `returning` dan `returning_expr` membaca row yang diubah merge, dan `execute_result` mengembalikan `MergeResult` dengan `num_changed_rows`.

Postgres dan SQL Server punya `merge`, jadi compiler SQLite mengembalikan `UnsupportedClause`. SQL Server mengakhiri statement dengan `;` yang dibutuhkan T-SQL dan menulis `returning` sebagai `output inserted.<column>`, jadi row yang dihapus merge terbaca sebagai NULL. Kiseri mendukung Postgres 17 dan yang lebih baru, dan setiap fitur `merge_into` berjalan di semuanya. Server di bawah 17 tidak didukung: builder menulis SQL yang sama, dan server lama menolak apa yang tidak dikenalnya (`when_not_matched_by_source`, `returning`, `merge_action()`) saat query dijalankan:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .merge_into("owl")
    .using_on("wizard", |on| {
        on.on_ref("owl.wizard_id", "=", "wizard.id")
            .on("wizard.house_id", "=", 1)
    })
    .when_matched_and("owl.species", "=", "barn owl")
    .then_delete()
    .when_matched()
    .then_update_set(|set| set.set_expr("name", |eb| eb.ref_("wizard.first_name")))
    .when_not_matched()
    .then_insert_values(|set| {
        set.set("species", "snowy owl")
            .set_expr("name", |eb| eb.ref_("wizard.first_name"))
            .set_expr("wizard_id", |eb| eb.ref_("wizard.id"))
    })
    .returning("owl.name")
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
merge into "owl" using "wizard" on "owl"."wizard_id" = "wizard"."id" and "wizard"."house_id" = $1 when matched and "owl"."species" = $2 then delete when matched then update set "name" = "wizard"."first_name" when not matched then insert ("species", "name", "wizard_id") values ($3, "wizard"."first_name", "wizard"."id") returning "owl"."name"
[I64(1), Text("barn owl"), Text("snowy owl")]
```

`returning_expr` menerima ekspresi ber-alias, seperti `select_expr`, dan builder insert, update, serta delete juga memilikinya:

```rust
let query = db
    .merge_into("owl")
    .using("wizard", "owl.wizard_id", "wizard.id")
    .when_not_matched_by_source()
    .then_delete()
    .returning_expr(|eb| [eb.fn_().call("merge_action", ()).as_("action")])
    .returning("owl.name")
    .compile()?;
println!("{}", query.sql);
```

```text
merge into "owl" using "wizard" on "owl"."wizard_id" = "wizard"."id" when not matched by source then delete returning merge_action() as "action", "owl"."name"
```

Builder ini tidak punya `then_update` atau `then_insert` yang menerima builder update atau insert, tidak punya `modifyEnd`, dan tidak punya klausa SQL Server (`top`, `output .. into`): `returning` menulis `output` untukmu.
