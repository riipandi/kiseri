---
title: Raw SQL
description: Masukkan raw SQL ke query di balik nama yang menyatakan bahwa itu raw, dan bind atau quote semua yang datang dari luar.
---

# Raw SQL

Cara menulis raw SQL di [query builder](/guide/query-builder) tanpa membuka celah injection. Snippet pertama memakai `compile_only()`, jadi menampilkan SQL tanpa database; [Jalankan sebuah statement](#run-a-statement) butuh database.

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

## Jalankan sebuah statement {#run-a-statement}

Ekspresi raw juga statement yang bisa dijalankan. `execute(&db)` mengirimnya apa adanya dan mengembalikan row-nya, dan `execute_as::<T>(&db)` men-decode tiap row sebagai `T`. Statement yang tidak mengembalikan row, seperti `create view`, menghasilkan daftar kosong. `execute_result(&db)` mengembalikan seluruh `QueryResult`: row-nya, `num_affected_rows` untuk `insert`, `update`, atau `delete`, dan `insert_id` bila database melaporkannya (SQLite). Builder tidak punya view, jadi statement raw adalah cara kode Rust menjalankan DDL yang tidak mereka tulis:

```rust
use kiseri::{Kiseri, Row, sql};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
db.schema()
    .create_table("spell")
    .add_column_with("id", "integer", |column| column.primary_key())
    .add_column("name", "text")
    .add_column("incantation", "text")
    .execute()
    .await?;
db.insert_into("spell")
    .values([("name", "Patronus Charm".into()), ("incantation", "Expecto Patronum".into())])
    .execute()
    .await?;

sql::raw("create view long_incantation as select name from spell where length(incantation) > 12")
    .execute(&db)
    .await?;

let rows: Vec<Row> = sql::raw("select name from long_incantation").execute_as(&db).await?;
println!("{}", rows[0].get::<String>("name")?);

let result = sql::raw("update spell set name = 'Patronus' where length(incantation) > 12")
    .execute_result(&db)
    .await?;
println!("{:?}", result.num_affected_rows);
```

```text
Patronus Charm
Some(1)
```

`db` adalah `Kiseri`, transaksi, koneksi, atau `&QueryCreator` yang diterima [migration Rust](/guide/migrations/rust#raw-ddl). Di dalam transaksi, statement berjalan di koneksinya dan ikut di-rollback, dan plugin milik `db` menulis ulang statement itu seperti pada builder.

Dua batas yang perlu diketahui. Satu panggilan menjalankan satu statement: statement kedua setelah titik koma ditolak. Teksnya tidak diperiksa dan tidak di-escape, jadi statement adalah string literal atau teks yang kamu bungkus dengan `AssertSqlSafe`, dan nilai dari pengguna tidak pernah masuk ke dalamnya: taruh di antara potongan dengan `sql::join([sql::raw("select"), sql::val(id)], sql::raw(" "))`, yang meng-bind-nya. Untuk DDL, angkanya tidak bermakna: SQLite mengulang angka statement sebelumnya. Lihat [Batasan](/guide/limitations#query-builder).

## Explain query dan tambahkan SQL di akhir {#explain-and-modify-end}

`explain(format, options)` menaruh `explain` sebelum select, insert, update, atau delete. Hasilnya builder yang sama, jadi `compile()` menampilkan SQL-nya dan `execute()` mengembalikan row dari plan. `format` adalah `Option<ExplainFormat>` (`Text`, `Xml`, `Json`, `Yaml`, `Traditional`, atau `Tree`), dan `options` adalah `Option<Expression>` yang ditulis apa adanya, biasanya `sql::raw("analyze")`. Tiap database hanya membaca sebagian format dan menolak sisanya saat statement dijalankan: Postgres menerima `Text`, `Xml`, `Json`, dan `Yaml`, MySQL menerima `Traditional`, `Json`, dan `Tree`, dan MariaDB menerima `Traditional` dan `Json`. Postgres menulis options dalam tanda kurung dan MySQL menulisnya polos, dan compiler memilih bentuknya. SQLite tidak punya format, jadi menolaknya dengan `UnsupportedClause`, dan options-nya ditulis polos, seperti `explain query plan`. Option seperti `analyze` menjalankan statement-nya, jadi pada insert, update, atau delete data ikut berubah.

`modify_end(expression)` menambahkan SQL setelah statement, apa adanya, pada keempat builder yang sama. Gunanya untuk klausa yang tidak punya method di builder, jadi aturannya sama dengan `sql::raw`: string literal, atau teks `AssertSqlSafe` yang kamu jamin sendiri.

```rust
use kiseri::{ExplainFormat, Kiseri, sql};
use kiseri_mysql::MysqlDialect;
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let postgres = Kiseri::new(PostgresDialect::compile_only());
let query = postgres
    .select_from("wizard")
    .select_all()
    .and_where("house_id", "=", 1)
    .explain(Some(ExplainFormat::Json), Some(sql::raw("analyze")))
    .compile()?;
println!("{}", query.sql);

let mysql = Kiseri::new(MysqlDialect::compile_only());
let query = mysql
    .select_from("wizard")
    .select_all()
    .and_where("house_id", "=", 1)
    .explain(Some(ExplainFormat::Tree), Some(sql::raw("analyze")))
    .compile()?;
println!("{}", query.sql);

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
sql::raw("create table wizard (id integer primary key, first_name text not null)")
    .execute(&db)
    .await?;
let plan = db
    .select_from("wizard")
    .select("first_name")
    .and_where("id", "=", 1)
    .explain(None, Some(sql::raw("query plan")))
    .execute()
    .await?;
println!("{}", plan[0].get::<String>("detail")?);

let query = postgres
    .select_from("wizard")
    .select("first_name")
    .and_where("house_id", "=", 1)
    .modify_end(sql::raw("for update"))
    .compile()?;
println!("{}", query.sql);
```

```text
explain (analyze, format json) select * from "wizard" where "house_id" = $1
explain analyze format=tree select * from `wizard` where `house_id` = ?
SEARCH wizard USING INTEGER PRIMARY KEY (rowid=?)
select "first_name" from "wizard" where "house_id" = $1 for update
```

Hasil `explain` hanya ditulis kalau query adalah statement yang kamu jalankan, bukan subquery. Panggilan `explain` kedua menggantikan yang pertama. Teks `modify_end` tidak diperiksa, jadi kata kunci yang tidak dimiliki database, seperti `for update` di SQLite, gagal saat statement dijalankan. Di dalam subquery, teksnya tetap di dalam tanda kurung. `merge_into` tidak punya kedua method ini.
