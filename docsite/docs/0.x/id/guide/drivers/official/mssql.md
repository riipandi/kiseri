---
title: Driver SQL Server
description: Terhubung ke SQL Server dengan URL atau ADO string, atur pool dan TLS, dan lihat bagaimana paginasi, output, transaksi, error, dan pembatalan bekerja, serta apa yang tidak bisa dijalankan SQL Server.
---

# Driver SQL Server

`kiseri-mssql` menjalankan Kiseri di Microsoft SQL Server. Crate ini punya dialect SQL Server (query compiler, adapter, dan introspector) dan driver di atas `tiberius`, dengan connection pool sendiri. Driver-nya berjalan di tokio.

SQL Server berbicara T-SQL, yang menulis beberapa hal dengan cara lain dari database lain: `limit` menjadi `offset .. rows fetch next .. rows only`, `returning` menjadi `output`, dan identifier ditulis di dalam `[` dan `]`. Compiler menuliskannya untukmu, jadi builder tetap punya satu API di semua database. Apa yang tidak punya sintaks di T-SQL ditolak compiler saat query dikompilasi. Halaman ini membahas keduanya.

## Instalasi {#install}

```toml
[dependencies]
kiseri = "0.8"
kiseri-mssql = "0.8"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

`tiberius` butuh runtime tokio, jadi bangun driver di dalamnya dan pakai di sana. Crate ini punya feature berikut:

- `driver` aktif secara default. Ia membangun `MssqlDriver` dan library yang dibungkusnya. Dengan `default-features = false`, crate-nya hanya dialect: `MssqlDialect::compile_only()` mengompilasi SQL SQL Server, dan tidak ada klien maupun kode C yang dibangun.
- `json`, `uuid`, dan `jiff` menyalakan feature `kiseri` yang bernama sama, dan membuat driver mem-bind dan men-decode nilai-nilai itu: lihat [Nilai](#values).

:::tip TLS mengompilasi library C
TLS driver ini adalah `rustls` di atas `aws-lc-rs`, jadi build pertama mengompilasi `aws-lc-sys` dari C dan butuh compiler C. OpenSSL dan library TLS sistem tidak dibutuhkan. Driver Kiseri lainnya memakai `ring`, yang tidak punya langkah build seperti itu. Kalau program me-link `kiseri-mysql` dengan `tls` dan `kiseri-mssql` sekaligus, driver MySQL memasang `ring` sebagai provider `rustls` untuk seluruh proses saat belum ada yang terpasang: lihat [TLS MySQL](/guide/drivers/official/mysql#tls).
:::

## Versi yang didukung {#supported-versions}

Kiseri mendukung SQL Server 2022 dan 2025, dan CI menjalankan suite SQL Server di keduanya, dalam container Linux. Azure SQL Database mungkin bisa dipakai dan tidak diuji. SQL Server 2019 dan Azure SQL Edge tidak didukung. Daftar versinya ada di [tabel versi yang didukung](/guide/limitations#supported-database-versions).

SQL Server 2019 mungkin paling banyak dipakai, jadi inilah yang rusak di sana. Compiler menulis `is distinct from`, `greatest`, `least`, dan `json_object` seperti di database lain, dan 2019 tidak punya satu pun: masing-masing gagal di server dengan error sintaks atau nama. Mainstream support 2019 berakhir pada akhir Februari 2025.

Hanya login SQL yang didukung. Autentikasi Windows, Kerberos, NTLM, dan Microsoft Entra tidak.

## Terhubung {#connect}

`MssqlDriver::connect(url)` membangun pool dari URL `mssql://` atau ADO string. Panggil di dalam runtime tokio:

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect("mssql://harry:Expecto-Patronum1@db.example.com:1433/hogwarts")?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

ADO string juga bisa, dalam bentuk yang dibaca `tiberius`:

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect(
    "server=tcp:db.example.com,1433;user id=harry;password=Expecto-Patronum1;database=hogwarts",
)?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

Di URL, percent-encode karakter khusus pada nama user, password, dan nama database. Port-nya 1433 kalau URL tidak menyebutnya. URL membaca tiga parameter, dan parameter yang tidak dikenal ditolak, bukan diabaikan, karena `encrypt` yang salah eja tidak boleh mematikan enkripsi tanpa disengaja:

| Parameter | Nilai | Default |
| --- | --- | --- |
| `encrypt` | `true`, `false`, atau `strict` | `true`: lihat [TLS](#tls) |
| `trust_server_certificate` | `true` atau `false` | `false` |
| `application_name` | Nama yang ditampilkan server sebagai `program_name` di `sys.dm_exec_sessions` | Tidak ada |

Dua hal yang perlu diketahui tentang `connect`:

- **Ia malas.** Pool membuka koneksi saat pertama dipakai, jadi host atau password yang salah menggagalkan query pertama, bukan panggilan ini. Host yang tidak terjangkau adalah `Error::Driver`.
- **Statement tidak punya batas waktu sendiri.** `tiberius` punya command timeout 30 detik, dan driver mematikannya: statement berjalan sampai selesai atau dibatalkan. Bungkus query yang harus dibatasi dengan `tokio::time::timeout`, dan lihat [Pembatalan](#cancellation).

Error dan output `Debug` builder tidak pernah memuat connection string, jadi password tidak masuk ke log.

## Pool {#pool}

`MssqlDriver::builder(url)` mengembalikan `MssqlDriverBuilder`. `connect(url)` sama dengan `builder(url).build()`.

| Method | Mengatur | Default |
| --- | --- | --- |
| `max_size(n)` | Jumlah koneksi terbanyak yang dibuka pool. Minimal satu | Dua per CPU logis |
| `wait_timeout(duration)` | Berapa lama query menunggu koneksi bebas sebelum gagal dengan `Error::ConnectionBusy` | 5 detik |

`build()` mengembalikan `Error::Driver` ketika connection string tidak bisa di-parse, tidak ada runtime tokio yang berjalan, atau `max_size` nol. Menunggu selalu punya batas: tidak ada cara menunggu selamanya.

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::builder("mssql://harry:Expecto-Patronum1@db.example.com:1433/hogwarts")
    .max_size(16)
    .wait_timeout(Duration::from_secs(2))
    .build()?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

Koneksi butuh paling lama 5 detik untuk dibuka, dan koneksi yang menganggur 30 detik diuji dengan `select 1` sebelum pool memberikannya, jadi koneksi yang diam-diam mati hanya menghabiskan satu pengujian, bukan query yang menggantung. Driver tidak menyimpan prepared statement: setiap query lewat `sp_executesql`, dan server menyimpan plan-nya berdasarkan teks.

Builder tidak punya method TLS. `tiberius` panik kalau sertifikat tepercaya dan CA bundle diatur bersamaan, jadi TLS hanya diatur oleh connection string.

## TLS {#tls}

TLS wajib secara default. Sertifikat server harus lolos dicek terhadap root tepercaya sistem operasi, dan nama host harus cocok dengannya.

SQL Server membuat sertifikat self-signed untuk dirinya sendiri saat dipasang, dan sistem tidak memercayainya. Koneksi ke server seperti itu gagal dengan error sertifikat sampai kamu memberi tahu driver untuk menerimanya, lewat `trust_server_certificate=true` di URL atau `TrustServerCertificate=true` di ADO string:

```rust
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};

let driver = MssqlDriver::connect(
    "mssql://harry:Expecto-Patronum1@localhost:1433/hogwarts?trust_server_certificate=true",
)?;
let db = Kiseri::new(MssqlDialect::new(driver));
```

Itu mematikan pengecekan sertifikat, jadi tidak ada yang membuktikan siapa yang menjawab, dan mesin di tengah bisa membaca dan mengubah lalu lintasnya. Pakai di jaringan yang kamu kendalikan, seperti container di mesinmu sendiri, bukan lewat internet. Untuk server dengan sertifikat dari otoritas privat, tambahkan root otoritas itu ke root tepercaya sistem operasi.

| URL | Yang terjadi |
| --- | --- |
| Tanpa `encrypt`, atau `encrypt=true` | Seluruh koneksi dienkripsi, dan sertifikat dicek |
| `trust_server_certificate=true` | Koneksi dienkripsi, dan sertifikat apa pun diterima |
| `encrypt=false` | Hanya login yang dienkripsi. Query dan hasilnya melintasi jaringan tanpa enkripsi |
| `encrypt=strict` | Diterima dan diteruskan ke `tiberius`, dan tidak diuji terhadap server yang memaksa TDS 8 |

## Paginasi butuh urutan {#pagination}

T-SQL tidak punya `limit`. Ia punya `offset n rows fetch next m rows only`, dan hanya setelah `order by`. Compiler menulis bentuk itu untuk `limit` dan `offset`, jadi kode builder tidak berubah:

```rust
let query = db
    .select_from("wizard")
    .select(["first_name"])
    .order_by("last_name")
    .limit(10)
    .offset(20)
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select [first_name] from [wizard] order by [last_name] offset @P1 rows fetch next @P2 rows only
[I64(20), I64(10)]
```

Tiga aturan mengikuti dari sintaksnya:

- **`limit` tanpa `offset` menulis `offset 0 rows`.** `offset` adalah bagian dari bentuknya.
- **Query tanpa `order by` mendapat satu yang tidak mengurutkan apa pun.** `limit(10)` saja menulis `order by (select null) offset 0 rows fetch next @P1 rows only`, jadi 10 baris itu adalah yang pertama ditemukan server. Tambahkan `order_by` kalau barisnya penting, seperti di database mana pun.
- **Set operation atau `select distinct` tanpa `order by` mendapat `order by 1`.** SQL Server menolak `order by (select null)` di sana dengan error 104 dan 145, jadi compiler mengurutkan berdasarkan kolom pertama, urutan yang juga tidak kamu minta. Aturan yang sama berlaku di dalam subquery.

`offset` tanpa `limit` menulis `offset .. rows` tanpa `fetch`. `limit(0)` adalah error 10744 dari server, karena `fetch next 0 rows` tidak diperbolehkan.

Placeholder-nya `@P1`, `@P2`, dan seterusnya, nama yang diberikan `tiberius` pada parameternya.

## `returning` adalah `output` {#output}

SQL Server tidak punya `returning`. Ia punya `output`, yang ada di tengah statement dan menyebut tabelnya sebagai `inserted` atau `deleted`. Compiler menulis `output` untuk `returning` pada insert, update, delete, dan merge, jadi kodenya sama seperti di Postgres:

```rust
let query = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])
    .returning(["id", "first_name"])
    .compile()?;
println!("{}", query.sql);

let query = db.update_table("wizard").set("age", 18).and_where("id", "=", 1).returning(["age"]).compile()?;
println!("{}", query.sql);

let query = db.delete_from("wizard").and_where("id", "=", 1).returning_all().compile()?;
println!("{}", query.sql);
```

```text
insert into [wizard] ([first_name], [last_name]) output inserted.[id], inserted.[first_name] values (@P1, @P2)
update [wizard] set [age] = @P1 output inserted.[age] where [id] = @P2
delete from [wizard] output deleted.* where [id] = @P1
```

Insert dan update membaca baris baru (`inserted.`), delete membaca baris lama (`deleted.`), dan `returning_all` menjadi `inserted.*` atau `deleted.*`. Kualifier tabel pada kolom dibuang, karena `output` hanya menerima dua prefiks itu. Merge menulis `inserted.`, jadi baris yang dihapus merge terbaca sebagai NULL.

SQL Server menolak `output` pada tabel yang punya trigger aktif, dengan error 334. Tabel yang punya trigger butuh statement tanpa `returning`, lalu query kedua untuk membaca key-nya:

```rust
let error = db
    .insert_into("wizard")
    .values([("first_name", "Ron".into()), ("last_name", "Weasley".into())])
    .returning(["id"])
    .execute()
    .await
    .unwrap_err();
println!("{error}");
```

```text
database error: error 334 (state 1, class 16): The target table 'wizard' of the DML statement cannot have any enabled triggers if the statement contains an OUTPUT clause without INTO clause.
```

`insert_id` selalu `None` di SQL Server, karena server tidak melaporkan key per statement. Baca key yang dibuat lewat `returning`.

## Tabel dan tipe kolom {#schema}

Schema builder menulis T-SQL, dan nama tipe yang portabel dipetakan ke tipe SQL Server:

| Kamu menulis | Kolomnya |
| --- | --- |
| `boolean` | `bit` |
| `uuid` | `uniqueidentifier` |
| `text` dan `json` | `nvarchar(max)` |
| `timestamp` | `datetime2` |
| `timestamptz` | `datetimeoffset` |

Nama lain diteruskan apa adanya. Daftar tipe yang diterima juga memuat `nvarchar(n)`, `nvarchar(max)`, `varchar(max)`, `bit`, `uniqueidentifier`, `datetime2`, dan `datetimeoffset`. `nvarchar` polos ditolak, karena T-SQL memberinya satu karakter di kolom.

```rust
let query = db
    .schema()
    .create_table("spell")
    .add_column_with("id", "integer", |col| col.primary_key())
    .add_column_with("name", "text", |col| col.not_null())
    .add_column_with("forbidden", "boolean", |col| col.not_null().default_to(false))
    .add_column("book_id", "uuid")
    .add_column("learned_at", "timestamp")
    .compile()?;
println!("{}", query.sql);
```

```text
create table [spell] ([id] integer primary key, [name] nvarchar(max) not null, [forbidden] bit default 0 not null, [book_id] uniqueidentifier, [learned_at] datetime2)
```

Tiga kebiasaan SQL Server lainnya:

- **Kolom identity ditulis mentah.** Builder menolak `generated .. as identity`, bentuk Postgres. Tulis tipenya sebagai `sql::raw("int identity")`, dan baca key-nya kembali dengan `returning`. Kolom identity tidak menerima key eksplisit kecuali statement-nya dibungkus `set identity_insert`.
- **`alter table` tidak punya kata kunci `column`.** Compiler menulis `add [colour] nvarchar(40)` dan `alter column [name] nvarchar(200)`, yang diterima T-SQL. Bentuk yang tidak punya sintaks di T-SQL (`set not null`, `drop not null`, `set default`, `drop default`, `rename column`, dan `rename to`) tidak ditolak: server menjawab dengan error sintaks. Rename adalah panggilan `sp_rename`, yang kamu tulis sebagai SQL mentah.
- **`drop column` gagal pada kolom yang punya default constraint.** SQL Server meminta constraint-nya dihapus dulu, dan builder tidak menyebut namanya.

## Yang tidak bisa dijalankan SQL Server {#limits}

Compiler menolak klausa yang tidak punya sintaks di T-SQL saat query dikompilasi, dengan `Error::UnsupportedClause` yang menyebut "SQL Server", dan tidak menunggu server menolaknya. Yang ditolak:

- upsert: `on conflict`, `on constraint`, `insert ignore`, `on duplicate key update`, `replace into`, dan bentuk `insert or` milik SQLite. Pakai `merge_into`, yang dijalankan SQL Server, atau update dan insert dalam satu transaksi;
- row lock: `for update`, `for share`, `for key share`, dan `skip locked`;
- `materialized` pada common table expression, join `lateral`, `filter (where ..)` pada aggregate, `between symmetric`, `intersect all`, `except all`, dan `distinct on`;
- `deferrable` pada constraint, `unsigned` pada kolom, `generated .. as identity`, dan kolom generated stored;
- path JSON dan rantai operator, serta format `explain`;
- `order by` dan `limit` pada `update` atau `delete`, serta `update` atau `delete` atas beberapa tabel;
- `modify column` dan `add index` di dalam `alter table`;
- `if not exists` pada `create table` dan `create index`. `drop index if exists` berjalan.

```rust
let error = db
    .insert_into("house")
    .values([("id", 2.into()), ("name", "Slytherin".into())])
    .on_conflict(|conflict| conflict.column("id").do_nothing())
    .compile()
    .unwrap_err();
println!("{error}");
```

```text
SQL Server cannot run `on conflict`
```

`merge` diakhiri `;` yang dibutuhkan T-SQL. SQL Server juga membaca statement kedua di query mentah, tempat driver lain menolaknya, karena T-SQL memisahkan statement dengan kata kunci selain `;`, dan tidak ada pemindaian teks yang bisa menemukan semua kasus. SQL mentah hanya menerima teks tepercaya, seperti di semua tempat di Kiseri.

Beberapa bentuk tidak punya klausa untuk menolaknya, jadi sampai ke server dan gagal di sana: `then do nothing` di merge, kolom generated tanpa `stored`, dan `explain` tanpa format.

[Keterbatasan](/guide/limitations#mssql-driver) memuat sisanya.

## Transaksi {#transactions}

Transaksi menerima isolation level, dan driver selalu mengirimnya saat `begin`: read committed kalau kamu tidak menyebut apa pun. SQL Server menyimpan level itu di session setelah transaksi berakhir, jadi driver mengembalikannya ke read committed saat commit, rollback, dan drop, dan koneksi yang dipakai ulang tidak pernah mewarisi level. `Snapshot` butuh database yang mengizinkannya (`alter database .. set allow_snapshot_isolation on`).

Snippet ini menjalankan transaksi di level snapshot dan membaca kembali levelnya dari server:

```rust
use kiseri::driver::IsolationLevel;
use kiseri::sql;

let level = db
    .transaction()
    .set_isolation_level(IsolationLevel::Snapshot)
    .execute(async |trx| {
        sql::raw("select cast(transaction_isolation_level as bigint) as level from sys.dm_exec_sessions where session_id = @@spid")
            .execute(trx)
            .await
    })
    .await?;
println!("{}", level[0].get::<i64>("level")?);
```

```text
5
```

Angkanya: 1 read uncommitted, 2 read committed, 3 repeatable read, 4 serializable, dan 5 snapshot.

SQL Server tidak punya transaksi read only, jadi access mode diabaikan. `XACT_ABORT` tetap mati, default server, jadi statement yang gagal membiarkan transaksi tetap terbuka dan statement berikutnya bisa berjalan, seperti di Kysely. Deadlock berbeda: server memilih korban (error 1205) dan mengakhiri transaksinya sendiri. Driver mencatatnya, jadi `commit` berikutnya adalah `Error::TransactionAborted`, dan koneksinya ditutup, bukan dikembalikan ke pool.

Tidak seperti MySQL, DDL bersifat transaksional di SQL Server: `create table` di dalam transaksi ikut di-rollback.

### Savepoint {#savepoints}

Savepoint bekerja, dan T-SQL mengejanya dengan cara lain. `savepoint` menjadi `save transaction`, dan `rollback_to_savepoint` menjadi `rollback transaction`. T-SQL menghabiskan savepoint saat kamu rollback ke sana, jadi driver menyimpannya lagi tepat sesudahnya, dan kamu bisa rollback ke nama yang sama dua kali. `release_savepoint` tidak punya statement T-SQL, jadi tidak mengirim apa pun dan berhasil. Nama yang lebih dari 32 karakter gagal di server dengan error 103.

```rust
let trx = db.start_transaction().execute().await?;
trx.insert_into("house").values([("id", 3.into()), ("name", "Ravenclaw".into())]).execute_result().await?;
trx.savepoint("sorted").await?;
trx.insert_into("house").values([("id", 4.into()), ("name", "Hufflepuff".into())]).execute_result().await?;
trx.rollback_to_savepoint("sorted").await?;
trx.insert_into("house").values([("id", 5.into()), ("name", "Slytherin".into())]).execute_result().await?;
trx.rollback_to_savepoint("sorted").await?;
trx.release_savepoint("sorted").await?;
trx.commit().await?;

let houses = db.select_from("house").select(["name"]).order_by("id").execute().await?;
let names: Vec<String> = houses.iter().map(|house| house.get::<String>("name")).collect::<Result<_, _>>()?;
println!("{names:?}");
```

```text
["Gryffindor", "Ravenclaw"]
```

## Nilai {#values}

Parameter di-bind sebagai parameter `sp_executesql` bertipe, dan kolom di-decode menurut tipe yang dilaporkan server. Statement tanpa parameter dikirim tanpa `@params`, karena SQL Server menolak `create trigger` di dalam `sp_executesql` yang berparameter. Tabel-tabel ini dipakai snippet sesudahnya:

```sql
create table house (id int primary key, name nvarchar(100) not null constraint uq_house_name unique);
create table wizard (
  id int identity primary key,
  first_name nvarchar(100) not null,
  last_name nvarchar(100) not null,
  house_id int,
  age tinyint,
  constraint fk_wizard_house foreign key (house_id) references house (id)
);
create table letter (
  id int primary key,
  body nvarchar(max),
  owl uniqueidentifier,
  written_on date,
  delivered_at datetimeoffset(6),
  postage decimal(10, 2),
  sealed bit
);
```

| Yang kamu bind | Dikirim sebagai |
| --- | --- |
| Integer | `bigint` |
| `f64` | `float(53)`. NaN dan infinity ditolak, karena SQL Server tidak punya nilai seperti itu |
| `bool` | `bit` |
| `String` | `nvarchar(4000)`, atau `nvarchar(max)` di atas 4000 byte |
| `Vec<u8>` | `varbinary(8000)`, atau `varbinary(max)` di atasnya |
| `serde_json::Value` (`json`) | Teks JSON di `nvarchar` |
| `uuid::Uuid` (`uuid`) | `uniqueidentifier` |
| Nilai `jiff` (`jiff`) | `date`, `time(7)`, `datetime2(7)`, dan `datetimeoffset(7)` pada offset 0 |
| `Value::Null` | Null `nvarchar(4000)` |

| Kolomnya | Di-decode menjadi |
| --- | --- |
| `bit` | `Value::Bool` |
| `tinyint` sampai `bigint` | `Value::I64` |
| `real`, `float` | `Value::F64` |
| `decimal`, `numeric`, `money`, `smallmoney` | Teks eksaknya, dengan skala kolom (empat angka untuk `money`), karena `Value` tidak punya tipe desimal. Baca dengan `get::<String>` |
| `char`, `varchar`, `nchar`, `nvarchar`, `text`, `xml` | `Value::Text` |
| `binary`, `varbinary`, `image` | `Value::Bytes` |
| `uniqueidentifier` | `Value::Uuid` dengan feature `uuid`, dan teks berhubung tanpanya |
| `date`, `time`, `datetime2`, `datetime`, `smalldatetime` (`jiff`) | `Value::Date`, `Value::Time`, dan `Value::DateTime` |
| `datetimeoffset` (`jiff`) | `Value::Timestamp` |

SQL Server menyimpan JSON sebagai teks di `nvarchar`, jadi nilai JSON kembali sebagai `Value::Text`. Tanpa feature `jiff`, kolom tanggal atau waktu adalah `Error::Decode` yang menyebut nama feature-nya.

`Value::Null` adalah null `nvarchar(4000)`, dan SQL Server mengonversinya ke semua tipe kolom kecuali `binary`, `varbinary`, dan `image`, tempat ia menjadi error 257. Untuk menulis null ke kolom seperti itu, pakai `cast(null as varbinary(max))` di SQL mentah.

Snippet ini berjalan dengan feature `json`, `uuid`, dan `jiff` aktif. Ia membuat tabelnya dulu, dengan `run_statement`, helper dari [Skema untuk dicoba](/guide/running-queries#a-schema-to-run-against):

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_mssql::{MssqlDialect, MssqlDriver};
use serde_json::json;
use uuid::Uuid;

let driver = MssqlDriver::connect("mssql://harry:Expecto-Patronum1@db.example.com:1433/hogwarts")?;
run_statement(&driver, "create table house (id int primary key, name nvarchar(100) not null constraint uq_house_name unique)").await?;
run_statement(
    &driver,
    "create table wizard (id int identity primary key, first_name nvarchar(100) not null, last_name nvarchar(100) not null, house_id int, age tinyint, constraint fk_wizard_house foreign key (house_id) references house (id))",
)
.await?;
run_statement(
    &driver,
    "create table letter (id int primary key, body nvarchar(max), owl uniqueidentifier, written_on date, delivered_at datetimeoffset(6), postage decimal(10, 2), sealed bit)",
)
.await?;
let db = Kiseri::new(MssqlDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("age", 17.into())])
    .returning(["id", "first_name"])
    .execute()
    .await?;
println!("{} {}", harry[0].get::<i64>("id")?, harry[0].get::<String>("first_name")?);

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("id", 1.into()),
        ("body", json!({"to": "Harry Potter", "from": "Hogwarts"}).into()),
        ("owl", owl.into()),
        ("written_on", date(1991, 7, 30).into()),
        ("delivered_at", delivered_at.into()),
        ("postage", "1.50".into()),
        ("sealed", true.into()),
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
1 Harry
[I64(1), Text("{\"from\":\"Hogwarts\",\"to\":\"Harry Potter\"}"), Uuid(6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c), Date(1991-07-30), Timestamp(1991-07-31T07:30:05Z), Text("1.50"), Bool(true)]
```

Key JSON kembali dalam urutan yang ditulis `serde_json`, yaitu alfabetis. Kolom `postage` adalah `decimal(10, 2)`, jadi terbaca sebagai teks `1.50`.

## Error {#errors}

Error dari server adalah `Error::Database`, dan `DatabaseError::code()` adalah nomor error sebagai teks, misalnya `"2627"`, nomor yang ditampilkan tool SQL Server sendiri. `MssqlError` juga punya state dan class (tingkat keparahan), lewat `as_any()`: `state()` dan `class()`.

| `kind()` | Nomor error |
| --- | --- |
| `UniqueViolation` | 2627, 2601 |
| `NotNullViolation` | 515 |
| `ForeignKeyViolation` | 547 pada constraint `FOREIGN KEY` atau `REFERENCE` |
| `CheckViolation` | 547 pada constraint `CHECK` |
| `Other` | Nomor lainnya |

Error 547 mencakup kedua jenis constraint, jadi jenisnya dibaca dari kata di pesan. `constraint()` dan `table()` juga dibaca dari pesan. Statement yang dibunuh server (error 596) adalah `Error::Cancelled`, dan kegagalan koneksi adalah `Error::Driver`.

Pesan duplicate key menyebut nilai yang bentrok, yang bisa berupa data pribadi, jadi `MssqlError` memotong kalimat itu dan semua sesudahnya. Pesan dalam bahasa yang tidak dikenal driver diganti dengan teks tetap karena alasan yang sama. Pesan lain masih bisa mengutip nilai yang gagal dikonversi server, jadi perlakukan teks error sebagai data sensitif.

```rust
let duplicate = db
    .insert_into("house")
    .values([("id", 9.into()), ("name", "Gryffindor".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{duplicate}");
if let kiseri::Error::Database(database) = &duplicate {
    println!("{:?} {:?} {:?} {:?}", database.kind(), database.code(), database.constraint(), database.table());
}

let orphan = db
    .insert_into("wizard")
    .values([("first_name", "Draco".into()), ("last_name", "Malfoy".into()), ("house_id", 99.into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{orphan}");
```

```text
database error: error 2627 (state 1, class 14): Violation of UNIQUE KEY constraint 'uq_house_name'. Cannot insert duplicate key in object 'dbo.house'.
UniqueViolation Some("2627") Some("uq_house_name") Some("house")
database error: error 547 (state 0, class 16): The INSERT statement conflicted with the FOREIGN KEY constraint "fk_wizard_house". The conflict occurred in database "kiseri_test", table "dbo.house", column 'id'.
```

## Pembatalan {#cancellation}

`tiberius` tidak cancel-safe, dan tidak bisa membatalkan statement setelah future-nya di-drop. Jadi setiap statement berjalan di task runtime tokio yang memegang koneksinya, dan future atau stream yang di-drop meninggalkan task itu sementara pembersihan mengikuti cancel strategy:

- `CancelQuery`, default-nya, dan `KillSession` sama-sama mengirim `KILL <session id>` dari koneksi kedua dan menutup koneksi yang dibatalkan. SQL Server tidak punya `KILL QUERY`, dan tidak bisa menghentikan satu statement sambil mempertahankan session-nya. Server me-rollback transaksi terbuka milik session itu.
- `IgnoreQuery` menunggu statement selesai, me-rollback transaksi yang terbuka, dan mengembalikan koneksi ke pool.

`KILL` butuh izin `ALTER ANY CONNECTION`, yang dimiliki anggota `sysadmin` atau `processadmin`. Tanpa izin itu `KILL` gagal, driver tetap menutup koneksinya, dan server menghentikan statement saat ia berikutnya menulis ke socket yang tertutup.

Query ini menunggu tiga puluh detik di server. Timeout men-drop future-nya setelah 300 milidetik, dan server mengakhiri penantiannya:

```rust
use std::time::Duration;

use kiseri::sql;

let outcome = tokio::time::timeout(Duration::from_millis(300), sql::raw("waitfor delay '00:00:30'").execute(&db)).await;
println!("timed out: {}", outcome.is_err());

let houses = db.select_from("house").select(["name"]).execute().await?;
println!("the next query ran: {} houses", houses.len());
```

```text
timed out: true
the next query ran: 2 houses
```

Lihat [Pembatalan](/guide/operations/cancellation#sql-server).

Stream baris membaca hasil seiring server mengirimnya, jadi konsumen yang tersendat menahan koneksi, dan lock-nya, selama itu.

## Migrasi {#migrations}

DDL bersifat transaksional di SQL Server, jadi migrasi yang gagal di tengah tidak meninggalkan apa pun, seperti di Postgres dan DuckDB. Migrator mengambil lock-nya dengan `sp_getapplock` pada session, mencobanya setiap 100 milidetik, dan melepasnya dengan `sp_releaseapplock`. Run yang koneksinya tertutup ikut melepas lock-nya. Nama lock-nya `kiseri_migration_<nama database>`, jadi dua tabel migrasi di satu database berbagi satu lock.

T-SQL tidak punya `create table if not exists`, jadi migrator mencari tabelnya dulu dan membuatnya tanpa klausa itu. Kolom `executed_at` tabelnya bertipe `datetime2`.

Statement mentah yang mengatur opsi session, membuat tabel sementara, atau mengambil application lock meninggalkannya di koneksi pool, karena `tiberius` tidak bisa me-reset koneksi. Simpan statement seperti itu di dalam satu migrasi.

## Perintah `kiseri` {#cli}

`kiseri-cli` menjangkau SQL Server lewat feature `mssql`-nya, yang aktif secara default, jadi arsip rilis, formula Homebrew, dan image Docker membawanya. URL `mssql://` memilihnya:

```sh
kiseri --database-url 'mssql://harry:Expecto-Patronum1@localhost:1433/hogwarts?trust_server_certificate=true' migration:run
```

- CLI hanya menerima bentuk URL. ADO string tidak punya `://`, jadi dicetak sebagai `<hidden>` dan bukan bentuk CLI.
- TLS diatur oleh `encrypt` dan `trust_server_certificate` di URL. CLI tidak punya opsi file sertifikat untuk SQL Server.
- `database:create` menjalankan `create database` di database `master` server, jadi login yang database default-nya adalah database yang sedang dibuat tetap bisa terhubung. `database:drop` menolak `master`, `model`, `msdb`, dan `tempdb`, mengakhiri session lain dengan `alter database .. set single_user with rollback immediate`, lalu menghapus database. Drop yang gagal setelah itu meninggalkan database dalam mode single-user, dan `database:drop` berikutnya membersihkannya.
- `migration:fresh` menghapus foreign key tiap tabel lebih dulu, karena SQL Server tidak punya `cascade`, lalu view dan tabel satu per satu.
- `migration:reset`, `migration:fresh`, `database:drop`, dan `database:reset` meminta nama database sebelum berjalan terhadap host selain `localhost` atau alamat loopback, seperti di MySQL.
- `schema:generate` menulis setiap kolom SQL Server sebagai `kiseri::Value`.

Lihat [Konfigurasi](/guide/cli/configuration#the-database-url).

## Batasan yang diketahui {#known-limits}

- **Hanya SQL Server 2022 dan 2025.** Di 2019, `is distinct from`, `greatest`, `least`, dan `json_object` gagal.
- **Hanya login SQL.** Tidak ada autentikasi Windows, Kerberos, NTLM, atau Entra.
- **TLS membangun kode C.** `aws-lc-rs` milik driver butuh compiler C.
- **Tabel dengan trigger menolak `returning`** (error 334).
- **Tidak ada upsert.** `on conflict` dan sejenisnya ditolak. Pakai `merge_into`.
- **`limit` tanpa `order by` tidak berurutan.** Compiler menambahkan `order by (select null)`, dan `limit(0)` adalah error 10744 dari server.
- **Beberapa bentuk `alter table` sampai ke server dan gagal di sana:** `set` dan `drop` pada `not null` dan `default`, serta rename.
- **Tidak ada `top`, `fetch`, table hint, dan `output .. into`** di API Kiseri.
- **`KILL` butuh `ALTER ANY CONNECTION`.** Login tanpa izin itu tetap ditutup koneksinya, dan statement berjalan sampai server menyadarinya.
- **Koneksi pool menyimpan apa yang diatur SQL mentah di sana.** `tiberius` tidak bisa me-reset koneksi.
- **Windows tidak diuji.**
