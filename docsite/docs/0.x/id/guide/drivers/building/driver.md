---
title: Kontrak driver
description: "Kontrak Driver, DatabaseConnection, dan QueryResult: apa yang harus dilakukan setiap method, serta cara kerja transaksi, before_query, abort_query, streaming, dan error."
---

# Kontrak driver

Driver terdiri dari dua tipe: satu yang mengimplementasikan `Driver` dan membagikan koneksi, dan satu yang mengimplementasikan `DatabaseConnection` dan menjalankan query. Keduanya object-safe, dan setiap method yang menunggu mengembalikan boxed future, `BoxFuture<'a, T>`, sehingga Kiseri bisa memegang `Arc<dyn Driver>` dan program bisa memilih driver saat runtime. `BoxStream` sama untuk stream.

## `Driver`

| Method | Yang harus dilakukannya |
| --- | --- |
| `acquire_connection()` | Menunggu koneksi bebas dan mengembalikannya sebagai `Box<dyn DatabaseConnection>`. Driver dengan satu koneksi, atau pool yang penuh, menggagalkan penantian dengan `Error::ConnectionBusy` setelah timeout miliknya sendiri: core tidak punya timer, jadi timeout tidak bisa berada di sana |
| `release_connection(connection)` | Menerima koneksi kembali setelah executor selesai memakainya |
| `keeps_session()` | Apakah sebuah koneksi memegang satu session database seumur hidupnya. Defaultnya `true`. Kembalikan `false` di belakang transaction pooler, dan migrator menolak berjalan, karena lock-nya ada di session |

Koneksi bisa di-drop tanpa panggilan `release_connection`: query yang dibatalkan pemanggil men-drop future-nya, dan future itu memiliki koneksinya. Jadi kaitkan ketersediaan dengan nilai koneksi, bukan hanya dengan panggilan release. Di SQLite, memegang nilai koneksi berarti memegang koneksi tunggalnya, dan men-drop nilai itu membebaskannya, sehingga query yang dibatalkan tidak pernah membuat pemanggil berikutnya menunggu selamanya.

`NoDriver` adalah driver milik dialect `compile_only()`: `acquire_connection` mengembalikan `Error::NoDriver`. Ia menunjukkan `Driver` yang paling kecil.

## `QueryResult`

Setiap query mengembalikan `QueryResult`:

| Field | Isinya |
| --- | --- |
| `rows` | Row dari sebuah `select`, atau dari write dengan `returning`. Bangun masing-masing dengan `Row::new(columns, values)`, tempat `columns` adalah `Arc<[String]>` yang dipakai bersama oleh row dalam satu hasil |
| `num_affected_rows` | Jumlah row yang diubah `insert`, `update`, atau `delete`, atau `None` ketika driver tidak bisa mengatakannya |
| `insert_id` | Id row terakhir yang disisipkan, untuk database yang melaporkannya (`rowid` SQLite). Postgres tidak melaporkan apa pun, dan menyatakannya dengan `None` |

Nilai pada `CompiledQuery::parameters` adalah `Value` sesuai urutan placeholder. Bind masing-masing sebagai tipe asli database, dan gagal dengan `Error::Driver` yang membawa alasannya sebagai source ketika sebuah nilai tidak cocok, seperti yang dilakukan driver Postgres. Varian `Value` di balik feature (`Json`, `Uuid`, `Date`, `Time`, `DateTime`, `Timestamp`) hanya ada ketika feature itu aktif, dan driver mengaktifkannya dengan meneruskan feature-nya.

## `DatabaseConnection`

| Method | Yang harus dilakukannya |
| --- | --- |
| `execute_query(query)` | Menjalankan `query` dan mengembalikan setiap row beserta jumlahnya |
| `stream_query(query, chunk_size)` | Menjalankan `query` dan menghasilkan row-nya sebagai stream `QueryResult`, setiap chunk berisi paling banyak `chunk_size` row |
| `begin_transaction(settings)` | Memulai transaksi dengan `TransactionSettings` (isolation level dan access mode, masing-masing opsional). Database yang tidak punya pengaturan seperti itu mengabaikannya |
| `commit_transaction()` | Melakukan commit transaksi yang terbuka. Ketika database sudah mengakhirinya, kembalikan `Error::TransactionAborted` alih-alih melakukan commit |
| `rollback_transaction()` | Me-rollback transaksi yang terbuka |
| `before_query(strategy)` | Menyiapkan apa yang dibutuhkan strategi pembatalan. Defaultnya tidak melakukan apa pun |
| `abort_query(self: Box<Self>, strategy)` | Membatalkan query yang future atau stream-nya di-drop. Defaultnya men-drop koneksi |
| `transaction_ended()` | Apakah database mengakhiri transaksi yang terbuka dengan sendirinya. Defaultnya `false` |

### Transaksi

Executor memanggil `begin_transaction`, menjalankan query, dan mengakhiri dengan `commit_transaction` atau `rollback_transaction`. Savepoint adalah statement biasa, jadi sampai ke `execute_query`.

Koneksi yang di-drop ketika transaksi masih terbuka harus me-rollback-nya sebelum ada yang memakai koneksi itu lagi, dan `Drop` tidak bisa await. SQLite mengantrekan rollback di thread worker-nya. Postgres menyerahkan koneksi pool ke task yang melakukan rollback lebih dulu. Apa pun yang kamu lakukan, lakukan sebelum koneksi tersedia lagi.

Pasang penanda "dalam transaksi" sebelum statement `BEGIN` dikirim, bukan sesudahnya. Dengan begitu future `begin_transaction` yang di-drop di tengah jalan tetap mendapat pembersihannya.

Database yang mengakhiri transaksi dengan sendirinya setelah statement gagal, seperti SQLite setelah beberapa error, mengembalikan `true` dari `transaction_ended`, dan executor menandai transaksi sebagai aborted. Database yang menolak setiap perintah sampai transaksi berakhir, seperti Postgres, tidak butuh override, tetapi commit-nya perlu perhatian: `commit` polos di transaksi Postgres yang gagal berhasil sebagai rollback. Driver mengirim `select 1; commit` sebagai gantinya, dan mengubah error `25P02` (`in_failed_sql_transaction`) menjadi `Error::TransactionAborted`.

### `before_query` dan `abort_query`

`before_query` berjalan sebelum setiap query dengan `CancelStrategy` yang berlaku jika query di-drop: `IgnoreQuery`, `CancelQuery` (default sebuah dialect), atau `KillSession`. Pakai untuk menyiapkan apa yang dibutuhkan strategi itu. Driver Postgres membaca process id backend satu kali per koneksi, dan hanya untuk strategi yang membatalkan.

`abort_query` berjalan sebagai ganti `release_connection` ketika future atau stream yang menjalankan query di-drop sebelum selesai. Ia membawa koneksi bersamanya, dan tidak bisa menunggu. Mulai pembatalan yang diminta strategi, dan jauhkan koneksi dari pemakaian sampai selesai, karena pembatalan yang terlambat tidak boleh mengenai query pemanggil berikutnya. Defaultnya men-drop koneksi, yang benar untuk `IgnoreQuery` ketika men-drop koneksi membebaskannya. [Pembatalan](/guide/operations/cancellation) menunjukkan apa yang dilihat pengguna.

### Streaming

`stream_query` menghasilkan chunk `Result<QueryResult>`. Tiga aturan dari test bersama:

- Statement yang tidak mengembalikan row menghasilkan satu chunk tanpa row beserta `num_affected_rows`-nya.
- Error mengakhiri stream setelah dihasilkan, dan `select` yang tidak cocok dengan row mana pun mengakhiri stream tanpa chunk.
- Koneksi tetap sibuk sampai stream selesai atau di-drop. Men-drop di tengah jalan adalah pembatalan: executor menyerahkan koneksi ke `abort_query`.

### Error

Petakan setiap kegagalan ke varian `Error` yang menyatakan apa yang terjadi, sehingga pemanggil bisa mencocokkannya:

| Kegagalan | Kembalikan |
| --- | --- |
| Database menolak query: syntax error, tabel tidak ada, constraint | `Error::Database(Arc<dyn DatabaseError>)`. Implementasikan `DatabaseError` untuk error databasemu: `message`, dan di tempat database melaporkannya `code`, `constraint`, dan `table`, ditambah `kind` dan `as_any` |
| Penantian koneksi habis | `Error::ConnectionBusy` |
| Database membatalkan query (`query_canceled` Postgres, interrupt SQLite) | `Error::Cancelled` |
| Transaksi diakhiri database, atau `commit` mendapatinya begitu | `Error::TransactionAborted` |
| Kolom berisi tipe yang tidak bisa ditampung `Value`, atau nilai gagal dikonversi | `Error::Decode { column, message }`, menyebut kolomnya |
| Yang lain: I/O, koneksi tertutup, error pool, nilai yang tidak bisa di-bind | `Error::Driver(Arc<dyn Error + Send + Sync>)`, dengan penyebabnya sebagai source |

`DatabaseError::kind` mengembalikan `DatabaseErrorKind`: `UniqueViolation` (termasuk pelanggaran primary key), `ForeignKeyViolation`, `NotNullViolation`, `CheckViolation`, atau `Other`. Enum-nya `#[non_exhaustive]`. Postgres memetakan SQLSTATE dan SQLite memetakan extended result code; lakukan hal yang sama dengan kode databasemu. [Error](/guide/operations/errors#databaseerror) menunjukkan apa yang dilakukan pengguna dengannya, dan `as_any` memungkinkan mereka melakukan downcast ke tipemu sendiri.

## Sebuah sketsa

Ini sketsa, bukan driver yang bekerja: `Client` mewakili library client databasemu dan method-nya kamu tulis sendiri. Ia mengikuti kontrak di atas, dan dikompilasi terhadap `kiseri` di repositori dengan stand-in yang terpasang.

```rust
use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use kiseri::driver::{
    BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, QueryResult, TransactionSettings,
};
use kiseri::{CompiledQuery, DatabaseError, DatabaseErrorKind, Error, Result, Row, Value};

// Stand-in for your database's client library.
struct Client;

struct Reply {
    columns: Arc<[String]>,
    rows: Vec<Vec<Value>>,
    changed: u64,
}

#[derive(Debug)]
struct ClientError {
    code: String,
    message: String,
}

impl Client {
    async fn run(&mut self, sql: &str, parameters: &[Value]) -> std::result::Result<Reply, ClientError> {
        todo!("send the statement and bind the parameters")
    }
}

// The error the database reported, in the shape `Error::Database` takes.
#[derive(Debug)]
struct OwlDbError(ClientError);

impl fmt::Display for OwlDbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (code {})", self.0.message, self.0.code)
    }
}

impl std::error::Error for OwlDbError {}

impl DatabaseError for OwlDbError {
    fn message(&self) -> &str {
        &self.0.message
    }

    fn code(&self) -> Option<&str> {
        Some(&self.0.code)
    }

    fn kind(&self) -> DatabaseErrorKind {
        match self.0.code.as_str() {
            "unique" => DatabaseErrorKind::UniqueViolation,
            "foreign_key" => DatabaseErrorKind::ForeignKeyViolation,
            "not_null" => DatabaseErrorKind::NotNullViolation,
            "check" => DatabaseErrorKind::CheckViolation,
            _ => DatabaseErrorKind::Other,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn database_error(error: ClientError) -> Error {
    Error::Database(Arc::new(OwlDbError(error)))
}

pub struct OwlDriver {
    idle: Mutex<VecDeque<Client>>,
}

impl Driver for OwlDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async move {
            // A real driver waits here, and gives up with `ConnectionBusy` after its own timeout.
            let client = self.idle.lock().unwrap().pop_front().ok_or(Error::ConnectionBusy)?;
            Ok(Box::new(OwlConnection { client, in_transaction: false }) as Box<dyn DatabaseConnection>)
        })
    }

    fn release_connection(&self, _connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        // Put the client back in `idle`. Do the same when a connection is dropped without being released.
        Box::pin(async move { Ok(()) })
    }
}

struct OwlConnection {
    client: Client,
    in_transaction: bool,
}

impl DatabaseConnection for OwlConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let reply = self.client.run(&query.sql, &query.parameters).await.map_err(database_error)?;
            let rows = reply
                .rows
                .into_iter()
                .map(|values| Row::new(Arc::clone(&reply.columns), values))
                .collect();
            Ok(QueryResult { rows, num_affected_rows: Some(reply.changed), insert_id: None })
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        _query: &'a CompiledQuery,
        _chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        todo!("yield one QueryResult per chunk of at most chunk_size rows")
    }

    fn begin_transaction(&mut self, _settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        // Mark first: a future dropped half-way must still be rolled back.
        self.in_transaction = true;
        Box::pin(async move { self.client.run("begin", &[]).await.map(drop).map_err(database_error) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            self.client.run("commit", &[]).await.map_err(database_error)?;
            self.in_transaction = false;
            Ok(())
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.client.run("rollback", &[]).await.map(drop).map_err(database_error);
            self.in_transaction = false;
            result
        })
    }

    fn before_query(&mut self, _strategy: CancelStrategy) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move { Ok(()) })
    }

    fn abort_query(self: Box<Self>, _strategy: CancelStrategy) {
        // Start the cancellation, and keep `self.client` out of use until it is done.
    }
}
```

Driver untuk database tanpa jaringan, seperti yang embedded, lebih sederhana: SQLite menyimpan satu koneksinya di thread sendiri dan mengirimkan perintah kepadanya, sehingga future tidak pernah memblokir executor pemanggil. Driver untuk library client yang sudah async bisa berjalan di executor pemanggil, dan yang butuh timer atau task yang di-spawn sebaiknya mengambil runtime dari pengguna, seperti yang dilakukan Postgres dengan [`Runtime`](/guide/drivers/official/postgres#another-runtime)-nya.
