---
title: Migration SQL
description: Tulis migration sebagai file SQL, dengan bagian up dan down, marker untuk statement yang berisi titik koma, dan marker untuk berjalan di luar transaksi.
---

# Migration SQL

Migration SQL adalah file bernama `<version>_<name>.sql` (lihat [nama dan urutan](/guide/migrations#name-and-order)) dengan bagian up dan bagian down yang opsional. Halaman ini membahas marker, cara sebuah file dipecah menjadi statement, dan statement yang tidak bisa berjalan di dalam transaksi.

## Format file

File SQL punya bagian up dan bagian down yang opsional, masing-masing dibuka oleh marker komentar yang dimulai di kolom pertama. Marker memakai huruf kecil dan kebab-case:

```sql
-- +kiseri-up
create table house (
    id integer primary key,
    name text not null unique
);

-- +kiseri-down
drop table house;
```

Satu bagian memuat sejumlah statement. Di luar sebuah blok, statement berakhir pada baris yang kata terakhirnya sebelum komentar `--` diakhiri `;`. Setiap statement dikirim ke database sendiri-sendiri, karena Postgres menyiapkan satu statement dalam satu waktu. File tanpa marker `-- +kiseri-up`, marker yang tidak dikenal parser, atau blok yang tidak pernah ditutup adalah error yang menyebut file dan barisnya. Penulisan ala Goose (`-- +kiseri Up`, dengan huruf apa pun) juga error, dan pesannya menyebut marker yang harus dipakai: ``use `-- +kiseri-up` instead of `-- +kiseri Up` ``.

| Marker | Artinya |
| --- | --- |
| `-- +kiseri-up` | Memulai statement yang menerapkan migration. Wajib |
| `-- +kiseri-down` | Memulai statement yang membatalkannya. Tanpa ini, migration tidak bisa di-rollback |
| `-- +kiseri-no-transaction` | Menjalankan migration di luar transaksi. [Di bawah](#statements-that-cannot-run-in-a-transaction) |
| `-- +kiseri-statement-begin` dan `-- +kiseri-statement-end` | Membungkus satu statement yang berisi titik koma, seperti function Postgres |

## Statement yang berisi titik koma

Pemindaian bekerja per baris. Baris yang mengakhiri string literal atau body `$$` dengan `;` akan mengakhiri statement terlalu cepat, jadi taruh statement seperti itu di antara `-- +kiseri-statement-begin` dan `-- +kiseri-statement-end`:

```sql
-- +kiseri-up
-- +kiseri-statement-begin
create function house_count() returns bigint as $$
begin
    return (select count(*) from house);
end;
$$ language plpgsql;
-- +kiseri-statement-end

-- +kiseri-down
drop function house_count();
```

## Statement yang tidak bisa berjalan dalam transaksi {#statements-that-cannot-run-in-a-transaction}

Beberapa statement menolak berjalan di dalam transaksi. `create index concurrently` di Postgres, yang membangun index tanpa memblokir write, adalah yang paling umum. Taruh `-- +kiseri-no-transaction` di baris pertama file SQL, atau `pub const TRANSACTION: bool = false;` di file Rust:

```sql
-- +kiseri-no-transaction
-- +kiseri-up
create index concurrently wizard_names_idx on wizard (last_name, first_name);

-- +kiseri-down
drop index concurrently wizard_names_idx;
```

Migration seperti ini berjalan sendiri. Kalau gagal di tengah jalan, statement sebelumnya tetap ada, dan tidak ada row yang ditulis, jadi batasi migration seperti ini pada satu statement masing-masing. MySQL menjalankan setiap migration dengan cara ini: lihat [Database yang tidak bisa me-rollback DDL](/guide/migrations#databases-that-cannot-roll-back-ddl).

## Selanjutnya

- [Migration Rust](/guide/migrations/rust) adalah jenis lainnya, dan `pub const TRANSACTION: bool = false;` adalah bentuk `-- +kiseri-no-transaction` untuknya.
- [Menjalankan migration](/guide/migrations/running) menerapkan file-file itu, dari terminal atau dari kodemu.
