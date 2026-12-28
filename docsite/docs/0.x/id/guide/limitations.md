---
title: Batasan
description: Apa yang belum bisa dilakukan Kiseri, dan trade-off yang sengaja diambilnya.
---

# Batasan

Halaman ini mendaftar apa yang belum bisa dilakukan Kiseri saat ini, supaya kamu bisa memutuskan sebelum bergantung padanya. Sebagian sudah direncanakan (lihat [roadmap](/guide/roadmap)), dan sebagian adalah trade-off yang sengaja diambil Kiseri.

## Status rilis

- **Kiseri belum 1.0.** Sebelum 1.0 tidak ada backward compatibility: rilis minor bisa mengganti nama atau menghapus bagian API, tanpa alias deprecated untuk masa peralihan. Rilis patch tidak merusak kodemu. Baca [catatan rilis](/releases) sebelum pindah ke minor berikutnya. [Instalasi](/guide/installation#add-the-library) menunjukkan cara menambahkannya.
- **Dependency `git` tidak jalan.** Repositori memakai object ID SHA-256, dan Cargo hanya bisa mengambil repositori SHA-1, jadi untuk mencoba `main` kamu bergantung pada sebuah clone lewat path.
- **Rust 1.90 atau lebih baru** diperlukan.

## Versi database yang didukung {#supported-database-versions}

| Database | Versi minimum | Yang diuji CI | Alasan |
| --- | --- | --- | --- |
| PostgreSQL | 17 | 17, 18, dan 19 | `merge_into` dengan `returning`, `when_not_matched_by_source`, dan `merge_action()` butuh 17. Lihat [versi Postgres](/guide/drivers/official/postgres#supported-versions) |
| SQLite | Tidak ditetapkan. Driver membundel 3.55.0 | 3.55.0, build bawaan | `rusqlite` membangun SQLite ke dalam binary-mu, jadi library sistem tidak berpengaruh. Beberapa clause butuh SQLite yang lebih baru kalau kamu mengompilasi dengan driver lain. Lihat [versi SQLite](/guide/drivers/official/sqlite#supported-versions) |
| Turso | Tidak ditetapkan | `turso` 0.9.0-pre.10, versi yang dipatok persis | Lihat [Turso](/guide/drivers/official/turso#supported-versions) |
| libSQL | Tidak ditetapkan | `libsql` 0.10.0, pin persis, diuji terhadap `libsql-server` | Lihat [libSQL](/guide/drivers/official/libsql#supported-versions) |
| MySQL | 8.4 | 8.4 dan 9.7 | MySQL 8.0 mencapai end of life pada 30 April 2026. Lihat [MySQL](/guide/drivers/official/mysql#supported-versions) |
| MariaDB | 10.11 | 10.11, 11.4, dan 11.8 | MariaDB 10.6 mencapai end of life pada 6 Juli 2026. Lihat [MariaDB](/guide/drivers/official/mariadb#supported-versions) |
| DuckDB | 2.0 | `duckdb` 1.20001.0, pin persis yang membawa DuckDB 2.0.1 | Nomor versi crate menyandikan versi engine, jadi pin itu adalah engine-nya. DuckDB 2.0 adalah rilis long-term support. Lihat [DuckDB](/guide/drivers/official/duckdb#supported-versions) |
| SQL Server | 2022 | 2022 dan 2025, di container Linux | 2019 tidak punya `is distinct from`, `greatest`, `least`, atau `json_object`, dan mainstream support-nya berakhir pada Februari 2025. Lihat [SQL Server](/guide/drivers/official/mssql#supported-versions) |
| ClickHouse | 26.3 | 26.3 dan 26.8, rilis long-term support | Server yang lebih lama, ClickHouse Cloud, dan cluster belum diuji. Lihat [ClickHouse](/guide/drivers/official/clickhouse#supported-versions) |

Versi di bawah minimum tidak didukung dan tidak diuji. Builder tetap menulis SQL yang sama, dan server yang lebih lama menolak apa yang tidak dikenalnya ketika query dijalankan.

## Database

- **Hanya SQLite, PostgreSQL, Turso, libSQL, MySQL, MariaDB, DuckDB, SQL Server, dan ClickHouse.** [Neon](/guide/drivers/official/neon) berjalan di driver Postgres, lewat TCP saja.
- **Satu koneksi SQLite.** Driver SQLite menjaga satu koneksi di thread-nya sendiri. Pemanggil kedua menunggunya dan mendapat `Error::ConnectionBusy` setelah timeout acquire. Lihat [driver SQLite](/guide/drivers/official/sqlite#one-connection-on-its-own-thread). Driver DuckDB bekerja sama, dan juga membuka file sekali per proses: lihat [driver DuckDB](/guide/drivers/official/duckdb#connection).
- **Turso adalah engine beta.** `kiseri-turso` mematok `turso` ke pre-release yang persis, jadi rilis Turso bisa mengubah perilaku tanpa rilis Kiseri. Enkripsi dan sync-nya juga eksperimental di upstream, dan tes sync berjalan pada server lokal, tidak pernah pada Turso Cloud. Lihat [driver Turso](/guide/drivers/official/turso#known-limits).
- **libSQL tidak punya TLS bawaan.** `kiseri-libsql` membuka URL `http://`. Untuk `https://` atau Turso Cloud, kamu memberikan konektor sendiri lewat `LibsqlDriver::with_database`. Lihat [driver libSQL](/guide/drivers/official/libsql#tls-and-turso-cloud).
- **Turso dan libSQL tidak melaporkan result code.** `DatabaseError::code()` bernilai `None`, dan kind kegagalan constraint dibaca dari pesan.
- **Migration tidak bisa lewat pooler Postgres dalam transaction mode.** Migrator butuh koneksi langsung, dan state di session hilang antar transaksi. Setelah session lain mengganti sebuah kolom, `select *` lewat pooler bisa mengembalikan nilai baru dengan nama lama, jadi sebutkan nama kolomnya. Lihat [Di belakang transaction pooler](/guide/drivers/official/postgres#transaction-pooler).
- **Beberapa type Postgres tidak bisa di-decode.** Kolom dengan type yang tidak bisa dipegang `Value`, seperti array, interval, atau alamat jaringan, membuat row gagal dengan `Error::Decode`. Teks tidak bisa di-bind ke kolom `numeric`. Cast kolom seperti itu ke `text` di query, atau jangan sertakan. Lihat [Men-decode nilai](/guide/drivers/official/postgres#decoding-values), dan [roadmap](/guide/roadmap#not-scheduled-yet) untuk cakupan yang lebih luas.

## Query builder {#query-builder}

- **Pemeriksaan saat kompilasi bersifat opsional dan parsial.** Tabel dan kolom yang ditulis sebagai string tidak diperiksa: salah ketik menjadi error dari database ketika query berjalan. Struct dengan `#[derive(Table)]` (atau yang ditulis `kiseri schema:generate`) memberi handle yang memeriksa type nilai filter dan kedua sisi join. Tidak ada yang memeriksa kolom yang kamu select: type hasilnya adalah struct pilihanmu, dan kolom yang kamu lewatkan gagal ketika row dibaca. Lihat [Typed query](/guide/typed-queries).
- **Handle menamai tabel, bukan alias.** Query yang memberi alias pada tabel menulis kolomnya sebagai string. Statement write menerima handle atau nama, bukan ekspresi ber-alias.
- **Filter bertype mengenal daftar tetap type kolom.** Integer, `f64`, `bool`, `String`, `Vec<u8>`, `Value`, dan dengan feature tertentu `serde_json::Value`, `uuid::Uuid`, dan type `jiff`, masing-masing dengan `Option`. Field dengan type lain butuh `try_from`, atau kolomnya difilter sebagai string. `having`, `case`, dan cabang `merge` menerima handle tetapi tidak memeriksa nilainya.
- **Clause yang tidak bisa dijalankan SQLite adalah error.** Lateral join, `between symmetric`, `delete ... using`, `within group`, argumen wildcard tabel (`count("wizard".*)`), `intersect all`, `except all`, operand set operation berkurung, `distinct_on`, row lock, `merge_into`, dan `on_conflict` pada constraint tidak punya sintaks SQLite, dan `insert or ..`, `replace into`, serta string JSON path (`ArrowPath`, `ArrowTextPath`) tidak punya sintaks Postgres, sehingga `compile()` mengembalikan `Error::UnsupportedClause` alih-alih mengirim SQL yang akan ditolak database. Query builder memilikinya hanya untuk Postgres. Lihat [Join](/guide/query-builder/joins#joins), [Function, aggregate, dan case](/guide/query-builder/expressions#functions-aggregates-and-case), [Set operation](/guide/query-builder/select#set-operations), [Upsert](/guide/query-builder/writes#upserts), [Distinct on dan row lock](/guide/query-builder/select#distinct-on-and-row-locks), dan [Kolom JSON](/guide/query-builder/expressions#json-columns).
- **Statement raw tidak punya template tag.** [`sql::raw(..).execute(&db)`](/guide/query-builder/raw-sql#run-a-statement) menjalankan statement tulisan tangan yang utuh, tetapi belum ada template tag `sql`, jadi statement yang meng-bind nilai menaruhnya di antara potongan dengan `sql::join`.
- **Common table expression memegang sebuah select.** Insert, update, atau delete di dalam `with` belum dibangun. Lihat [Common table expression](/guide/query-builder/select#common-table-expressions).
- **`merge_into` lebih sempit daripada milik Kysely.** Ia tidak punya `then_update` atau `then_insert` yang menerima builder, tidak punya `modifyEnd`, dan tidak punya clause SQL Server. `then_update_set` dan `then_insert_values` menerima closure alih-alih objek. Lihat [Merge into](/guide/query-builder/writes#merge-into).
- **Row lock tidak punya daftar `of`.** `for_update` dan saudara-saudaranya mengunci setiap tabel di query. Lihat [Distinct on dan row lock](/guide/query-builder/select#distinct-on-and-row-locks).
- **JSON path tidak punya bentuk mandiri.** `ref_json` membaca kolom, dan tidak ada builder untuk path telanjang seperti argumen `json_set`. Bentuk path (`ArrowPath`, `ArrowTextPath`) hanya jalan di SQLite. Lihat [Kolom JSON](/guide/query-builder/expressions#json-columns).
- **Plugin bersifat sinkron, dan ada empat yang dibawa.** `WithSchema`, `CamelCase`, `ParseJsonResults` (feature `json`), dan `DeduplicateJoins`; tidak ada `HandleEmptyInLists` (compiler sudah menulis `1 = 0` dan `1 = 1`), `ImmediateValue`, atau `SafeNullComparison`. `ParseJsonResults` tidak punya opsi, `CamelCase` tidak punya override untuk dua mapper-nya, dan tidak ada yang memeriksa bahwa plugin mengembalikan jenis root node yang sama dengan yang diterimanya. Lihat [Plugin](/guide/plugins).

## Schema builder {#schema-builders}

- **Tidak ada builder untuk view, schema, tipe kustom, atau komentar.** Builder mencakup tabel dan index. Jalankan SQL itu sebagai [statement raw](/guide/query-builder/raw-sql#run-a-statement), tulis di file [migration SQL](/guide/migrations/sql), atau jalankan dengan [`kiseri sql`](/guide/cli/sql). [Roadmap](/guide/roadmap#not-scheduled-yet) mencantumkannya sebagai belum dijadwalkan.

## Driver Postgres

- **Perubahan schema bisa menggagalkan satu query di dalam transaksi.** Setiap koneksi meng-cache prepared statement-nya. Di luar transaksi, statement yang sudah tertinggal oleh schema (`select *` setelah `add column`) disiapkan ulang dan dijalankan sekali lagi; di dalam transaksi, server membatalkan transaksinya, dan run berikutnya menyiapkan ulang. Lihat [Prepared statement](/guide/drivers/official/postgres#prepared-statements).
- **Koneksi yang mati saat idle memakan satu timeout.** Koneksi yang idle selama 30 detik diuji dengan query kosong sebelum pool menyerahkannya, dan yang mati diganti setelah timeout koneksi. Koneksi yang mati di antara dua query pada pool yang sibuk ditemukan oleh query itu, atau oleh TCP keepalive dari connection string. Lihat [Koneksi idle dan mati](/guide/drivers/official/postgres#idle-and-dead-connections).
- **`SmolRuntime` menjalankan setiap background task di thread-nya sendiri.** Jumlah thread dibatasi ukuran pool, yang cukup untuk aplikasi, bukan untuk ribuan koneksi.
- **TLS butuh `sslmode=require` agar ketat.** Default `prefer` jatuh ke teks biasa ketika server tidak menawarkan TLS. Lihat [driver Postgres](/guide/drivers/official/postgres#tls).

## Driver MySQL {#mysql-driver}

- **MySQL tidak bisa menjalankan beberapa clause, dan compiler mengatakannya.** `returning` pada insert, update, dan delete, `on conflict`, `full join`, `filter (where ..)`, common table expression `materialized`, `update .. from`, `deferrable`, `if not exists` pada `create index`, `if exists` pada `drop index`, index parsial, `with` sebelum `insert`, row lock `for no key update` dan `for key share`, serta `offset` tanpa `limit` mengembalikan `Error::UnsupportedClause` dari `compile()`. MySQL punya bentuk sendiri untuk sebagian di antaranya: lihat [Insert, update, delete, dan merge](/guide/query-builder/writes#mysql-writes).
- **`cast` memakai nama type MySQL.** Kiseri meneruskan type-nya, seperti Kysely, kecuali `text` yang ditulis sebagai `char`. `cast` MySQL menerima `signed` (atau `signed integer`), `unsigned`, `decimal`, `char`, `nchar`, `binary`, `date`, `datetime`, `time`, `year`, `json`, `double`, `float`, dan `real`. `cast` ke `integer`, `bigint`, `varchar(n)`, `numeric`, `boolean`, atau `timestamp` adalah error dari server.
- **`nulls_not_distinct` sampai ke server.** Compiler menuliskannya pada index, dan MySQL menolak statement-nya.
- **Migration tidak atomik.** MySQL meng-commit setiap statement DDL seketika, jadi migration yang gagal di tengah jalan meninggalkan statement sebelumnya yang sudah berlaku, dan tidak ada row di tabel migration. Lihat [Migration di MySQL](/guide/migrations#databases-that-cannot-roll-back-ddl).
- **Driver hanya berjalan di tokio,** karena `mysql_async` panik di executor lain, dan driver harus dibangun di dalam runtime tokio.
- **Statement yang tidak bisa di-prepare MySQL adalah error.** Query hasil kompilasi berjalan lewat binary protocol, jadi `lock tables` dan sejenisnya gagal. Driver mengirim `begin`, `commit`, `rollback`, dan savepoint sebagai teks, cara MySQL menerimanya. SQL pemanggil di jalur itu harus tepat satu statement semacam itu; statement kedua ditolak.
- **Stream yang macet kehilangan koneksinya.** Konsumen yang menunggu lebih lama dari `net_write_timeout` server (60 detik secara default) di antara dua chunk diputus.
- **`insert_id` adalah id pertama dari insert multi-row,** sesuai yang dilaporkan MySQL. SQLite melaporkan yang terakhir.
- **Sebagian type data MySQL tidak ada di daftar builder.** `tinyint`, `mediumint`, `longtext`, dan `enum` masuk sebagai `sql::raw("tinyint")`. Untuk integer unsigned, pertahankan type dasarnya dan panggil `unsigned()` pada kolom. Lihat [Tabel](/guide/schema/tables#mysql-columns).

## Driver MariaDB {#mariadb-driver}

- **MariaDB tidak bisa menjalankan beberapa klausa, dan compiler memberi tahu.** Lateral join, operator JSON `->` dan `->>`, `for share`, dan `returning` pada update mengembalikan `Error::UnsupportedClause` dari `compile()`, selain yang ditolak MySQL, kecuali bahwa `returning` pada insert dan delete, `if not exists` pada `create index`, dan `if exists` pada `drop index` berjalan. Lihat [MariaDB](/guide/drivers/official/mariadb#limits).
- **`for update of` dan alias pada `delete` sampai ke server.** MariaDB menolak keduanya dengan error 1064.
- **Kolom `json` adalah `longtext`.** Ia di-decode menjadi `Value::Text`, bukan `Value::Json`, dan dokumen yang tidak valid adalah error 4025.
- **Tidak ada functional index.** Index pada ekspresi gagal di server.
- **Format dan option `explain` sampai ke server.** Compiler hanya menolak yang tidak dimiliki SQLite, yaitu `format`. MariaDB menolak `ExplainFormat::Tree` dan option `analyze` pada `explain`; `analyze` dijalankan sebagai statement sendiri (`analyze select ..`), dan `explain extended` bisa dipakai. Postgres menolak `Tree` dan `Traditional`, dan MySQL menolak `Text`, `Xml`, dan `Yaml`. Lihat [Explain query](/guide/query-builder/raw-sql#explain-and-modify-end).
- **Duplicate key tidak menyebut tabel.** `DatabaseError::table()` adalah `None` untuk error 1062 di MariaDB. Check yang gagal adalah error 4025, dan ia `CheckViolation` seperti di MySQL.

## Driver DuckDB {#duckdb-driver}

- **Build-nya lambat dan binary-nya besar.** DuckDB dikompilasi dari source C++: sekitar tiga menit dengan cache dingin, dan sekitar 47 MB setelah di-strip untuk program kecil. Dialect saja (`default-features = false`) tidak membangun semua itu. Lihat [driver DuckDB](/guide/drivers/official/duckdb#install).
- **DuckDB tidak bisa menjalankan sebagian clause, dan compiler mengatakannya.** Kolom auto-increment dan identity, generated column `stored`, foreign-key action `cascade`, `set null`, dan `set default`, `insert or abort`, `or fail`, dan `or rollback`, row lock, dan bentuk tulis MySQL mengembalikan `Error::UnsupportedClause` dari `compile()`. Key datang dari sequence. Lihat [driver DuckDB](/guide/drivers/official/duckdb#limits).
- **Tanpa savepoint dan tanpa isolation level.** Transaksi yang meminta salah satunya gagal dengan `Error::UnsupportedClause` sebelum ada SQL yang dikirim.
- **Statement yang gagal membatalkan transaksi.** Semua statement berikutnya gagal sampai `rollback`, dan `commit` mengembalikan `Error::TransactionAborted`. Lihat [Transaksi](/guide/drivers/official/duckdb#transactions).
- **Satu penulis.** File dibuka sekali per proses, dan proses lain tidak bisa menulisnya. `open` kedua pada file yang sama gagal.
- **Tidak ada `insert_id`,** jadi baca key dengan `returning`.
- **Jenis error datang dari teks pesan.** `DatabaseError::code()` adalah `None`, dan upgrade DuckDB yang mengubah kata-kata pesan terbaca sebagai `Other`.
- **Teks dengan pembuka `$tag$` menolak `;` apa pun.** Pengaman satu-statement tidak memahami string dengan dollar-quote, jadi `select $$a;b$$` ditolak. Statement mentah yang memilih satu kolom bernama `Count` dibaca sebagai jumlah baris.
- **`HUGEINT` di luar `i64`, `INTERVAL`, list, struct, dan map tidak bisa di-decode.** Cast kolomnya ke `varchar` di query.
- **Extension mati.** Hanya fungsi inti dan `json` yang built in.

## Driver SQL Server {#mssql-driver}

- **Hanya SQL Server 2022 dan 2025,** dan hanya login SQL. Tidak ada autentikasi Windows, Kerberos, NTLM, atau Entra. Lihat [SQL Server](/guide/drivers/official/mssql#supported-versions).
- **SQL Server tidak bisa menjalankan sebagian clause, dan compiler mengatakannya.** `on conflict` beserta kerabatnya (`insert ignore`, `on duplicate key update`, `replace into`), row lock, `materialized`, join `lateral`, `filter (where ..)`, `distinct on`, `between symmetric`, `intersect all` dan `except all`, `deferrable`, `unsigned`, kolom identity dan generated stored dari builder, operator path JSON, format `explain`, `order by` dan `limit` pada `update` dan `delete`, `modify column`, serta `if not exists` pada `create table` dan `create index` mengembalikan `Error::UnsupportedClause` dari `compile()`. Lihat [Driver SQL Server](/guide/drivers/official/mssql#limits).
- **Tabel dengan trigger aktif menolak `returning`.** Compiler menulis `output`, dan server menjawab dengan error 334. Jalankan statement tanpa `returning` dan baca key-nya di query kedua.
- **`limit` tanpa `order by` tidak berurutan,** dan `limit(0)` adalah error 10744 dari server. Set operation atau `select distinct` yang punya limit dan tanpa `order by` diurutkan menurut kolom pertamanya. Lihat [Paginasi butuh urutan](/guide/drivers/official/mssql#pagination).
- **Sebagian bentuk `alter table` sampai ke server.** `set` dan `drop` pada `not null` dan `default`, `rename column`, dan `rename to` tidak punya sintaks T-SQL, dan server menjawab dengan error sintaks. `drop column` gagal pada kolom yang punya default constraint.
- **Builder tidak punya `top`, `fetch`, table hint, atau `output .. into`.** Builder `limit`, `offset`, dan `returning` menulis bentuk T-SQL-nya.
- **`insert_id` selalu `None`.** Baca key yang dibuat dengan `returning`.
- **Driver hanya berjalan di tokio,** karena `tiberius` membutuhkannya, dan harus dibangun di dalam runtime tokio.
- **Library TLS-nya adalah kode C.** `rustls` di atas `aws-lc-rs` mengompilasi `aws-lc-sys`, jadi build butuh compiler C. TLS driver lain tidak punya langkah itu.
- **`KILL` butuh `ALTER ANY CONNECTION`.** Query yang di-drop dihentikan oleh `KILL` dari koneksi kedua. Login tanpa izin itu tetap ditutup koneksinya, dan statement berjalan sampai server menyadarinya.
- **Koneksi pool menyimpan apa yang diatur SQL mentah di sana.** `tiberius` tidak bisa me-reset koneksi, jadi `set`, tabel sementara, atau application lock dari SQL mentah tetap ada di koneksi itu.
- **Statement mentah boleh memuat statement kedua.** SQL Server menjalankannya, karena T-SQL juga memisahkan statement dengan kata kunci, dan tidak ada pemindaian teks yang tepat. SQL mentah hanya menerima teks tepercaya.
- **`encrypt=strict` tidak diuji** terhadap server yang memaksa TDS 8.
- **Lock migration berlaku per database.** Dua tabel migration di satu database berbagi satu lock.

## Driver ClickHouse {#clickhouse-driver}

- **Tanpa transaksi.** Memulai transaksi adalah error. Migration atau seed yang gagal menyimpan apa yang sudah dikerjakannya. Lihat [Tanpa transaksi](/guide/drivers/official/clickhouse#transactions).
- **ClickHouse tidak bisa menjalankan beberapa klausa, dan compiler memberitahukannya.** `returning`, semua bentuk upsert, `merge_into`, `unique`, foreign key, kolom auto-increment dan identity, row lock, join `lateral`, dan path JSON mengembalikan `Error::UnsupportedClause` dari `compile()`. Lihat [Yang tidak bisa dijalankan ClickHouse](/guide/drivers/official/clickhouse#limits).
- **Update dan delete tidak melaporkan jumlah,** dan `insert_id` selalu `None`.
- **Primary key tidak unik,** dan kolom tidak menerima null kecuali type-nya `Nullable(..)`.
- **Satu statement menerima paling banyak 1.000 parameter.** `insert` berisi nilai biasa tidak punya batas itu.
- **Migration yang dimatikan paksa meninggalkan lock-nya,** tabel `kiseri_migration_lock`, yang kamu hapus sendiri. Lihat [Migrasi dan lock-nya](/guide/drivers/official/clickhouse#migrations).
- **Engine, `final`, `prewhere`, dan `array join` tidak punya builder.** Tulis dengan raw SQL.
- **Driver hanya berjalan di tokio,** lewat HTTP, dan TLS hanya memercayai root Mozilla yang dibundel.
- **ClickHouse Cloud, cluster, dan replicated table belum diuji,** begitu juga `clickhouses://` ke server TLS sungguhan.

## Migration dan CLI

- **CLI berjalan di tokio.** Library tidak membutuhkannya, binary `kiseri` membutuhkannya.
- **Binary `kiseri` dari rilis tidak punya DuckDB.** Feature `duckdb` milik `kiseri-cli` mati secara default, dan arsip rilis serta image Docker tidak menyertakannya. Bangun sendiri dengan `--features duckdb`. Lihat [driver DuckDB](/guide/drivers/official/duckdb#cli).
- **Migration Rust dan seed Rust butuh binary-mu sendiri.** Binary `kiseri` tidak bisa memuat kode Rust, jadi folder dengan file `.rs` menyerahkan perintah ke `[migrations] runner`, binary milikmu yang memanggil `kiseri_cli::run`. Lihat [Seed](/guide/cli/seeds#rust-seeds).
- **CLI mempercayai root bawaan, dan otoritas privat hanya lewat `sslrootcert`.** `require_ssl=true` untuk MySQL dan MariaDB, serta `sslmode=verify-ca` atau `verify-full` untuk Postgres, mempercayai sertifikat `webpki-roots`, bukan store milik sistem. Server yang ditandatangani otoritas privat butuh `sslrootcert=<path>`, file PEM sertifikat root-nya. MySQL dan MariaDB tidak punya `verify-ca`: nama host harus cocok, karena `verify_identity=false` tidak melewatinya dengan `mysql_async` yang terkunci. Lihat [Driver MySQL](/guide/drivers/official/mysql#tls) dan [Postgres lewat TLS](/guide/cli/configuration#postgres-over-tls).
- **Default Postgres di CLI tidak memeriksa sertifikat.** Tanpa `sslmode`, CLI memakai `prefer`: TLS kalau server menawarkannya, teks biasa kalau tidak, dan sertifikat tidak diperiksa dalam kedua kasus. `sslmode=require` juga melewati pemeriksaan, dan `verify-ca` serta `verify-full` adalah mode yang ketat. `allow` ditolak. Lihat [Postgres lewat TLS](/guide/cli/configuration#postgres-over-tls).
- **Runner belum diuji di Windows.** Ia baru dijalankan di macOS dan Linux.
- **libSQL lewat TLS tidak diterima.** CLI menjangkau server libSQL lewat `http://` dan menolak URL `libsql://` dan `https://`, karena belum membawa konektor TLS. File Turso dan server `http://` berfungsi. Lihat [Batasan yang diketahui](/guide/cli#known-limits).
- **`schema:generate` hanya memetakan SQLite dan Postgres.** Setiap kolom MySQL, MariaDB, DuckDB, SQL Server, dan ClickHouse menjadi `kiseri::Value`. Perintah ini menulis type `json`, `uuid`, dan `jiff` apa pun feature-mu, jadi file butuh feature yang didaftar header-nya. Kolom enum, array, atau `interval` Postgres menjadi `kiseri::Value`, yang belum bisa dipegang sebuah row, dan kolom yang dihitung ditulis sebagai kolom dengan default. Lihat [Perintah schema](/guide/cli/schema).
