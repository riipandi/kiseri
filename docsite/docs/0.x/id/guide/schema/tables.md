---
title: Tabel
description: Buat, ubah, dan hapus tabel, pilih tipe data dan nilai default, lihat SQL hasil kompilasi setiap builder, dan jalankan DDL dalam transaksi.
---

# Tabel

Snippet memakai `db` dari [ikhtisar](/guide/schema), database SQLite in-memory, dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

## Membuat tabel

`create_table` menerima nama tabel. Setiap kolom ditulis `add_column(name, data_type)`, atau `add_column_with(name, data_type, |col| ...)` ketika butuh opsi seperti `primary_key`, `not_null`, `unique`, atau `references`. Closure menerima column builder dan mengembalikannya.

```rust
use kiseri::operation_node::OnModifyForeignAction;

db.schema()
    .create_table("house")
    .add_column_with("id", "integer", |col| col.primary_key())
    .add_column_with("name", "text", |col| col.not_null().unique())
    .execute()
    .await?;

db.schema()
    .create_table("wizard")
    .if_not_exists()
    .add_column_with("id", "integer", |col| col.primary_key())
    .add_column_with("first_name", "text", |col| col.not_null())
    .add_column_with("last_name", "text", |col| col.not_null())
    .add_column_with("house_id", "integer", |col| {
        col.references("house.id").on_delete(OnModifyForeignAction::SetNull)
    })
    .add_column_with("wand", "text", |col| col.default_to("Holly and phoenix feather"))
    .execute()
    .await?;
```

`references` menerima `table.column`. `on_delete` dan `on_update` menerima `OnModifyForeignAction` (`Cascade`, `NoAction`, `Restrict`, `SetDefault`, `SetNull`) dan hanya masuk akal setelah `references`. Tanpa itu, `compile()` mengembalikan `Error::InvalidColumnDefinition`. DuckDB hanya menjalankan `Restrict` dan `NoAction`: tiga lainnya mengembalikan `Error::UnsupportedClause`.

Constraint tingkat tabel adalah `add_primary_key_constraint`, `add_unique_constraint`, `add_check_constraint`, dan `add_foreign_key_constraint`. Masing-masing menerima nama constraint lebih dulu. Constraint primary key, unique, dan foreign key punya varian `_with` yang menerima closure untuk opsi seperti `deferrable`; `add_check_constraint` menerima nama dan sebuah ekspresi, seperti `sql::raw("year > 0")`. Column builder juga punya `generated_always_as`, `generated_always_as_identity`, `generated_by_default_as_identity`, `stored`, `check`, dan `auto_increment`. `create_table` sendiri menerima `temporary`, `on_commit`, dan `as_`, yang membuat tabel dari sebuah `select`.

## Melihat SQL-nya

`compile()` mengembalikan SQL tanpa menjalankannya, sehingga kamu bisa melihat apa yang dibuat sebuah builder. Postgres dan SQLite berbeda dalam hal kecil, dan dialect `compile_only()` menampilkan keduanya. Contoh ini mencetak bentuk Postgres:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;
use kiseri::sql;

let pg = Kiseri::new(PostgresDialect::compile_only());

let query = pg
    .schema()
    .create_table("spell")
    .add_column_with("id", "bigserial", |col| col.primary_key())
    .add_column_with("name", "varchar(255)", |col| col.not_null())
    .add_column_with("wizard_id", "integer", |col| col.references("wizard.id"))
    .add_column_with("learned_at", "timestamptz", |col| {
        col.default_to(sql::raw("now()")).not_null()
    })
    .add_unique_constraint("spell_name_wizard_unique", ["name", "wizard_id"])
    .compile()?;

println!("{}", query.sql);
```

```text
create table "spell" ("id" bigserial primary key, "name" varchar(255) not null, "wizard_id" integer references "wizard" ("id"), "learned_at" timestamptz default now() not null, constraint "spell_name_wizard_unique" unique ("name", "wizard_id"))
```

Identifier selalu di-quote. Daftar parameter statement schema selalu kosong, karena database tidak meng-bind parameter di DDL. Nilai masuk ke teks SQL, yang penting untuk [nilai default](#defaults). `check`, `generated_always_as`, `add_check_constraint`, `modify_front`, dan `modify_end` menulis nilainya dengan cara yang sama. Daftar nilai di clause itu adalah `Error::InvalidImmediateValue`.

## Tipe data

Tipe data adalah teks dari daftar tetap: `integer`, `int2`, `int4`, `int8`, `smallint`, `bigint`, `real`, `double precision`, `float4`, `float8`, `decimal`, `numeric`, `boolean`, `text`, `varchar`, `char`, `binary`, `varbinary`, `bytea`, `blob`, `date`, `time`, `timetz`, `timestamp`, `timestamptz`, `datetime`, `datetime2`, `serial`, `bigserial`, `uuid`, `json`, `jsonb`, dan tipe range Postgres `int4range`, `int8range`, `numrange`, `tsrange`, `tstzrange`, dan `daterange`, masing-masing dengan tipe multirange yang sepadan (`int4multirange` dan seterusnya). `varchar`, `char`, `binary`, `varbinary`, `time`, `timetz`, `timestamp`, `timestamptz`, `datetime`, dan `datetime2` menerima ukuran, seperti `varchar(255)`, dan `decimal` serta `numeric` menerima `(precision, scale)`, seperti `numeric(10, 2)`.

Tipe bawaan MySQL, seperti `tinyint`, `mediumint`, `longtext`, dan `enum`, juga tidak ada di daftar, begitu pula tipe yang teksnya memuat `unsigned`: untuk integer unsigned, pertahankan tipe dasarnya dan panggil `unsigned()` pada kolom ([Kolom MySQL](#mysql-columns)). Teks lain tidak ditulis ke SQL. `compile()` mengembalikan `Error::InvalidDataType`, yang menangkap typo sebelum database melakukannya:

```rust
let error = db
    .schema()
    .create_table("owl")
    .add_column("id", "intger")
    .compile()
    .unwrap_err();
println!("{error}");
```

```text
invalid data type `intger`
```

Tipe yang tidak ada di daftar dimasukkan sebagai ekspresi, yang berarti kamu menyatakan bahwa teksnya aman:

```rust
use kiseri::sql;

let query = pg
    .schema()
    .create_table("owl")
    .add_column("flight", sql::raw("int4range"))
    .compile()?;

println!("{}", query.sql);
```

```text
create table "owl" ("flight" int4range)
```

## Nilai default {#defaults}

`default_to` menulis nilai ke SQL, karena klausa `default` tidak bisa menerima parameter. Angka dan boolean ditulis apa adanya. Teks di-quote dan di-escape sesuai dialect: SQLite menggandakan `'`, Postgres menulis string `E'...'` dengan `\` dan `'` digandakan, yang benar apa pun nilai `standard_conforming_strings`, dan MySQL menggandakan `\` dan `'`, yang benar karena driver mengeluarkan `NO_BACKSLASH_ESCAPES` dari `sql_mode` session. MySQL menerima default literal pada kolom `varchar` dan `char`, dan menolaknya pada `text` dan `blob`.

```text
-- SQLite
create table "wizard" ("wand" text default 'Holly and phoenix feather')

-- Postgres
create table "wizard" ("wand" text default E'Holly and phoenix feather')
```

Byte dan float yang bukan bilangan terbatas tidak diterima: `compile()` mengembalikan `Error::InvalidImmediateValue`. Default yang memanggil function, seperti `now()`, adalah ekspresi: `default_to(sql::raw("now()"))`.

## Mengubah tabel

`alter_table` menerima nama tabel, dan setiap method menambahkan satu perubahan. `add_column`, `rename_column`, `drop_column`, dan `rename_to` berjalan di kedua database:

```rust
db.schema().alter_table("wizard").add_column("owl", "text").execute().await?;
db.schema().alter_table("wizard").rename_column("owl", "pet").execute().await?;
db.schema().alter_table("wizard").drop_column("pet").execute().await?;
db.schema().alter_table("wizard").rename_to("student").execute().await?;
```

Postgres menjalankan lebih banyak bentuk `alter table` daripada SQLite. Kedua contoh ini dikompilasi untuk kedua dialect, tetapi SQLite menolaknya saat dijalankan, karena tidak punya `alter column` dan tidak bisa menambahkan constraint ke tabel yang sudah ada. Snippet ini dikompilasi untuk Postgres:

```rust
use kiseri::operation_node::OnModifyForeignAction;

let query = pg
    .schema()
    .alter_table("wizard")
    .alter_column("last_name", |col| col.set_data_type("varchar(40)"))
    .compile()?;
println!("{}", query.sql);

let query = pg
    .schema()
    .alter_table("wizard")
    .add_foreign_key_constraint("wizard_house_fk", ["house_id"], "house", ["id"])
    .on_delete(OnModifyForeignAction::Cascade)
    .compile()?;
println!("{}", query.sql);
```

```text
alter table "wizard" alter column "last_name" type varchar(40)
alter table "wizard" add constraint "wizard_house_fk" foreign key ("house_id") references "house" ("id") on delete cascade
```

`alter_column` menerima closure dengan `set_data_type`, `set_default`, `drop_default`, `set_not_null`, dan `drop_not_null`. Method constraint-nya adalah `add_unique_constraint`, `add_check_constraint`, `add_primary_key_constraint`, `add_foreign_key_constraint`, `drop_constraint`, dan `rename_constraint`. Merantai dua panggilan `add_column` menulis satu statement dengan dua klausa, yang diterima Postgres dan ditolak SQLite, jadi di SQLite jalankan satu perubahan per statement.

## Kolom MySQL {#mysql-columns}

MySQL mengubah kolom dengan `modify_column`, yang mendefinisikan ulang kolomnya, sementara Postgres dan SQLite memakai `alter_column`. Kolom hanya mempertahankan opsi yang kamu berikan: opsi yang kamu lewatkan hilang dari kolom, jadi tulis `not_null` lagi kalau harus tetap ada. `modify_column(name, type)` tidak punya opsi, dan `modify_column_with(name, type, build)` menerima closure, seperti `add_column_with`. `unsigned()` menambahkan `unsigned` setelah type, dan `auto_increment()` menandai key. Snippet ini dikompilasi untuk MySQL dengan dialect `compile_only()` dan tidak menjalankan apa pun:

```rust
use kiseri::Kiseri;
use kiseri_mysql::MysqlDialect;

let my = Kiseri::new(MysqlDialect::compile_only());

let create = my
    .schema()
    .create_table("spell")
    .add_column_with("id", "bigint", |col| col.unsigned().not_null().primary_key().auto_increment())
    .compile()?;
println!("{}", create.sql);

let modify = my
    .schema()
    .alter_table("wizard")
    .modify_column_with("last_name", "varchar(255)", |col| col.not_null())
    .compile()?;
println!("{}", modify.sql);
```

```text
create table `spell` (`id` bigint unsigned not null primary key auto_increment)
alter table `wizard` modify column `last_name` varchar(255) not null
```

SQLite dan Postgres menolak `modify_column` dan `unsigned` dengan `UnsupportedClause`. `add_index` pada `alter_table` ada di halaman [Index](/guide/schema/indexes#mysql-indexes).

## Kolom SQL Server {#mssql-columns}

T-SQL tidak punya type kolom `text`, `boolean`, atau `uuid`, jadi compiler memetakan nama yang portabel saat menulis kolom: `boolean` menjadi `bit`, `uuid` menjadi `uniqueidentifier`, `text` dan `json` menjadi `nvarchar(max)`, `timestamp` menjadi `datetime2`, dan `timestamptz` menjadi `datetimeoffset`. `nvarchar(n)`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`, `datetime2`, dan `datetimeoffset` ada di daftar type. `generated_always_as_identity()`, `generated_by_default_as_identity()`, `unsigned()`, dan `stored()` pada generated column mengembalikan `Error::UnsupportedClause`; kolom identity ditulis `sql::raw("int identity")`. `if_not_exists()` pada `create_table` dan `create_index` juga ditolak. `alter_table` menulis `add [col] type` dan `alter column [col] type`, tanpa `column` dan tanpa kata kunci `type`. Lihat [SQL Server](/guide/drivers/official/mssql#schema).

## Kolom ClickHouse {#clickhouse-columns}

Kolom ClickHouse tidak menerima null kecuali type-nya `Nullable(..)`, seperti `sql::raw("Nullable(String)")`, dan primary key-nya tidak unik. Compiler menulis `uuid`, `json`, dan `timestamp` sebagai `UUID`, `JSON`, dan `DateTime64(6)`. `unique()`, `references()`, `auto_increment()`, kolom identity, dan `stored()` mengembalikan `Error::UnsupportedClause`. Engine ditulis di `modify_end`: lihat [Membuat tabel](/guide/drivers/official/clickhouse#tables).

## Kolom DuckDB {#duckdb-columns}

DuckDB tidak punya kolom auto-increment. `auto_increment()`, `generated_always_as_identity()`, `generated_by_default_as_identity()`, dan `stored()` pada generated column mengembalikan `Error::UnsupportedClause` dari `compile()` di DuckDB, dan dialect lain menulisnya seperti sebelumnya. Generated column di sana bersifat virtual: `generated_always_as(expr)` berjalan. Key datang dari sequence yang dibuat dengan SQL mentah dan kolom yang default-nya `nextval`: lihat [Key dari sequence](/guide/drivers/official/duckdb#sequence-key).

## Menghapus tabel

```rust
db.schema().drop_table("student").if_exists().execute().await?;
```

`drop_table` menerima `if_exists`, `cascade`, dan `temporary`.

## Dalam transaksi

`schema()` juga ada di handle transaksi, sehingga DDL ikut dalam transaksi. SQLite, Postgres, SQL Server, dan DuckDB me-rollback DDL bersama transaksinya. MySQL tidak: setiap statement DDL di-commit seketika, berikut transaksi tempat ia berjalan, jadi kegagalan di bagian akhir closure meninggalkan tabelnya:

```rust
use kiseri::Error;

db.transaction().execute(async |trx| {
    trx.schema()
        .create_table("artifact")
        .add_column_with("id", "integer", |col| col.primary_key())
        .add_column("name", "text")
        .execute()
        .await?;
    Ok::<_, Error>(())
})
.await?;
```
