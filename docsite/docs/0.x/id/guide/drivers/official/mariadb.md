---
title: Driver MariaDB
description: Terhubung ke MariaDB, biarkan Kiseri mendeteksi flavor-nya, dan lihat apa yang dijalankan MariaDB tetapi tidak MySQL, apa yang ditolaknya, serta perbedaan error dan kolom JSON-nya.
---

# Driver MariaDB

MariaDB berjalan di crate `kiseri-mysql`, di samping MySQL. Keduanya memakai satu driver dan satu pool, di atas `mysql_async`, dan masing-masing punya dialect: `MysqlDialect` dan `MariadbDialect`. Keduanya mengompilasi SQL yang sama kecuali di bagian yang berbeda antara MariaDB dan MySQL, seperti `returning` pada insert dan delete. Driver-nya berjalan di tokio.

Sebagian besar isi halaman [driver MySQL](/guide/drivers/official/mysql) berlaku juga untuk MariaDB: pool, TLS, setup session, nilai, transaksi, dan pembatalan. Halaman ini membahas bagian yang berbeda.

## Instalasi {#install}

```toml
[dependencies]
kiseri = "0.7"
kiseri-mysql = "0.7"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

Feature-nya sama dengan [MySQL](/guide/drivers/official/mysql#install): `driver` (aktif secara default), `tls`, `json`, `uuid`, dan `jiff`. Dengan `default-features = false`, `MariadbDialect::compile_only()` mengompilasi SQL MariaDB dan tidak membangun klien.

## Versi yang didukung {#supported-versions}

Kiseri mendukung MariaDB 10.11 dan yang lebih baru, dan CI menjalankan suite MariaDB di 10.11, 11.4, dan 11.8. MariaDB 10.6 mencapai end of life pada 6 Juli 2026 dan tidak didukung. Daftar versinya ada di [tabel versi yang didukung](/guide/limitations#supported-database-versions).

## Terhubung {#connect}

`kiseri_mysql::connect(url)` membangun driver, membuka satu koneksi, membaca `select version()`, dan mengembalikan dialect yang cocok dengan servernya. Panggil di dalam runtime tokio:

```rust
use kiseri::Kiseri;

let db = Kiseri::new(kiseri_mysql::connect("mariadb://hermione:crookshanks@db.example.com:3306/hogwarts").await?);
```

Nilai yang dikembalikannya adalah `AnyMysqlDialect`, sebuah enum dengan varian `Mysql` dan `Mariadb`, jadi kode yang sama berjalan di kedua server. URL `mariadb://` dibaca sebagai `mysql://`: skemanya hanya memberi tahu driver cara membaca URL, dan servernya yang menentukan dialect. URL `mysql://` yang menunjuk ke server MariaDB mendapat `MariadbDialect`.

Berbeda dengan `MysqlDriver::connect`, yang membuka koneksi saat pertama dipakai, `connect` menunggu server, jadi host atau password yang salah gagal di sini dan bukan di query pertama.

Untuk memilih dialect sendiri, berikan `MysqlDriver` ke `MariadbDialect::new`:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MariadbDialect, MysqlDriver};

let driver = MysqlDriver::connect("mariadb://hermione:crookshanks@db.example.com:3306/hogwarts")?;
let db = Kiseri::new(MariadbDialect::new(driver));
```

Pilihanmu selalu menang. Kalau tidak cocok dengan servernya, pool mencatat satu peringatan `tracing` yang menyebut kedua flavor dan tidak melakukan apa-apa lagi: `MysqlDialect` di server MariaDB tetap berjalan, dan `returning` gagal di server, bukan saat query dikompilasi.

## Yang dijalankan MariaDB tetapi tidak MySQL {#runs}

`MariadbDialect` menerima `returning` pada insert dan delete, serta `if not exists` pada `create index` dan `if exists` pada `drop index`. `MysqlDialect` menolak keempatnya.

Snippet ini membuat tabel `wand`, memasukkan dua baris, dan menghapus satu, dengan `returning` di keduanya. `execute()` mengembalikan barisnya:

```rust
use kiseri::Kiseri;

let db = Kiseri::new(kiseri_mysql::connect("mariadb://hermione:crookshanks@db.example.com:3306/hogwarts").await?);

db.schema()
    .create_table("wand")
    .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
    .add_column_with("wood", "varchar(40)", |col| col.not_null())
    .add_column_with("core", "varchar(40)", |col| col.not_null())
    .execute()
    .await?;

let wands = db
    .insert_into("wand")
    .values(vec![
        vec![("wood", "Holly".into()), ("core", "Phoenix feather".into())],
        vec![("wood", "Vine".into()), ("core", "Dragon heartstring".into())],
    ])
    .returning(["id", "wood"])
    .execute()
    .await?;
for wand in &wands {
    println!("{} {}", wand.get::<i64>("id")?, wand.get::<String>("wood")?);
}

let removed = db
    .delete_from("wand")
    .and_where("wood", "=", "Holly")
    .returning(["id", "core"])
    .execute()
    .await?;
println!("{} {}", removed[0].get::<i64>("id")?, removed[0].get::<String>("core")?);

for _ in 0..2 {
    db.schema().create_index("wand_wood").if_not_exists().on("wand").column("wood").execute().await?;
}
for _ in 0..2 {
    db.schema().drop_index("wand_wood").if_exists().on("wand").execute().await?;
}
```

```text
1 Holly
2 Vine
1 Phoenix feather
```

Menjalankan tiap statement index dua kali menunjukkan penjaganya: jalan kedua tidak mengubah apa-apa dan bukan error.

## Yang tidak bisa dijalankan MariaDB {#limits}

Compiler menolak klausa yang tidak bisa dijalankan MariaDB saat query dikompilasi, dengan `Error::UnsupportedClause`, dan tidak menunggu server menolaknya. Ia menolak apa yang [ditolak MySQL](/guide/drivers/official/mysql#limits), kecuali keempat bentuk di atas, dan empat lagi:

- lateral join (`inner_join_lateral`, `left_join_lateral`, `cross_join_lateral`);
- operator JSON `->` dan `->>`, baik satu langkah, rantai, maupun path;
- row lock `for share`, karena MariaDB menulisnya `lock in share mode`;
- `returning` pada update.

```rust
use kiseri::Kiseri;
use kiseri_mysql::MariadbDialect;

let db = Kiseri::new(MariadbDialect::compile_only());
let error = db.update_table("wand").set("core", "Unicorn hair").returning_all().compile().unwrap_err();
println!("{error}");
let error = db.select_from("wizard").select_all().for_share().compile().unwrap_err();
println!("{error}");
```

```text
MariaDB cannot run `returning` on an update
MariaDB cannot run `for share`
```

`for update`, `nowait`, dan `skip locked` tetap berjalan. Untuk membaca nilai JSON, pakai `json_extract` dan `json_unquote` di ekspresi raw.

Dua kasus diserahkan ke server, dan keduanya gagal dengan error 1064: `for update of`, dan alias pada `delete` (`delete from wand as w`).

## Error {#errors}

Error bekerja seperti di [MySQL](/guide/drivers/official/mysql#errors): error dari server adalah `Error::Database`, dan `DatabaseError::code()` adalah nomor error sebagai teks. Dua hal berbeda.

- **Check yang gagal adalah error 4025,** sedangkan MySQL memakai 3819. Keduanya `DatabaseErrorKind::CheckViolation`. `constraint()` dan `table()` dibaca dari pesannya, seperti di MySQL.
- **Duplicate key tidak menyebut tabel.** Pesan MariaDB berbunyi ``Duplicate entry '2' for key 'PRIMARY'``, dengan nama key dan tanpa tabel, jadi `table()` adalah `None` dan `constraint()` adalah key-nya.

```rust
let duplicate = db
    .insert_into("wand")
    .values([("id", 2.into()), ("wood", "Vine".into()), ("core", "Unicorn hair".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{duplicate}");
if let kiseri::Error::Database(database) = &duplicate {
    println!("{:?} {:?} {:?} {:?}", database.kind(), database.code(), database.constraint(), database.table());
}
```

```text
database error: error 1062 (23000): Duplicate entry for key 'PRIMARY'
UniqueViolation Some("1062") Some("PRIMARY") None
```

Driver membuang nilai yang bertabrakan dari pesan, seperti di MySQL.

## Kolom JSON {#json}

MariaDB tidak punya tipe `json`: `json` adalah alias untuk `longtext`, dengan check bahwa teksnya JSON yang valid. Jadi kolom `json` di-decode menjadi `Value::Text` dan bukan `Value::Json`, dan dokumen yang tidak valid adalah error 4025. Parse teksnya sendiri, misalnya dengan `serde_json::from_str`.

```rust
let letter = db.select_from("letter").select_all().execute_take_first_or_throw().await?;
println!("{:?}", letter.values());
```

```text
[I64(1), Text("{\"to\": \"Harry Potter\"}")]
```

`serde_json::Value` tetap bisa di-bind, sebagai teks JSON.

## Index pada ekspresi {#indexes}

MariaDB tidak punya functional index, jadi index pada ekspresi, seperti `column_expr(sql::raw("(lower(last_name))"))`, gagal di server. Index kolomnya, atau tambahkan generated column dan index kolom itu.

## Yang tetap sama {#shared}

Hal-hal ini bekerja seperti di MySQL, dan halaman MySQL menjelaskannya: [pool dan cache statement](/guide/drivers/official/mysql#pool), [TLS](/guide/drivers/official/mysql#tls), [yang disiapkan setiap koneksi](/guide/drivers/official/mysql#session), [nilai](/guide/drivers/official/mysql#values), [transaksi](/guide/drivers/official/mysql#transactions), [pembatalan](/guide/drivers/official/mysql#cancellation), dan [migrasi](/guide/drivers/official/mysql#migrations). MariaDB meng-commit statement DDL seketika, seperti MySQL, jadi migrasi tidak atomik di sini juga.

Perintah [`kiseri`](/guide/cli) membaca URL `mariadb://`, dan URL `mysql://` ke server MariaDB, lalu memilih dialect dari servernya. Lihat [Konfigurasi](/guide/cli/configuration#the-database-url).
