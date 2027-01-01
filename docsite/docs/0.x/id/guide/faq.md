---
title: FAQ
description: "Pertanyaan umum tentang Kiseri: nama method, type tanggal dan waktu, versi database, runtime, lisensi, dan apa yang direncanakan."
outline: false
---

# FAQ

<details id="why-and_where-and-not-where">
<summary>Kenapa <code>and_where</code>, bukan <code>where</code>?</summary>

`where` adalah keyword di Rust, jadi method tidak bisa memakai nama dari Kysely. `and_where` juga menjelaskan apa yang terjadi di pemanggilan kedua: setiap panggilan menyambung filter sebelumnya dengan `and`. Ada tiga bentuk:

- `and_where(column, op, value)` membandingkan kolom dengan nilai yang di-bind.
- `and_where_ref(column, op, other_column)` membandingkan dua kolom.
- `and_where_expr(|eb| …)` menerima expression apa pun, dan begitulah cara menulis `or` (`eb.or(…)`).

Tidak ada `or_where`. SQL yang dihasilkan sama dengan Kysely. Lihat [filter](/guide/query-builder).

</details>

<details id="why-jiff-for-dates-and-times">
<summary>Kenapa <code>jiff</code> untuk tanggal dan waktu?</summary>

`jiff` menjaga perbedaan yang dibuat SQL: `civil::Date`, `civil::Time`, dan `civil::DateTime` untuk nilai tanpa zona waktu (`date`, `time`, `timestamp`), dan `Timestamp` untuk satu titik waktu (`timestamptz` di Postgres). Setiap type di-bind ke type kolomnya sendiri, jadi jam dinding tidak pernah berubah menjadi titik waktu tanpa sengaja.

Type ini ada di balik feature `jiff`, yang mati secara default. `chrono` dan `time` belum didukung; buka issue kalau kamu membutuhkannya.

</details>

<details id="what-database-versions-are-supported">
<summary>Versi database apa yang didukung?</summary>

| Database | Minimum | Diuji |
| --- | --- | --- |
| PostgreSQL | 17 | 17, 18, dan 19 |
| MySQL | 8.4 | 8.4 dan 9.7 |
| SQLite | Tidak ada: driver membawa SQLite 3.55.0 | 3.55.0 |
| DuckDB | 2.0: driver membawa DuckDB 2.0.1 | 2.0.1 |
| SQL Server | 2022 | 2022 dan 2025 |
| ClickHouse | 26.3 | 26.3 dan 26.8 |

`rusqlite` membangun SQLite ke dalam binary-mu, jadi SQLite di sistem tidak berpengaruh. [Batasan](/guide/limitations#supported-database-versions) memuat detail untuk tiap database.

</details>

<details id="is-kiseri-an-orm">
<summary>Apakah Kiseri sebuah ORM?</summary>

Bukan. Kiseri menyusun SQL dari method chain lalu menjalankannya. Tidak ada relasi, change tracking, atau lazy loading, dan tidak ada query yang berjalan tanpa kamu tulis. Lihat [pengenalan](/guide/introduction).

</details>

<details id="can-i-see-the-sql-a-query-produces">
<summary>Bisakah saya melihat SQL yang dihasilkan query?</summary>

Bisa. Setiap builder punya `compile()`, yang mengembalikan teks SQL dan parameter yang di-bind tanpa menyentuh database.

</details>

<details id="does-kiseri-check-my-sql-at-compile-time-like-sqlx">
<summary>Apakah Kiseri memeriksa SQL saat compile, seperti SQLx?</summary>

Tidak untuk SQL yang ditulis tangan. [Lapisan bertype](/guide/typed-queries) yang opsional memeriksa type nilai filter dan join lewat `#[derive(Table)]`, dan `kiseri schema:generate` menulis struct-nya dari databasemu.

</details>

<details id="which-async-runtime-do-i-need">
<summary>Async runtime apa yang saya butuhkan?</summary>

SQLite dan DuckDB tidak butuh runtime: koneksinya berjalan di thread sendiri, dan executor apa pun bisa dipakai. Postgres berjalan di tokio secara default, atau smol, atau runtime apa pun yang mengimplementasikan trait `Runtime`. Driver libSQL, MySQL, SQL Server, dan ClickHouse hanya berjalan di tokio. Lihat [driver resmi](/guide/drivers/official).

</details>

<details id="which-release-added-which-database">
<summary>Database mana hadir di rilis mana?</summary>

Turso dan libSQL sudah hadir di v0.2.0, MySQL di v0.3.0, MariaDB di v0.4.0, DuckDB di v0.6.0, SQL Server di v0.7.0, [Neon](/guide/drivers/official/neon) di v0.8.0, dan [ClickHouse](/guide/drivers/official/clickhouse) di v0.9.0. Belum ada database lain yang dijadwalkan.

</details>

<details id="is-kiseri-released">
<summary>Apakah Kiseri sudah dirilis?</summary>

Sudah. v0.11.0 adalah rilis terbaru, dan ada di crates.io ([instalasi](/guide/installation)). Kiseri masih di tahap awal dan aktif dikembangkan: sudah bisa dipakai, dan test-nya berjalan di database SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, dan ClickHouse sungguhan, tetapi belum teruji di production. Sebelum 1.0 tidak ada backward compatibility: rilis yang mengubah API menaikkan nomor minor dan menghapus API lama.

</details>

<details id="can-i-use-kiseri-in-a-commercial-or-closed-source-project">
<summary>Bolehkah memakai Kiseri di proyek komersial atau closed-source?</summary>

Boleh. Kiseri berlisensi `MIT OR Apache-2.0`, jadi kamu memilih salah satu lisensi, dan keduanya mengizinkan pemakaian komersial dan closed-source selama kamu mengikuti ketentuannya: pertahankan pemberitahuan hak cipta dan lisensi saat kamu mendistribusikan kodenya. Setiap crate di crates.io membawa kedua file lisensi. Kontribusi yang kamu kirim dilisensikan dengan cara yang sama, di bawah kedua lisensi tanpa ketentuan tambahan, seperti yang tertulis di [README](https://github.com/riipandi/kiseri#license).

Kontribusi sangat diterima dan saya dorong. Saya memberi Kiseri dua lisensi, MIT dan Apache 2.0, supaya sefleksibel mungkin dan cocok dengan beragam lisensi driver database yang dipakai Kiseri.

</details>
