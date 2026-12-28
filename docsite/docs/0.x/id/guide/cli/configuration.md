---
title: Konfigurasi
description: Tulis kiseri.toml dengan init, setiap key beserta defaultnya, cara file config, file .env, dan URL database ditemukan, serta URL mana yang didukung.
---

# Konfigurasi

## init {#init}

Menulis `kiseri.toml` ke working directory (atau direktori `--dir`) dan membuat `migrations/` kalau belum ada. Setiap key di file itu dikomentari dan menampilkan defaultnya. `init` tidak pernah menimpa: kalau `kiseri.toml` sudah ada, ia gagal dan tidak menyentuh apa pun. Ia tidak membaca konfigurasi apa pun, jadi `kiseri.toml` yang rusak di atas tree tidak bisa menghalanginya.

## Konfigurasi

`kiseri.toml` bersifat opsional, begitu juga setiap key di dalamnya. Blok di bawah mendaftar setiap key dengan nilai defaultnya. `kiseri init` menulis baris yang sama dengan `#` di depan masing-masing, jadi file itu awalnya tidak melakukan apa-apa.

```toml title="kiseri.toml"
database_url = "${DATABASE_URL}"
transaction_pooler = false

[migrations]
dir = "migrations"
table = "kiseri_migration"
naming = "sequential"
allow_unordered = false
runner = "cargo run --bin migrate --"

[seeds]
dir = "seeds"

[schema]
output = "src/schema.rs"
```

| Key | Default | Artinya |
| --- | --- | --- |
| `database_url` | tidak ada | Database yang dihubungi. Lihat [URL database](#the-database-url) |
| `transaction_pooler` | `false` | `database_url` melewati pooler Postgres dalam transaction mode. Lihat [Di belakang transaction pooler](#transaction-pooler) |
| `[migrations] dir` | `migrations` | Folder file migration. Folder itu harus tetap di dalam folder proyek, dan symlink ditolak |
| `[migrations] table` | `kiseri_migration` | Tabel yang mencatat migration yang sudah diterapkan. `schema.table` diperbolehkan |
| `[migrations] naming` | `sequential` | Cara `migration:create` memberi versi pada file: `sequential` atau `timestamp` |
| `[migrations] allow_unordered` | `false` | Terima migration tertunda yang urutannya sebelum yang sudah diterapkan, seperti `--allow-unordered` |
| `[migrations] runner` | tidak ada | Perintah yang menjalankan [migration Rust](/guide/cli/migrations#rust-migrations) |
| `[seeds] dir` | `seeds` | Folder file seed. Folder itu harus tetap di dalam folder proyek, dan symlink ditolak |
| `[schema] output` | `src/schema.rs` | File yang ditulis [`schema:generate`](/guide/cli/schema) |

Key yang tidak dikenal adalah error, jadi salah ketik seperti `databse_url` tidak pernah diam-diam jatuh ke default. Error parse menyebut baris dan jenis masalahnya (`line 2: unknown field`), dan tidak pernah mencetak baris atau nilai apa pun darinya, yang bisa saja berupa URL koneksi.

### Menemukan file

`kiseri` memakai `kiseri.toml` terdekat di working directory atau di atasnya, seperti rustfmt, dan `-c <file>` menyebutkan file lain sebagai gantinya. Sebuah Cargo workspace bisa berisi beberapa app, masing-masing dengan `kiseri.toml` sendiri, dan `-D <dir>` (`--dir`) memulai di salah satunya dari root. Setiap path relatif di config, dan file `.env`, dihitung dari folder yang berisi `kiseri.toml`, bukan dari working directory. Tanpa file config, working directory yang menggantikannya.

### `${VAR}`

Setiap nilai string boleh membaca environment dengan `${NAME}`. `kiseri` mencari di environment process dulu, lalu di `.env` di sebelah config; dengan `--env-file`, di file itu dulu, lalu di environment process. Variabel yang tidak di-set di keduanya adalah error yang menyebut namanya. `$` yang tidak diikuti `{` dibiarkan apa adanya, karena password mengandungnya. Tidak ada sintaks nilai default. `database_url` hanya di-expand ketika sebuah perintah terhubung, jadi variabel yang belum di-set di sana tidak menghalangi `migration:create`.

```toml
database_url = "sqlite:${DB_FILE}"
```

### File `.env`

`kiseri` membaca satu `.env`, yang di sebelah config, dengan parser kecilnya sendiri. Environment process menang atasnya. Aturannya:

- Satu `KEY=VALUE` per baris. Awalan `export` diperbolehkan.
- `#` memulai komentar hanya di awal baris. Di nilai tanpa kutip, ia tetap menjadi bagian nilai, dan nilai berjalan sampai akhir baris.
- Nilai dengan kutip tunggal bersifat literal. Nilai dengan kutip ganda memahami `\n`, `\"`, dan `\\`.
- Tidak ada interpolasi dan tidak ada nilai multi-baris. Assignment terakhir untuk sebuah nama menang.
- Baris yang rusak adalah error yang menyebut nomor barisnya dan tidak pernah menampilkan nilainya.

### Menyebut file env {#naming-an-env-file}

`--env-file <FILE>` memuat file itu, bukan `.env` di sebelah config, dan flag ini menang: variabel di file mengalahkan variabel yang sama di environment process, jadi satu shell bisa menjalankan app yang sama terhadap beberapa database (`kiseri --env-file staging.env migration:run`). File memakai format yang sama dengan `.env`. Path relatif dihitung dari working directory, setelah `-D`, seperti `-c`. Berbeda dengan `.env` default yang boleh tidak ada, file yang kamu sebut harus ada dan bisa dibaca; kalau tidak, error menyebut path-nya. Nama yang tidak ada di file tetap berasal dari environment process. `--database-url` dan `database_url` di `kiseri.toml` tetap lebih dulu untuk URL, `init` dan `completions` mengabaikan flag ini, dan [runner migration Rust](/guide/cli/migrations#rust-migrations) menerima file itu lewat path absolutnya.

## URL database {#the-database-url}

Perintah yang terhubung mengambil URL dari yang pertama di antara ini:

1. `--database-url <URL>`
2. `database_url` di `kiseri.toml`, setelah expansion `${VAR}`
3. `DATABASE_URL` di environment process
4. `DATABASE_URL` di `.env` di sebelah config

Dengan `--env-file`, file itu menggantikan `.env` dan pindah ke depan environment process: nomor 3 adalah file, nomor 4 adalah environment process.

Tanpa satu pun dari itu, perintah yang butuh database gagal dan mendaftar keempat tempat ini.

Skema memilih driver:

| URL | Database |
| --- | --- |
| `mysql://user:password@host:3306/dbname` | MySQL atau MariaDB, sesuai servernya: lihat [MySQL dan MariaDB](#mysql-and-mariadb). Tambahkan `?require_ssl=true` untuk mengenkripsi koneksi: lihat [MySQL lewat TLS](#mysql-over-tls) |
| `mariadb://user:password@host:3306/dbname` | Sama dengan `mysql://`. Skemanya hanya mengubah nama yang kamu tulis |
| `mssql://user:password@host:1433/dbname` | SQL Server. Terenkripsi secara default; tambahkan `?trust_server_certificate=true` untuk server dengan sertifikat self-signed: lihat [SQL Server lewat TLS](#sql-server-over-tls) |
| `postgres://user:password@host:5432/dbname`, `postgresql://...` | Postgres. Tambahkan `?sslmode=require` untuk mengenkripsi koneksi: lihat [Postgres lewat TLS](#postgres-over-tls) |
| `clickhouse://user:password@host:8123/dbname` | ClickHouse lewat HTTP biasa. URL-nya tidak menerima parameter. Password tidak dienkripsi, jadi perintah memberi peringatan kalau host-nya bukan lokal |
| `clickhouses://user:password@host:8443/dbname` | ClickHouse lewat TLS. Sertifikat diperiksa terhadap sertifikat `webpki-roots` yang disertakan, bukan store milik sistem |
| `sqlite:hogwarts.db`, `sqlite://hogwarts.db` | File SQLite. Path relatif dihitung dari direktori config |
| `sqlite:///var/lib/hogwarts.db` | File SQLite di path absolut |
| `sqlite::memory:` | Database SQLite in-memory |
| `turso:hogwarts.db`, `turso://hogwarts.db`, `turso:///var/lib/hogwarts.db` | File Turso tertanam, dengan aturan path yang sama seperti `sqlite:`. Butuh feature `turso` |
| `turso::memory:` | Database Turso in-memory |
| `duckdb:hogwarts.duckdb`, `duckdb://hogwarts.duckdb`, `duckdb:///var/lib/hogwarts.duckdb` | File DuckDB, dengan aturan path yang sama seperti `sqlite:`. Butuh feature `duckdb`, yang mati secara default dan tidak disertakan binary rilis: lihat [DuckDB](/guide/drivers/official/duckdb#cli) |
| `duckdb::memory:` | Database DuckDB in-memory |
| `http://127.0.0.1:8080` | Server libSQL seperti `sqld`. Butuh feature `libsql`. URL `libsql://` dan `https://` ditolak untuk saat ini, karena CLI belum membawa connector TLS |

Skema lain adalah error yang mendaftar yang didukung:

```text
error: unsupported database URL `redis://harry:***@db.example.com/hogwarts`; supported: clickhouse://, clickhouses://, mssql://, mysql://, mariadb://, postgres://, postgresql://, sqlite:<path>, sqlite://<path>, sqlite::memory:, turso:<path>, turso://<path>, turso::memory:, duckdb:<path>, duckdb://<path>, duckdb::memory:, http://, https://, libsql://
```

Error menampilkan URL dengan password diganti `***`, termasuk nilai `password=` setelah `?` atau `#`. Parameter URL MySQL atau MariaDB yang nilainya ditolak menyebut nama parameternya dan tidak memuat nilainya.

### MySQL dan MariaDB {#mysql-and-mariadb}

Skema `mysql://` atau `mariadb://` hanya memberi tahu driver cara membaca URL. Setiap perintah bertanya ke server apa ia sebenarnya saat terhubung (`select version()`), lalu menjalankan dialect yang cocok: URL `mysql://` ke server MariaDB menjalankan MariaDB, dan URL `mariadb://` ke server MySQL menjalankan MySQL. `schema:generate` bergantung pada ini, karena katalog keduanya berbeda. Host atau password yang salah gagal di koneksi pertama itu, sebelum perintah mengerjakan apa pun, dengan pesan dari server dan bukan URL-nya.

`database:create`, `database:drop`, dan `database:reset` menjalankan `create database` dan `drop database` di koneksi maintenance, dan bekerja sama di kedua server.

### MySQL lewat TLS {#mysql-over-tls}

Perintah `kiseri` dibangun dengan feature `tls` milik `kiseri-mysql`, jadi URL `mysql://` atau `mariadb://` bisa meminta TLS, dan parameter URL menentukan seberapa ketat pemeriksaannya:

| Parameter URL | Yang terjadi |
| --- | --- |
| `require_ssl=true` | Koneksi dienkripsi. Rantai sertifikat diperiksa terhadap sertifikat `webpki-roots` yang disertakan, bukan store milik sistem, dan nama host harus cocok |
| `require_ssl=true&sslrootcert=<path>` | Sama, dan sertifikat di file PEM ikut dipercaya, di samping yang disertakan |
| `require_ssl=true&verify_ca=false` | Koneksi dienkripsi, tetapi sertifikat apa pun diterima, jadi tidak ada bukti siapa yang menjawab |

Server dengan sertifikat sendiri, seperti yang dibuat MySQL baru untuk dirinya, atau dari otoritas privat, gagal di bentuk pertama dengan `invalid peer certificate: UnknownIssuer`. Sebut sertifikat root otoritas itu dengan `sslrootcert`: path file PEM, absolut atau relatif terhadap direktori `kiseri.toml`. Perintah membaca file itu sekali dan mengeluarkan parameternya dari URL sebelum driver melihatnya. File yang tidak bisa dibaca, bukan PEM, atau tidak berisi sertifikat gagal dengan error yang menyebut path dan tidak memuat URL-nya. `sslrootcert` butuh `require_ssl=true`, dan ia menambah kepercayaan: nama host tetap harus cocok dengan sertifikat. `verify_identity=false` belum melewati pemeriksaan itu, karena `mysql_async` 0.37.1 tidak mengenali error nama yang dikembalikan `rustls` 0.23, jadi MySQL tidak punya bentuk `verify-ca`. Di jaringan yang kamu kuasai, `verify_ca=false` menerima sertifikat apa pun. Build `kiseri-cli` tanpa feature `mysql` gagal pada URL `mysql://` dan menyebut feature-nya.

### SQL Server lewat TLS {#sql-server-over-tls}

URL `mssql://` terenkripsi kecuali ia menulis `encrypt=false`, dan sertifikat server harus lolos dicek terhadap root tepercaya sistemmu. SQL Server membuat sertifikat self-signed untuk dirinya, jadi server lokal atau server uji butuh `trust_server_certificate=true`, yang menerima sertifikat apa pun dan tidak membuktikan siapa yang menjawab. Perintah `kiseri` hanya menerima bentuk URL, tanpa file sertifikat dan tanpa ADO string. Lihat [SQL Server](/guide/drivers/official/mssql#tls).

```sh
kiseri --database-url 'mssql://harry:Expecto-Patronum1@localhost:1433/hogwarts?trust_server_certificate=true' migration:status
```

### Postgres lewat TLS {#postgres-over-tls}

Perintah `kiseri` dibangun dengan TLS untuk Postgres, lewat `rustls` di atas `ring` dengan sertifikat `webpki-roots`, jadi OpenSSL tidak diperlukan. `sslmode` pada URL yang menentukan:

| `sslmode` | Yang terjadi |
| --- | --- |
| `disable` | Teks biasa, tanpa TLS |
| `prefer`, atau tanpa `sslmode` | TLS kalau server menawarkannya, teks biasa kalau tidak. Sertifikat tidak diperiksa |
| `require` | TLS, atau error kalau server tidak menawarkannya. Sertifikat tidak diperiksa |
| `verify-ca` | TLS, dengan rantai sertifikat diperiksa terhadap sertifikat `webpki-roots` yang disertakan dan file `sslrootcert`, kalau ada. Nama host tidak diperiksa |
| `verify-full` | `verify-ca`, dan nama host diperiksa terhadap sertifikat |
| `allow` atau nilai lain | Ditolak, dengan pesan yang menyebut kelima mode di atas dan tidak memuat URL-nya |

Ini arti yang diberikan libpq pada mode-mode tersebut. `prefer` dan `require` mengenkripsi koneksi dan tidak membuktikan siapa yang menjawab, jadi mesin di tengah masih bisa membaca dan mengubah lalu lintasnya. Pakai `verify-full` untuk server yang kamu jangkau lewat nama yang ada di sertifikatnya, dan `verify-ca` kalau rantai sertifikat adalah satu-satunya bukti yang ada, misalnya server yang dijangkau lewat alamat IP.

Server yang sertifikatnya ditandatangani otoritas privat butuh `sslrootcert=<path>`, seperti di libpq: path file PEM berisi sertifikat root, absolut atau relatif terhadap direktori `kiseri.toml`. Perintah membacanya sekali, mempercayai sertifikatnya di samping yang disertakan, dan mengeluarkan parameternya dari URL sebelum driver melihatnya. File yang tidak bisa dibaca, bukan PEM, atau tidak berisi sertifikat gagal dengan error yang menyebut path dan tidak memuat URL-nya. Dengan mode yang tidak memeriksa sertifikat (`disable`, `prefer`, `require`), `sslrootcert` ditolak: file akan dibaca padahal rantainya tetap tidak diperiksa.

```text
postgres://harry:horcrux@db.hogwarts.test/hogwarts?sslmode=verify-full&sslrootcert=certs/hogwarts-root.pem
```

Host di bawah `neon.tech` tidak pernah dihubungi tanpa enkripsi: dengan `sslmode=disable`, perintah tetap memakai TLS dan memeriksa sertifikat seperti `verify-full`. Connection string dari Neon memakai `sslmode=require`, yang tidak memeriksanya, jadi tulis `verify-full` untuk pemeriksaan itu.

### Di belakang transaction pooler {#transaction-pooler}

Pooler dalam transaction mode, seperti PgBouncer dengan `pool_mode = transaction`, tidak bisa memegang lock migration. Perintah mengenali host pooled [Neon](/guide/drivers/official/neon) dari namanya. Untuk pooler lain, tuliskan di `kiseri.toml`:

```toml title="kiseri.toml"
database_url = "postgres://hermione:crookshanks@db.example.com:6432/hogwarts"
transaction_pooler = true
```

```sh
kiseri --database-url "postgres://hermione:crookshanks@db.example.com:5432/hogwarts" migration:run
```

`migration:run`, `migration:rollback`, `migration:reset`, `migration:fresh`, dan `database:reset` lalu menolak URL pooled sebelum terhubung. Key ini tidak berlaku untuk `--database-url`, jadi URL direct di sana tetap menjalankan migration.

### Token auth libSQL

URL libSQL mengambil token auth dari parameter query `authToken`, misalnya `http://127.0.0.1:8080?authToken=...`, dan kalau tidak ada, dari `TURSO_AUTH_TOKEN` di environment atau `.env`. URL tidak boleh memuat user, password, atau fragment. Pilih variabelnya: URL di command line terlihat di daftar process. CLI mencetak token sebagai `***` di mana pun ia mencetak URL. Token dari `TURSO_AUTH_TOKEN` hanya dikirim ke host lokal (`localhost`, nama di bawah `.localhost`, atau alamat loopback) atau lewat TLS; untuk host `http://` lain CLI menolak terhubung, karena variabel yang diset untuk satu database tidak boleh bocor ke database lain. Tulis token di URL sebagai `authToken=` untuk tetap mengirimnya ke sana: token lalu berjalan sebagai teks biasa, dan CLI memperingatkannya di stderr. URL `sqlite:` dan `turso:` menyebut file, jadi `authToken` di dalamnya ditolak.
