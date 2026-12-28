---
title: Error
description: Tipe Error Kiseri, cara membedakan kegagalan constraint dari error database lainnya, dan dari mana setiap error berasal.
---

# Error

Setiap panggilan yang bisa gagal mengembalikan `kiseri::Result<T>`, yaitu `Result<T, kiseri::Error>`. `Error` adalah enum dengan penanda `#[non_exhaustive]`, jadi `match` atasnya butuh arm penampung. Ia `Clone`, karena builder mengembalikan error inputnya yang tersimpan dari setiap `compile()`, tetapi bukan `PartialEq`: cocokkan lewat varian.

## Dari mana error berasal

Method builder tidak pernah gagal. Kesalahan pada input disimpan dan dikembalikan oleh `compile()`, dan oleh setiap method execute, karena mereka mengompilasi lebih dulu. Kesalahan pertama yang menang.

| Varian | Artinya |
| --- | --- |
| `InvalidOperator { operator }` | Sebuah perbandingan memakai operator di luar daftar yang dikenal |
| `InvalidReference { reference }` | Referensi tabel atau kolom tidak bisa di-parse |
| `InvalidAlias { alias }` | Alias `as` tidak bisa di-parse |
| `InvalidOrderDirection { direction }` | Arah pengurutan yang bukan `asc` maupun `desc` |
| `EmptySelection { table }` | Sebuah `select` tidak memilih apa pun |
| `EmptyInsert { table }` | Sebuah `insert` tidak punya row maupun `default values` |
| `EmptyUpdate { table }` | Sebuah `update` tidak meng-assign kolom apa pun |
| `InvalidImmediateValue { value }` | Nilai tidak bisa ditulis ke teks SQL: byte, float yang tidak terbatas, atau teks yang diberikan ke helper yang hanya menerima angka, boolean, dan `null` |
| `InvalidJoin { message }` | Callback join yang tidak menambahkan kondisi, atau join di `update` tanpa `from` atau di `delete` tanpa `using` |
| `InvalidFunctionName { name }` | Nama function yang bukan `name` atau `schema.name` yang terdiri dari huruf, angka, dan garis bawah |
| `InvalidJsonArrayLocation { value }` | Lokasi array JSON yang bukan integer atau `#-` diikuti angka |
| `InvalidCase { message }` | Node `case` buatan tangan tanpa `when`, atau `when` tanpa `then` (builder tidak bisa membuatnya) |
| `InvalidOnConflict { message }` | `on_conflict` dengan dua jenis target, tanpa aksi, `do_nothing` bersama update, atau `do_update_set` tanpa assignment |
| `InvalidMerge { message }` | `merge_into` tanpa cabang `when`, `then_update_set` tanpa assignment, atau `then_insert_values` tanpa nilai |
| `UnsupportedClause { clause, dialect }` | Database tidak bisa menjalankan clause yang dipakai query, seperti lateral join di SQLite |
| `InvalidDataType { data_type }` | Schema builder diberi tipe data yang tidak ada di daftar tetap dan bukan ekspresi |
| `InvalidColumnDefinition { message }` | Opsi kolom yang butuh opsi lain, seperti `on_delete` tanpa `references` |

Query yang berhasil dikompilasi tetap bisa gagal dijalankan atau di-decode:

| Varian | Artinya |
| --- | --- |
| `Migration(Arc<MigrationError>)` | Migration tidak bisa dibaca atau divalidasi, atau gagal dijalankan. Lihat [Migration](/guide/migrations) |
| `Database(Arc<dyn DatabaseError>)` | Database menolak query: constraint gagal, SQL tidak valid, tabel tidak ada. Lihat [di bawah](#databaseerror) |
| `NoResult` | Query yang harus mengembalikan row tidak mengembalikan apa pun (`execute_take_first_or_throw` dan bentuk `_as`-nya) |
| `NoDriver` | Dialect tidak punya driver, seperti pada `compile_only()` |
| `ConnectionBusy` | Koneksi driver, atau pool-nya, tetap sibuk melewati timeout driver |
| `TransactionAborted` | Transaksi di-rollback, atau database mengakhirinya setelah error sebelumnya, sehingga tidak menerima query lagi. `commit` mengembalikannya ketika database me-rollback alih-alih melakukan commit |
| `TransactionCommitted` | Transaksi sudah di-commit |
| `Cancelled` | Database membatalkan query sebelum selesai, entah klien ini yang memintanya (future yang di-drop dan membatalkan) atau sesi lain |
| `ColumnNotFound { column }` | Row tidak punya kolom dengan nama atau posisi ini |
| `Decode { column, message }` | Nilai kolom tidak bisa dikonversi ke tipe yang kamu minta. Pesannya menyebut tipe, bukan nilainya |
| `Driver(Arc<dyn Error + Send + Sync>)` | Kegagalan yang bukan penolakan query oleh database: I/O, koneksi tertutup, error pool, nilai yang tidak bisa di-bind. Telusuri `source()` untuk alasannya |

Snippet memakai `run_statement`, helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against).

```rust
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::SqliteDialect;
use kiseri::{Error, Kiseri};
use kiseri_sqlite::SqliteDriver;

let driver = SqliteDriver::in_memory()?;
run_statement(&driver, "create table house (id integer primary key, name text not null unique)").await?;
let db = Kiseri::new(SqliteDialect::new(driver.clone()));

println!("{}", db.select_from("house").select_all().and_where("id", "~~", 1).compile().unwrap_err());
println!("{}", db.select_from("house").select_all().and_where("id", "~~", 1).execute().await.unwrap_err());

let no_driver = Kiseri::new(PostgresDialect::compile_only());
println!("{}", no_driver.select_from("house").select_all().execute().await.unwrap_err());
println!("{}", db.select_from("house").select_all().execute_take_first_or_throw().await.unwrap_err());
println!("{}", Error::TransactionAborted);
```

```text
invalid operator `~~`
invalid operator `~~`
the dialect has no driver; it can compile queries but not run them
the query returned no row
the transaction was aborted
```

## DatabaseError {#databaseerror}

`Error::Database` memegang `dyn DatabaseError`, bagian error database yang sama untuk setiap database:

| Method | Mengembalikan |
| --- | --- |
| `message()` | Pesan yang diberikan database |
| `code()` | Kode database: SQLSTATE di Postgres, nomor error di MySQL, extended result code di SQLite, nomor error di SQL Server dan ClickHouse, dan tidak ada di DuckDB |
| `constraint()` | Nama constraint yang gagal, ketika database melaporkannya |
| `table()` | Tabel yang terkait dengan error, ketika database melaporkannya |
| `kind()` | `DatabaseErrorKind` untuk dicocokkan |
| `as_any()` | Error sebagai `Any`, untuk di-downcast ke tipe milik driver |

`DatabaseErrorKind` adalah `UniqueViolation` (constraint unique atau primary key), `ForeignKeyViolation`, `NotNullViolation`, `CheckViolation`, atau `Other` untuk yang lainnya. Ia juga `#[non_exhaustive]`.

```rust
use kiseri::DatabaseErrorKind;

run_statement(
    &driver,
    "create table wizard (id integer primary key, first_name text not null, house_id integer references house (id), year integer check (year > 0))",
)
.await?;

db.insert_into("house").values([("name", "Gryffindor".into())]).execute_result().await?;

let result = db.insert_into("house").values([("name", "Gryffindor".into())]).execute_result().await;
match result {
    Ok(_) => println!("inserted"),
    Err(Error::Database(error)) if error.kind() == DatabaseErrorKind::UniqueViolation => {
        println!("already there: {}", error.message());
        println!("{:?} {:?} {:?}", error.code(), error.constraint(), error.table());
    }
    Err(other) => return Err(other),
}

let kind = |result: kiseri::Result<_>| match result {
    Err(Error::Database(error)) => Some(error.kind()),
    _ => None,
};
println!(
    "{:?}",
    kind(db.insert_into("wizard").values([("first_name", "Draco".into()), ("house_id", 9.into())]).execute_result().await)
);
println!("{:?}", kind(db.insert_into("wizard").values([("house_id", 1.into())]).execute_result().await));
println!(
    "{:?}",
    kind(db.insert_into("wizard").values([("first_name", "Luna".into()), ("year", 0.into())]).execute_result().await)
);
let error = db.select_from("owl").select_all().execute().await.unwrap_err();
println!("{error}");
```

```text
already there: UNIQUE constraint failed: house.name
Some("2067") None Some("house")
Some(ForeignKeyViolation)
Some(NotNullViolation)
Some(CheckViolation)
database error: no such table: owl (code 1)
```

Apa yang diisi setiap driver berbeda:

- **SQLite** membaca tabel dari kegagalan unique atau `not null`, dan nama constraint dari kegagalan `check`, lewat pesan, karena SQLite tidak melaporkan lebih dari itu. Kegagalan unique tidak punya nama constraint. Kodenya adalah extended result code, sebagai teks (`2067` di atas). Tipe error milik SQLite sendiri tidak publik, jadi tidak ada yang bisa di-downcast.
- **DuckDB** tidak melaporkan code, constraint, atau tabel sendiri: driver membaca jenis error dari teks pesan, dan tabel dari kegagalan `not null` atau `check`. Key yang dikutip pesan key duplikat atau foreign key diganti dengan `(key hidden)`. Lihat [error DuckDB](/guide/drivers/official/duckdb#errors).
- **MySQL** melaporkan nomor error sebagai kode (`"1062"` untuk duplicate entry, nomor yang ditampilkan tool MySQL), karena SQLSTATE dipakai bersama oleh banyak error. `as_any()` di-downcast ke `kiseri_mysql::MysqlError`, yang `sql_state()`-nya memberikannya. Server tidak mengirim field untuk constraint dan tabel, jadi keduanya dibaca dari pesan. Pesan duplicate entry menyebut nilai yang bertabrakan, sehingga `MysqlError` membuang nilai itu dari apa yang dicetak dan dikembalikannya. MariaDB melaporkan dengan cara yang sama, kecuali check yang gagal adalah error 4025 dan duplicate key tidak menyebut tabel. Lihat [Driver MySQL](/guide/drivers/official/mysql#errors) dan [Driver MariaDB](/guide/drivers/official/mariadb#errors).
- **SQL Server** melaporkan nomor error sebagai kode (`"2627"` untuk duplicate key, nomor yang ditampilkan tool SQL Server). `as_any()` di-downcast ke `kiseri_mssql::MssqlError`, yang `state()` dan `class()`-nya memberi state dan tingkat keparahan. Error 547 adalah foreign key sekaligus kegagalan check, jadi kind dibaca dari kata di pesan, dan constraint serta tabel juga dibaca dari pesan. Pesan duplicate key menyebut nilai yang bentrok, jadi `MssqlError` memotong kalimat itu. Lihat [driver SQL Server](/guide/drivers/official/mssql#errors).
- **ClickHouse** melaporkan nomor error-nya sebagai kode (`"60"` untuk tabel yang tidak ada). `as_any()` di-downcast ke `kiseri_clickhouse::ClickhouseError`. Ia tidak punya constraint unik maupun foreign key, jadi kedua kind itu tidak pernah muncul. Pesan check yang gagal mencetak row-nya, dan driver memotong bagian itu. Lihat [driver ClickHouse](/guide/drivers/official/clickhouse#errors).
- **Postgres** mengambil kode, constraint, dan tabel dari error response server. `as_any()` di-downcast ke `kiseri_postgres::PostgresError`, dan `db_error()`-nya memberi field server lainnya: detail, hint, kolom, dan schema. Teks error itu sendiri (`Display` dan `Debug`) tidak menyertakan detail dan hint, karena untuk pelanggaran unique atau foreign key, detail menyebut nilai row (`Key (name)=(Gryffindor) already exists`). Pesannya sendiri masih bisa mengutip nilai yang gagal di-parse server, jadi perlakukan teks error database sebagai data sensitif ketika kamu mencatatnya atau mengembalikannya ke klien.

```rust
use kiseri_postgres::PostgresDialect;
use kiseri::{DatabaseErrorKind, Error, Kiseri};
use kiseri_postgres::{PostgresDriver, PostgresError};

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null unique)").await?;
let db = Kiseri::new(PostgresDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let error = db
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Gryffindor".into())])
    .execute_result()
    .await
    .unwrap_err();
if let Error::Database(error) = &error {
    assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation);
    println!("{:?} {:?} {:?}", error.code(), error.constraint(), error.table());
    println!("{}", error.message());
    let server = error.as_any().downcast_ref::<PostgresError>().unwrap();
    println!("{:?}", server.db_error().detail());
}
```

```text
Some("23505") Some("house_name_key") Some("house")
duplicate key value violates unique constraint "house_name_key"
Some("Key (name)=(Gryffindor) already exists.")
```

Query yang dibatalkan Postgres (SQLSTATE `57014`) adalah `Error::Cancelled`, bukan `Error::Database`, siapa pun yang meminta pembatalan. Statement yang dihentikan MySQL (error 1317, dari `KILL QUERY`, atau 3024, dari `max_execution_time`) juga `Error::Cancelled`, begitu pula statement yang dihentikan SQL Server (error 596) atau dibatalkan ClickHouse (error 394).
