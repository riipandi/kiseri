---
title: Driver MySQL
description: Terhubung ke MySQL, atur pool, aktifkan TLS, dan lihat bagaimana session, nilai, error, dan transaksi bekerja, serta apa yang tidak bisa dijalankan MySQL.
---

# Driver MySQL

`kiseri-mysql` menjalankan Kiseri di MySQL. Crate ini punya dialect MySQL dan driver di atas `mysql_async`, dengan connection pool sendiri. Driver-nya berjalan di tokio.

Crate dan driver yang sama menjalankan MariaDB, dengan dialect sendiri: lihat [MariaDB](/guide/drivers/official/mariadb). `kiseri_mysql::connect(url).await` membaca flavor servernya dan mengembalikan dialect yang cocok, jadi kode yang harus berjalan di keduanya tidak perlu bercabang. Halaman ini memakai `MysqlDialect`, pilihan untuk server MySQL.

## Instalasi {#install}

```toml
[dependencies]
kiseri = "0.9"
kiseri-mysql = "0.9"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

`mysql_async` panik di executor selain tokio, jadi setiap panggilan harus berjalan di runtime tokio, dan driver harus dibangun di dalamnya. Crate ini punya feature berikut:

- `driver` aktif secara default. Ia membangun `MysqlDriver` dan library yang dibungkusnya. Dengan `default-features = false`, crate-nya hanya dialect: `MysqlDialect::compile_only()` mengompilasi SQL MySQL, dan tidak ada klien database yang dibangun.
- `tls` menambah koneksi terenkripsi: lihat [TLS](#tls).
- `json`, `uuid`, dan `jiff` menyalakan feature `kiseri` yang bernama sama, dan membuat driver mem-bind dan men-decode nilai-nilai itu: lihat [Nilai](#values).

## Versi yang didukung {#supported-versions}

Kiseri mendukung MySQL 8.4 dan yang lebih baru, dan CI menjalankan suite MySQL di 8.4 dan 9.7. MySQL 8.0 mencapai end of life pada 30 April 2026 dan tidak didukung. MariaDB punya [versi](/guide/drivers/official/mariadb#supported-versions) sendiri. Daftar versinya ada di [tabel versi yang didukung](/guide/limitations#supported-database-versions).

## Terhubung {#connect}

`MysqlDriver::connect(url)` membangun pool dari URL `mysql://`. Panggil di dalam runtime tokio:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let driver = MysqlDriver::connect("mysql://hermione:crookshanks@db.example.com:3306/hogwarts")?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

Dua hal yang perlu diketahui tentang `connect`:

- **Ia malas.** Pool membuka koneksi saat pertama dipakai, jadi host atau password yang salah menggagalkan query pertama, bukan panggilan ini. Host yang tidak terjangkau adalah `Error::Driver`.
- **Ia tidak memakai enkripsi.** Tanpa feature `tls` dan `require_ssl=true` di URL, setiap query dan hasil melintasi jaringan tanpa enkripsi. Pakai di jaringan lokal atau yang tepercaya, atau aktifkan [TLS](#tls).

Error dan output `Debug` builder tidak pernah memuat URL, jadi password tidak masuk ke log.

## Pool dan cache statement {#pool}

`MysqlDriver::builder(url)` mengembalikan `MysqlDriverBuilder`. `connect(url)` sama dengan `builder(url).build()`.

| Method | Mengatur | Default |
| --- | --- | --- |
| `max_size(n)` | Jumlah koneksi terbanyak yang dibuka pool. Minimal satu | Dua per CPU logis |
| `wait_timeout(duration)` | Berapa lama query menunggu koneksi bebas sebelum gagal dengan `Error::ConnectionBusy` | 5 detik |
| `statement_cache_size(n)` | Berapa banyak prepared statement yang disimpan setiap koneksi, berdasarkan teks SQL. `0` mematikan cache | 100 |

`build()` mengembalikan `Error::Driver` ketika URL tidak bisa di-parse, tidak ada runtime tokio yang berjalan, atau `max_size` nol. Parameter URL yang nilainya ditolak menyebut nama parameternya dan tidak memuat nilainya. URL `mariadb://` dibaca sebagai `mysql://`. Menunggu selalu punya batas: tidak ada cara menunggu selamanya.

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let driver = MysqlDriver::builder("mysql://hermione:crookshanks@db.example.com:3306/hogwarts")
    .max_size(16)
    .wait_timeout(Duration::from_secs(2))
    .statement_cache_size(50)
    .build()?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

Dua pengaturan tidak bisa diubah: koneksi butuh paling lama 5 detik untuk terbuka, dan koneksi yang menganggur 30 detik diuji dulu sebelum pool menyerahkannya. Dengan begitu, koneksi yang putus diam-diam hanya memakan satu pengujian, dan query tidak menggantung. Ketika cache penuh, statement yang paling lama tidak dipakai ditutup di server.

## TLS {#tls}

Aktifkan feature `tls` di `kiseri-mysql`, lalu minta TLS lewat URL. Ia mendukung TLS 1.2 dan 1.3, lewat `rustls` di atas `ring` dengan sertifikat `webpki-roots`, jadi OpenSSL tidak dibutuhkan:

```toml
kiseri-mysql = { version = "0.9", features = ["tls"] }
```

URL menentukan seberapa ketat pemeriksaannya:

| Parameter URL | Yang terjadi |
| --- | --- |
| `require_ssl=true` | Koneksi dienkripsi. Rantai sertifikat diperiksa terhadap sertifikat `webpki-roots` yang disertakan, bukan store milik sistem, dan nama host harus cocok dengan sertifikat |
| `require_ssl=true&verify_ca=false` | Koneksi dienkripsi, tetapi sertifikat apa pun diterima. Tidak ada bukti siapa yang menjawab, jadi mesin di tengah jalan bisa membaca dan mengubah lalu lintasnya |

Server dengan sertifikat sendiri, seperti yang dibuat MySQL untuk dirinya saat dipasang, atau yang ditandatangani otoritas privat, gagal di bentuk pertama dengan `invalid peer certificate: UnknownIssuer`, karena keduanya tidak ada di daftar yang disertakan. `mysql_async` membaca sertifikat root privat dari opsinya sendiri, bukan dari URL, jadi berikan teks PEM sertifikat root otoritas itu ke builder. Sertifikatnya dipercaya di samping yang disertakan, dan URL tetap harus meminta TLS:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let pem = std::fs::read("certs/hogwarts-root.pem")?;
let driver = MysqlDriver::builder("mysql://hermione:crookshanks@db.hogwarts.test:3306/hogwarts?require_ssl=true")
    .root_certificate(pem)
    .build()?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

`kiseri_mysql::connect_with(builder)` melakukan hal yang sama dan memilih dialect MySQL atau MariaDB dari server, seperti `connect(url)`. Nama host tetap harus cocok dengan sertifikat. `verify_identity=false` tidak melewati pemeriksaan itu: `mysql_async` 0.37.1 tidak mengenali error nama yang dikembalikan `rustls` 0.23, jadi nama yang tidak cocok tetap gagal. Tanpa sertifikat root yang bisa kamu sebut, terima kompromi `verify_ca=false` di jaringan yang kamu kuasai:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};

let driver = MysqlDriver::connect("mysql://hermione:crookshanks@db.example.com:3306/hogwarts?require_ssl=true&verify_ca=false")?;
let db = Kiseri::new(MysqlDialect::new(driver));
```

`mysql_async` menyusun pengaturan TLS-nya dari penyedia kripto `rustls` bawaan seluruh proses. Saat URL meminta TLS dan program belum memasang penyedia, driver memasang `ring`, jadi program yang juga me-link `kiseri-mssql` (yang membawa `aws-lc-rs`) tidak panic pada koneksi TLS pertama. Untuk memakai penyedia lain, panggil `rustls::crypto::CryptoProvider::install_default` sebelum membangun driver.

Build tanpa feature `tls` menolak URL yang meminta TLS, dengan pesan bahwa build ini tidak punya dukungan TLS. Perintah `kiseri` dibangun dengan feature itu, jadi ia bisa menjangkau server MySQL jarak jauh lewat TLS: lihat [Konfigurasi](/guide/cli/configuration#mysql-over-tls).

## Yang disiapkan setiap koneksi {#session}

Setiap koneksi menjalankan satu statement persiapan saat dibuka, dan lagi setelah pool mereset-nya, sehingga setiap query melihat session yang sama:

- Character set-nya `utf8mb4`.
- `time_zone` adalah `+00:00`, jadi kolom `timestamp` adalah satu instan.
- `NO_BACKSLASH_ESCAPES` dikeluarkan dari `sql_mode`, dan mode server lainnya tetap. Compiler menulis nilai teks yang harus menjadi bagian SQL (default kolom) dengan `\` dan `'` digandakan, dan di bawah mode itu `\` hanyalah karakter biasa.
- `update` melaporkan row yang cocok, bukan hanya row yang berubah, seperti SQLite dan Postgres. `client_found_rows=false` di URL ditimpa.
- Koneksi selalu menuju host yang disebut URL, tidak pernah ke Unix socket yang diumumkan server setelah handshake.

## Nilai {#values}

Parameter di-bind sebagai tipe di bawah ini, dan kolom di-decode menurut tipe yang dilaporkan server. Tabel-tabel ini dipakai snippet sesudahnya:

```sql
create table house (id int primary key, name varchar(100) not null unique);
create table wizard (
  id int unsigned auto_increment primary key,
  first_name varchar(100) not null,
  last_name varchar(100) not null,
  house_id int,
  age tinyint unsigned,
  foreign key (house_id) references house (id)
);
create table spell (id bigint auto_increment primary key, name varchar(100) not null, mana decimal(10, 2));
create table letter (id int primary key, body json, owl char(36), written_on date, delivered_at timestamp(6) null);
```

| Yang kamu bind | Dikirim sebagai |
| --- | --- |
| Integer dan `f64` | Angka yang sesuai |
| `bool` | `0` atau `1` |
| `String` | Teks dalam `utf8mb4` |
| `Vec<u8>` | Byte |
| `serde_json::Value` (`json`) | Teks JSON |
| `uuid::Uuid` (`uuid`) | Teks ber-hyphen. Untuk kolom `binary(16)`, tulis `uuid_to_bin(?)` |
| Nilai `jiff` (`jiff`) | Tanggal, waktu, atau tanggal dan waktu, dengan mikrodetik: digit yang lebih halus dibuang. `Timestamp` ditulis sebagai UTC |

| Kolom | Di-decode menjadi |
| --- | --- |
| `tinyint` sampai `bigint`, bertanda atau tidak | `Value::I64`. Nilai unsigned di atas `i64::MAX` adalah `Error::Decode` yang menyebut kolomnya |
| `float`, `double` | `Value::F64` |
| `decimal` | Teks desimal persisnya, karena `Value` tidak punya tipe desimal. Baca dengan `get::<String>` |
| `char`, `varchar`, `text`, `enum`, `set` | `Value::Text` |
| `binary`, `varbinary`, `blob`, `bit` | `Value::Bytes` |
| `json` (`json`) | `Value::Json` |
| `date`, `time`, `datetime`, `timestamp` (`jiff`) | `Value::Date`, `Value::Time`, `Value::DateTime`, dan `Value::Timestamp`. Tanggal nol, dan `time` di luar 00:00:00 sampai 23:59:59, adalah `Error::Decode` |

Tanpa feature `jiff`, kolom tanggal atau waktu adalah `Error::Decode` yang menyuruhmu meng-cast kolomnya ke `char` di query.

`insert_id` adalah nilai auto-increment dari row pertama yang ditulis insert, juga untuk insert multi-row, karena itulah yang dilaporkan server. SQLite melaporkan id row terakhir. Nilainya `None` untuk statement yang mengembalikan kolom.

Snippet ini berjalan dengan feature `json`, `uuid`, dan `jiff` aktif. Ia membuat tabelnya dulu, dengan `run_statement`, helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against):

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_mysql::{MysqlDialect, MysqlDriver};
use serde_json::json;
use uuid::Uuid;

let driver = MysqlDriver::connect("mysql://hermione:crookshanks@db.example.com:3306/hogwarts")?;
run_statement(&driver, "create table house (id int primary key, name varchar(100) not null unique)").await?;
run_statement(
    &driver,
    "create table wizard (id int unsigned auto_increment primary key, first_name varchar(100) not null, last_name varchar(100) not null, house_id int, age tinyint unsigned, foreign key (house_id) references house (id))",
)
.await?;
run_statement(
    &driver,
    "create table spell (id bigint auto_increment primary key, name varchar(100) not null, mana decimal(10, 2))",
)
.await?;
run_statement(
    &driver,
    "create table letter (id int primary key, body json, owl char(36), written_on date, delivered_at timestamp(6) null)",
)
.await?;
let db = Kiseri::new(MysqlDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("age", 17.into())])
    .execute_result()
    .await?;
println!("{harry:?}");

db.insert_into("spell").values([("name", "Expecto Patronum".into()), ("mana", "12.5".into())]).execute_result().await?;
let spells = db.select_from("spell").select(["name", "mana"]).order_by("id").execute().await?;
for spell in &spells {
    println!("{}: {}", spell.get::<String>("name")?, spell.get::<String>("mana")?);
}

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("id", 1.into()),
        ("body", json!({"to": "Harry Potter", "from": "Hogwarts"}).into()),
        ("owl", owl.into()),
        ("written_on", date(1991, 7, 30).into()),
        ("delivered_at", delivered_at.into()),
    ])
    .execute_result()
    .await?;
let letter = db
    .select_from("letter")
    .select_all()
    .and_where("owl", "=", owl)
    .execute_take_first_or_throw()
    .await?;
println!("{:?}", letter.values());
```

```text
InsertResult { insert_id: Some(1), num_inserted_or_updated_rows: Some(1) }
Expecto Patronum: 12.50
[I64(1), Json(Object {"from": String("Hogwarts"), "to": String("Harry Potter")}), Text("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c"), Date(1991-07-30), Timestamp(1991-07-31T07:30:05Z)]
```

Kolom `owl` bertipe `char(36)`, jadi kembali sebagai teks. Server juga menyimpan key JSON dalam urutannya sendiri, itulah sebabnya `from` muncul sebelum `to`.

## Error {#errors}

Error dari server adalah `Error::Database`, dan `DatabaseError::code()` adalah nomor error sebagai teks, seperti `"1062"`, nomor yang ditampilkan tool MySQL sendiri. SQLSTATE dipakai bersama oleh banyak error, jadi `kiseri_mysql::MysqlError::sql_state()` menyediakannya secara terpisah, lewat `as_any()`.

| `kind()` | Nomor error |
| --- | --- |
| `UniqueViolation` | 1062, 1586 |
| `NotNullViolation` | 1048 |
| `ForeignKeyViolation` | 1451, 1452 |
| `CheckViolation` | 3819 |
| `Other` | Nomor lainnya |

Server tidak memberi field untuk constraint dan tabel, jadi `constraint()` dan `table()` dibaca dari pesannya. Pesan duplicate entry menyebut nilai yang bertabrakan, yang bisa berupa data pribadi, jadi `MysqlError` membuang nilai itu dari apa yang dicetak dan dikembalikannya. Statement yang terhenti (error 1317, dari `KILL QUERY`, dan 3024, dari `max_execution_time`) adalah `Error::Cancelled`. Parameter URL yang nilainya ditolak menyebut nama parameternya dan tidak memuat nilainya.

```rust
let error = db.update_table("wizard").set("age", 4000).execute_result().await.unwrap_err();
println!("{error}");

let duplicate = db
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Gryffindor".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{duplicate}");
if let kiseri::Error::Database(database) = &duplicate {
    println!("{:?} {:?} {:?} {:?}", database.kind(), database.code(), database.constraint(), database.table());
}
```

```text
database error: error 1264 (22003): Out of range value for column 'age' at row 1
database error: error 1062 (23000): Duplicate entry for key 'house.name'
UniqueViolation Some("1062") Some("name") Some("house")
```

## Transaksi {#transactions}

Transaksi menerima isolation level dan access mode, dan driver menerapkan keduanya: ia mengirim `set transaction isolation level .., read only`, lalu `begin`. Level `Snapshot` tidak ada di MySQL, jadi driver menolaknya sebelum mengirim apa pun. Savepoint berfungsi, dan transaksi yang di-drop sebelum selesai di-rollback.

Snippet ini memulai transaksi read-only pada tabel `house` di atas:

```rust
use kiseri::{AccessMode, IsolationLevel};

let trx = db
    .start_transaction()
    .set_isolation_level(IsolationLevel::Serializable)
    .set_access_mode(AccessMode::ReadOnly)
    .execute()
    .await?;
let houses = trx.select_from("house").select_all().execute().await?;
println!("{} houses", houses.len());
let error = trx
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Ravenclaw".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{error}");
trx.rollback().await?;
```

```text
1 houses
database error: error 1792 (25006): Cannot execute statement in a READ ONLY transaction.
```

Tiga hal berbeda dari Postgres dan SQLite:

- **Statement DDL langsung di-commit.** `create table`, `alter table`, dan statement schema lainnya mengakhiri transaksi tempat ia berjalan, dan MySQL tidak bisa me-rollback-nya. Schema builder yang dipakai di dalam transaksi tidak ikut di dalamnya. Lihat [Migrasi di MySQL](/guide/migrations#databases-that-cannot-roll-back-ddl).
- **Deadlock me-rollback transaksi.** Server memilih korban (error 1213) dan me-rollback transaksinya sendiri. Driver mencatatnya, sehingga `commit` berikutnya adalah `Error::TransactionAborted`.
- **Kontrol transaksi lewat text protocol.** MySQL menolak mem-prepare `begin`, `savepoint`, dan sejenisnya, jadi driver mengirimnya sebagai teks. SQL pemanggil di jalur itu harus tepat satu statement semacam itu: statement kedua ditolak sebelum apa pun dikirim. Query yang kamu bangun selain itu berjalan lewat binary protocol sebagai prepared statement, dengan nilai ter-bind, dan server menolak statement kedua di dalamnya.

## Pembatalan {#cancellation}

`mysql_async` tidak aman dibatalkan: future query yang di-drop membuat koneksi tertinggal satu jawaban. Karena itu setiap statement berjalan di task runtime tokio yang memegang koneksinya, dan future atau stream yang di-drop membiarkan task itu berjalan sementara task pembersih mengikuti cancel strategy:

- `CancelQuery`, defaultnya, mengirim `KILL QUERY` dari koneksi kedua dan menunggu statement berakhir. Koneksi lalu di-reset dan kembali ke pool.
- `KillSession` mengirim `KILL` dan menutup koneksi.
- `IgnoreQuery` menunggu statement selesai, lalu me-reset koneksi.

Reset mengakhiri transaksi, dan melepas lock `get_lock` serta tabel sementara. Kalau `KILL` tidak bisa dikirim, atau pembersihan butuh lebih dari 30 detik, koneksi ditutup. Lihat [Pembatalan](/guide/operations/cancellation#mysql).

Row stream membaca hasil sesuai kiriman server, jadi konsumen yang berhenti lebih lama dari `net_write_timeout` server (60 detik secara default) di antara dua chunk kehilangan koneksinya.

## Migrasi {#migrations}

MySQL tidak punya DDL di dalam transaksi, jadi migrasi tidak atomik di sini: statement yang gagal di tengah jalan meninggalkan statement sebelumnya yang sudah berlaku, dan tidak ada row di tabel migrasi. Migrator mengambil lock dengan `get_lock`, yang melekat pada session. [Migrasi di MySQL](/guide/migrations#databases-that-cannot-roll-back-ddl) menunjukkan cara memulihkannya.

## Yang tidak bisa dijalankan MySQL {#limits}

Compiler menolak clause yang tidak bisa dijalankan MySQL saat query dikompilasi, dengan `Error::UnsupportedClause`, dan tidak menunggu server menolaknya. Yang ditolak: `returning` pada insert, update, dan delete, `on conflict`, `full join`, `filter (where ..)` pada agregat, common table expression `materialized`, `update .. from`, `deferrable` dan `initially deferred` pada constraint, `if not exists` pada `create index`, `if exists` pada `drop index`, index parsial (`where` pada `create index`), `with` sebelum `insert`, row lock `for no key update` dan `for key share`, serta `offset` tanpa `limit`. Pakai bentuk MySQL: [`ignore` dan `on_duplicate_key_update`](/guide/query-builder/writes#mysql-writes) sebagai ganti `on conflict`, dan `insert_id` sebagai ganti `returning`.

Dua kasus diserahkan ke server:

- **`cast` ke tipe yang tidak diterima `cast` MySQL.** MySQL menerima `signed`, `unsigned`, `decimal`, `char`, `date`, `datetime`, `time`, `json`, `binary`, `double`, `float`, `real`, dan `year`. `integer`, `bigint`, `varchar(n)`, `numeric`, `boolean`, dan `timestamp` adalah error dari server. Kiseri tidak menulis ulang tipe-tipe itu: ia meneruskan namanya, seperti Kysely, kecuali `text` yang ditulis sebagai `char`.
- **`nulls not distinct` pada index.** Compiler menuliskannya, dan MySQL menolak index-nya.

[Batasan](/guide/limitations#mysql-driver) mencantumkan sisanya.

## Method builder khusus MySQL {#builders}

Builder punya method yang hanya dijalankan MySQL, dan SQLite serta Postgres menolaknya dengan `UnsupportedClause`: `ignore` dan `on_duplicate_key_update` pada insert, `order_by` dan `limit` pada update dan delete ([Insert, update, delete, dan merge](/guide/query-builder/writes#mysql-writes)), `modify_column` dan `add_index` pada `alter_table`, dan `unsigned` pada kolom ([Tabel](/guide/schema/tables#mysql-columns) dan [Index](/guide/schema/indexes#mysql-indexes)).
