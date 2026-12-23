---
title: Driver Postgres
description: Terhubung ke Postgres, pilih runtime dan pengaturan pool, aktifkan TLS, dan lihat bagaimana nilai di-bind dan di-decode.
---

# Driver Postgres

`PostgresDriver` berjalan di `tokio-postgres`, dengan connection pool sendiri. Semua layanan runtime async diambil dari nilai `Runtime` yang kamu pilih: menjalankan task, tidur, dan membuka socket. Tokio dan smol disertakan di crate ini, di balik feature, dan runtime lain bisa mengimplementasikan trait-nya. Driver Postgres tidak butuh runtime tokio di dalam proses kecuali kamu memilih tokio.

## Versi yang didukung {#supported-versions}

Kiseri mendukung Postgres 17 dan yang lebih baru, dan CI menjalankan suite Postgres di 17, 18, dan 19. Rentangnya adalah major stabil saat ini dan paling banyak tiga major ke belakang, tidak pernah di bawah 17, sehingga naik ketika major baru terbit. Server yang lebih lama mungkin bisa menjalankan query biasa, tetapi tidak diuji, dan `merge_into` dengan `returning` gagal di dalamnya.

## Terhubung

`PostgresDriver::connect(url)` membangun pool di tokio dari URL koneksi, atau dari bentuk key-value yang diterima `tokio-postgres`. Ia butuh feature `runtime-tokio`, yang aktif secara default, dan runtime tokio untuk berjalan:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

Dua hal yang perlu diketahui tentang `connect`:

- **Ia malas.** Pool membuka koneksi saat pertama dipakai, jadi host atau password yang salah menggagalkan query pertama, bukan panggilan ini. Host yang tidak terjangkau adalah `Error::Driver`.
- **Ia tidak memakai TLS.** Setiap query dan hasil melintasi jaringan tanpa enkripsi. Pakai `connect` untuk jaringan lokal atau yang tepercaya, dan builder di bawah untuk yang lain.

## Memilih runtime dan pengaturan pool

`PostgresDriver::builder(url)` mengembalikan `PostgresDriverBuilder`. `connect(url)` sama dengan `builder(url).runtime(TokioRuntime::new()).build()`.

| Method | Mengatur | Default |
| --- | --- | --- |
| `runtime(runtime)` | `Runtime` yang menjalankan task, mengatur waktu tunggu, dan membuka socket. Wajib, kecuali kamu memakai `connect` | Tidak ada |
| `max_size(n)` | Jumlah koneksi terbanyak yang dibuka pool. Minimal satu | Dua per CPU logis |
| `wait_timeout(duration)` | Berapa lama query menunggu koneksi bebas sebelum gagal dengan `Error::ConnectionBusy` | 5 detik |
| `connect_timeout(duration)` | Berapa lama satu percobaan membuka koneksi ke satu host, termasuk pencarian nama, TLS, dan login | 5 detik |
| `statement_cache_size(n)` | Berapa banyak prepared statement yang disimpan setiap koneksi. `0` mematikan cache | 100 |
| `health_check_after(duration)` | Berapa lama koneksi menganggur sebelum checkout berikutnya mengujinya dengan query kosong. `None` tidak pernah menguji | 30 detik |
| `transaction_pooler(bool)` | Apakah server adalah [pooler dalam transaction mode](#transaction-pooler) | Mati, kecuali untuk host pooled [Neon](/guide/drivers/official/neon) dengan feature `neon` |
| `tls(connector)` | Connector TLS. Butuh feature `tls` | Tanpa TLS, kecuali untuk host [Neon](/guide/drivers/official/neon) dengan feature `neon` |

`build()` mengembalikan `Error::Driver` ketika URL tidak bisa di-parse, runtime belum diatur, atau `max_size` nol.

Kedua timeout selalu berupa `Duration` yang terbatas. Tidak ada cara menunggu selamanya: pool yang macet menggagalkan pemanggilnya, bukan membuat mereka menggantung.

Di tokio, dengan pool dan timeout diatur:

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")
    .runtime(TokioRuntime::new())
    .max_size(16)
    .wait_timeout(Duration::from_secs(2))
    .connect_timeout(Duration::from_secs(10))
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

`TokioRuntime::new()` mengingat runtime tokio yang aktif saat kamu memanggilnya, sehingga transaksi yang di-drop di thread lain tetap mendapat rollback-nya. Bangun driver di dalam runtime, atau berikan handle dengan `TokioRuntime::from_handle`.

Di smol, aktifkan `runtime-smol` dan pilih `SmolRuntime`. Ia tidak butuh runtime tokio: ia berjalan di `async-io` dan memberi setiap task latar belakang thread tersendiri. Contoh ini berjalan di `async_io::block_on`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, SmolRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")
    .runtime(SmolRuntime::new())
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
let houses = async_io::block_on(db.select_from("house").select("name").execute())?;
```

Conformance suite yang memeriksa perilaku driver berjalan di kedua runtime, jadi query, transaksi, pembatalan, dan migration berperilaku sama di masing-masing.

## Prepared statement {#prepared-statements}

Setiap koneksi di pool menyimpan statement yang disiapkannya, berdasarkan teks SQL, sehingga statement yang dijalankan lagi melewati round trip prepare. Di server lokal, select yang berulang butuh 147 sampai 188 mikrodetik dengan cache dan 296 sampai 310 tanpanya. Ketika cache penuh, statement yang paling lama tidak dipakai ditutup di server, jadi koneksi tidak pernah menyimpan lebih dari `statement_cache_size` statement. Matikan cache dengan `statement_cache_size(0)` hanya untuk pooler yang tidak melacak prepared statement: PgBouncer sebelum 1.21, atau dengan `max_prepared_statements = 0`.

Perubahan schema bisa membuat server menolak statement yang ada di cache: `select *` pada tabel yang mendapat kolom baru gagal dengan SQLSTATE `0A000` ("cached plan must not change result type"). Driver membuang statement itu dari cache dan, untuk query di luar transaksi, menyiapkannya lagi dan menjalankannya sekali lagi, sehingga pemanggil tidak melihat error. Di dalam transaksi, kegagalan itu menggugurkan transaksi, seperti statement gagal lainnya, dan run berikutnya menyiapkan dari awal. Stream juga mengembalikan error-nya. Statement schema, atau statement raw yang tidak mengembalikan kolom, mengosongkan cache koneksi yang menjalankannya, jadi [migration](/guide/migrations) tidak meninggalkan koneksinya sendiri dengan statement yang usang.

## Di belakang transaction pooler {#transaction-pooler}

PgBouncer dengan `pool_mode = transaction`, dan pooler sejenisnya, menyerahkan koneksi server ke client lain setelah setiap transaksi. Beri tahu driver kalau ia terhubung ke pooler seperti itu:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:6432/hogwarts")
    .runtime(TokioRuntime::new())
    .transaction_pooler(true)
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

Tanpa pengaturan ini, men-drop sebuah query bisa membatalkan atau mengakhiri query client lain, karena driver mengirim sinyal ke proses server yang saat itu sudah melayani client lain. Dengan pengaturan ini:

- **Query yang di-drop** dibatalkan dengan permintaan yang diarahkan pooler ke query itu, lalu koneksi ke pooler ditutup. `KillSession` sama dengan `CancelQuery`, karena session-nya milik pooler.
- **Migration ditolak.** Setiap operasi `Migrator` selain `status` gagal dengan `MigrationError::NoSession` sebelum terhubung, karena lock migration butuh session sendiri. Jalankan migration lewat koneksi langsung.
- **Perubahan schema** tidak membuat query terus gagal. Pooler berbagi prepared statement berdasarkan teks SQL, jadi statement yang usang akan terus gagal dengan `0A000`. Driver menyiapkan lagi query itu dengan komentar di akhirnya. Query atau stream di luar transaksi berhasil pada panggilan pertama, dan yang di dalam transaksi gagal satu kali.

:::warning Sebutkan kolom dari tabel yang bisa berubah
Setelah session lain mengganti sebuah kolom dengan kolom bertipe sama, `select *` bisa mengembalikan nilai kolom baru dengan nama lama. Sebutkan nama kolom di query, maka server menolak kolom yang sudah dihapus.
:::

State di session tidak bertahan antar transaksi: tabel sementara, `set`, atau advisory lock di session bisa hilang pada statement berikutnya, juga di dalam `Kiseri::connection`. Kerjakan semuanya dalam satu transaksi, atau hubungi database secara langsung.

Host pooled [Neon](/guide/drivers/official/neon) menyalakan pengaturan ini sendiri dengan feature `neon`. Untuk perintah `kiseri`, atur [`transaction_pooler`](/guide/cli/configuration#transaction-pooler) di `kiseri.toml`.

## Koneksi menganggur dan mati {#idle-and-dead-connections}

Pengaturan TCP pada connection string sampai ke socket di kedua runtime: `keepalives` (aktif secara default; `0` mematikannya), `keepalives_idle` (2 jam secara default), `keepalives_interval`, `keepalives_retries`, dan `tcp_user_timeout` (hanya Linux dan Android). Pengaturan yang tidak punya opsi di platform dilewati. Unix socket tidak punya pengaturan TCP.

```text
postgres://hermione:crookshanks@db.example.com:5432/hogwarts?keepalives_idle=60&keepalives_interval=10&keepalives_retries=3
```

Keepalive tidak membantu koneksi yang duduk di pool ketika firewall membuang mapping-nya, dan butuh beberapa menit untuk menyadarinya. Karena itu koneksi yang menganggur selama `health_check_after` mendapat query kosong sebelum pool menyerahkannya, dan query itu harus dijawab dalam `connect_timeout`. Koneksi yang gagal dalam pengecekan ditutup dan yang baru menggantikannya, jadi link yang mati tanpa reset hanya memakan satu timeout, bukan query pertama yang menggantung. Pengecekannya satu round trip, dan mencakup Unix socket juga. `health_check_after(None)` mematikannya. Waktu menganggur dihitung dari checkout terakhir koneksi, jadi koneksi yang sempat dipakai beberapa saat bisa dicek sekali lebih banyak dari yang perlu.

```rust
use std::time::Duration;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};

let driver = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")
    .runtime(TokioRuntime::new())
    .statement_cache_size(50)
    .health_check_after(Some(Duration::from_secs(10)))
    .build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

## Runtime lain {#another-runtime}

Runtime di luar daftar mengimplementasikan `Runtime`, empat method yang mengembalikan boxed future. `Socket::new` membungkus stream runtime-mu kalau mengimplementasikan `AsyncRead` dan `AsyncWrite` milik tokio (sebuah adapter melakukannya untuk runtime dengan stream `futures-io`, dan `SmolRuntime` adalah salah satunya). Sketsa ini memakai tipe tokio di tempat tipe milik runtime-mu sendiri:

```rust
use std::io;
use std::path::Path;
use std::time::Duration;

use kiseri::driver::BoxFuture;
use kiseri_postgres::{Runtime, Socket, TcpOptions};

#[derive(Debug)]
struct Owlery;

impl Runtime for Owlery {
    // Run a background task, here a connection's I/O. Drop it if you cannot: the driver closes a
    // connection whose cleanup task never ran.
    fn spawn(&self, task: BoxFuture<'static, ()>) {
        tokio::spawn(task);
    }

    // The driver races this against a connection attempt and against the wait for a free connection.
    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(duration))
    }

    // Try each address the name resolves to. Turn Nagle's algorithm off, apply what you can of
    // `options` (keepalive, its idle time, interval, and retries, and the user timeout, all read
    // from the connection string), and record the peer so a cancel request goes to the server
    // that answered.
    fn connect_tcp<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        options: &'a TcpOptions,
    ) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move {
            let stream = tokio::net::TcpStream::connect((host, port)).await?;
            stream.set_nodelay(true)?;
            let _keepalive = (options.keepalive(), options.keepalive_idle());
            let peer = stream.peer_addr()?;
            Ok(Socket::new(stream).with_peer_addr(peer))
        })
    }

    // Return `io::ErrorKind::Unsupported` where you have no Unix sockets.
    fn connect_unix<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move { Ok(Socket::new(tokio::net::UnixStream::connect(path).await?)) })
    }
}
```

Lalu `PostgresDriver::builder(url).runtime(Owlery).build()?`. Driver menyimpan runtime sebagai `Arc<dyn Runtime>`, jadi harus `Send + Sync + 'static`.

## TLS {#tls}

Untuk database Neon, [feature `neon`](/guide/drivers/official/neon) sudah membawa connector, jadi kamu bisa melewati bagian ini. Untuk server lain, aktifkan feature `tls` pada `kiseri-postgres` dan berikan connector ke builder dari crate yang mengimplementasikan `tokio_postgres::tls::MakeTlsConnect` untuk `Socket` milik driver: `postgres-native-tls` dan `tokio-postgres-rustls` keduanya bisa. Feature ini mati secara default karena trait connector berada di balik feature `runtime` milik `tokio-postgres` sendiri, yang mengompilasi modul `net` dan `time` tokio. Ia tidak memulai runtime tokio, tetapi build tanpa TLS menjaga tokio hanya pada trait I/O dan `sync`.

```toml
kiseri-postgres = { version = "0.7", features = ["tls"] }
postgres-native-tls = "0.6"
native-tls = "0.2"
```

Contoh ini memakai `native-tls` dan `postgres-native-tls`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};
use postgres_native_tls::MakeTlsConnector;

let connector = native_tls::TlsConnector::builder().build().unwrap();
let driver = PostgresDriver::builder(
    "postgres://hermione:crookshanks@db.example.com:5432/hogwarts?sslmode=require",
)
.runtime(TokioRuntime::new())
.tls(MakeTlsConnector::new(connector))
.build()?;
let db = Kiseri::new(PostgresDialect::new(driver));
```

- **Atur `sslmode=require`.** Mode default adalah `prefer`, yang memakai TLS hanya kalau server menawarkannya. Server yang menjawab "tidak" pada permintaan TLS, atau mesin di tengah yang menjawab mewakilinya, membuat driver melanjutkan tanpa enkripsi, dan tidak ada yang gagal. Dengan `require`, server tanpa TLS adalah error. Connector yang menentukan seberapa ketat sertifikat diperiksa (nama host, root yang dipercaya).
- Connector diminta membuat sesi TLS dengan `host` dari connection string, juga ketika `hostaddr` memberi alamat yang dituju, sehingga sertifikat diperiksa terhadap nama.
- Connector yang sama mengamankan permintaan cancel yang dikirim oleh [pool yang penuh](/guide/operations/cancellation#postgres), seperti pool berisi satu. Driver yang dibangun tanpa `tls` mengirim permintaan itu tanpa enkripsi.

## Mem-bind nilai berdasarkan tipe server

Parameter di-bind sebagai tipe yang dilaporkan server untuknya, sehingga satu nilai Rust bisa sampai ke beberapa tipe kolom. Nilai yang tidak cocok adalah `Error::Driver` yang membawa alasannya sebagai source.

| Yang kamu bind | Sampai ke |
| --- | --- |
| `i64` dan integer yang lebih kecil | `int2`, `int4`, `int8`, `oid` dengan pemeriksaan rentang, `float4` dan `float8` ketika integernya tepat, dan `numeric` |
| `f64` | `float4` (kalau muat), `float8`, dan `numeric` |
| `String` | Setiap tipe teks (`text`, `varchar`, dan seterusnya), dan enum |
| `bool` | `bool` |
| `Vec<u8>` | `bytea` |
| `serde_json::Value` (`json`) | `json` dan `jsonb` |
| `uuid::Uuid` (`uuid`) | `uuid` |
| `jiff::civil::Date`, `Time`, `DateTime`, `jiff::Timestamp` (`jiff`) | `date`, `time`, `timestamp`, dan `timestamptz` |

Teks tidak bisa di-bind ke kolom `numeric`: bind float atau integer sebagai gantinya. Setiap tipe `jiff` hanya bisa di-bind ke tipe Postgres miliknya sendiri: `Date` tidak bisa di-bind ke `timestamptz`.

## Men-decode nilai {#decoding-values}

Hasil di-decode secara biner menurut tipe kolom, dan setiap lebar integer terbaca kembali sebagai `Value::I64`. `numeric` kembali sebagai teks desimal yang tepat, karena `Value` tidak punya tipe desimal dan teks tidak kehilangan apa pun. Bacalah dengan `get::<String>`.

Tipe kolom yang tidak bisa ditampung `Value`, seperti array, interval, atau alamat jaringan, menggagalkan row dengan `Error::Decode` yang menyebut kolomnya.

Tabel yang dipakai di bawah:

```sql
create table house (id int4 primary key, name text not null unique);
create table spell (id int8 generated always as identity primary key, name text not null, mana numeric(10, 2));
create table wizard (
  id int4 generated always as identity primary key,
  first_name text not null,
  last_name text not null,
  house_id int4 references house (id),
  age int2
);
```

Snippet membuatnya dengan `run_statement`, helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against).

```rust
use std::error::Error as _;

use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(&driver, "create table house (id int4 primary key, name text not null unique)").await?;
run_statement(
    &driver,
    "create table wizard (id int4 generated always as identity primary key, first_name text not null, last_name text not null, house_id int4 references house (id), age int2)",
)
.await?;
run_statement(
    &driver,
    "create table spell (id int8 generated always as identity primary key, name text not null, mana numeric(10, 2))",
)
.await?;
let db = Kiseri::new(PostgresDialect::new(driver));

db.insert_into("house").values([("id", 1.into()), ("name", "Gryffindor".into())]).execute_result().await?;
let harry = db
    .insert_into("wizard")
    .values([("first_name", "Harry".into()), ("last_name", "Potter".into()), ("house_id", 1.into()), ("age", 17.into())])
    .returning(["id", "age"])
    .execute_take_first_or_throw()
    .await?;
println!("{:?}", harry.values());

let error = db.update_table("wizard").set("age", 40_000).execute_result().await.unwrap_err();
println!("{error}");
println!("{}", error.source().and_then(|source| source.source()).unwrap());

db.insert_into("spell").values([("name", "Expecto Patronum".into()), ("mana", 12.5.into())]).execute_result().await?;
db.insert_into("spell").values([("name", "Lumos".into()), ("mana", 2.into())]).execute_result().await?;
let spells = db.select_from("spell").select(["name", "mana"]).order_by("id").execute().await?;
for spell in &spells {
    println!("{}: {}", spell.get::<String>("name")?, spell.get::<String>("mana")?);
}

let result = db.insert_into("spell").values([("name", "Alohomora".into())]).execute_result().await?;
println!("{result:?}");
```

```text
[I64(1), I64(17)]
driver error: error serializing parameter 0
integer out of range for `int2`
Expecto Patronum: 12.50
Lumos: 2.00
InsertResult { insert_id: None, num_inserted_or_updated_rows: Some(1) }
```

## Tipe Postgres dengan feature

Dengan feature `json`, `uuid`, dan `jiff` pada `kiseri-postgres`, varian `Value` tersebut di-bind ke dan di-decode dari tipe native-nya, sehingga kolom `jsonb` terbaca sebagai `Value::Json` dan `timestamptz` sebagai `Value::Timestamp`:

```rust
use jiff::civil::date;
use kiseri::Kiseri;
use kiseri_postgres::{PostgresDialect, PostgresDriver};
use serde_json::json;
use uuid::Uuid;

let driver = PostgresDriver::connect("postgres://hermione:crookshanks@db.example.com:5432/hogwarts")?;
run_statement(
    &driver,
    "create table letter (id int4 primary key, body jsonb, owl uuid, written_on date, delivered_at timestamptz, read bool)",
)
.await?;
let db = Kiseri::new(PostgresDialect::new(driver));

let owl = Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
let delivered_at: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();
db.insert_into("letter")
    .values([
        ("id", 1.into()),
        ("body", json!({"to": "Harry Potter", "from": "Hogwarts"}).into()),
        ("owl", owl.into()),
        ("written_on", date(1991, 7, 30).into()),
        ("delivered_at", delivered_at.into()),
        ("read", true.into()),
    ])
    .execute_result()
    .await?;

let redelivered_at: jiff::Timestamp = "1991-07-31T08:00:00Z".parse().unwrap();
db.update_table("letter")
    .set("delivered_at", redelivered_at)
    .and_where("owl", "=", owl)
    .execute_result()
    .await?;

let letter = db
    .select_from("letter")
    .select_all()
    .and_where("owl", "=", owl)
    .and_where("written_on", "<", date(1991, 8, 1))
    .execute_take_first_or_throw()
    .await?;
println!("{:?}", letter.values());
println!("{}", letter.get::<jiff::Timestamp>("delivered_at")?);
```

```text
[I64(1), Json(Object {"from": String("Hogwarts"), "to": String("Harry Potter")}), Uuid(6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c), Date(1991-07-30), Timestamp(1991-07-31T08:00:00Z), Bool(true)]
1991-07-31T08:00:00Z
```

## Transaksi dan pembatalan di Postgres

Transaksi menerima isolation level dan access mode: lihat [Transaksi](/guide/transactions/manual#isolation-level-and-access-mode-postgres-mysql-and-sql-server). Transaksi yang di-drop sebelum selesai diserahkan ke task yang me-rollback-nya sebelum pool menyerahkan lagi koneksinya. Pembatalan menjalankan panggilan `pg_cancel_backend` atau `pg_terminate_backend` pada koneksi pool kedua: lihat [Pembatalan](/guide/operations/cancellation).

Error server kembali sebagai `Error::Database` dengan [kind](/guide/operations/errors#databaseerror) yang dicocokkan lewat SQLSTATE, ditambah constraint dan tabel yang disebut server. `kiseri_postgres::PostgresError` memberi field server lainnya.
