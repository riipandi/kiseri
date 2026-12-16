---
title: Perintah sql
description: Jalankan satu statement SQL dari terminal dan cetak hasilnya sebagai tabel atau JSON.
---

# Perintah `sql`

:::warning Belum dirilis
Perintah `sql` sudah jalan di repositori, di SQLite dan Postgres. Belum ada yang dirilis, dan nama serta flag bisa berubah sebelum v0.1.0. [Perintah `kiseri`](/guide/cli) menjelaskan cara membangun binary dari checkout.
:::

`kiseri sql "<query>" [--json]` menjalankan satu statement dan mencetak hasilnya. Teksnya dikirim ke database apa adanya, tanpa parameter, seperti `psql -c`. Perintah ini tidak dijaga: `sql` menjalankan `drop table` semudah `select`, terhadap database apa pun yang disebut URL, jadi periksa URL-nya.

Hasil yang berisi row dicetak sebagai tabel teks: nama kolom, garis tanda hubung, satu baris per row, dan jumlah row. Setiap kolom diberi padding selebar sel terlebarnya, dan yang terakhir tidak diberi padding.

```text
rival  n  r    t    b
-----  -  ---  ---  ------
NULL   1  2.5  Ron  \xcafe
(1 row)
```

Dengan `--json`, statement yang sama mencetak satu array berisi satu objek per row, dengan key berurutan sesuai kolom:

```json
[{"rival":null,"n":1,"r":2.5,"t":"Ron","b":"\\xcafe"}]
```

Nama kolom yang berulang mempertahankan kedua member-nya, yang akan digabung oleh library objek JSON.

Cara sebuah nilai dicetak:

| Nilai | Teks | JSON |
| --- | --- | --- |
| `NULL` | `NULL` | `null` |
| Boolean | `true`, `false` | `true`, `false` |
| Integer, real | `1`, `2.5` (real tetap memakai titiknya: `1.0`) | angka. Real NaN atau tak terhingga menjadi `null` |
| Teks | Apa adanya, kecuali line break, carriage return, dan tab tampil sebagai `\n`, `\r`, `\t`, supaya satu row tetap satu baris, dan karakter kontrol lain atau bidirectional override tampil sebagai `\u{1b}`, supaya nilai tidak bisa mengendalikan terminalmu. Nama kolom mendapat perlakuan yang sama | String |
| Blob | `\x` dan hex huruf kecil, seperti Postgres mencetak `bytea` | Teks yang sama sebagai string |
| Date, time, timestamp | ISO 8601. `timestamptz` adalah RFC 3339 dalam UTC | String |
| UUID | Dengan tanda hubung | String |
| JSON, `jsonb` | Ringkas, key diurutkan | Nilai bersarang, bukan string |

Date, UUID, dan JSON berasal dari kolom Postgres. SQLite menyimpannya sebagai teks atau blob biasa dan mengembalikannya begitu. Type kolom Postgres yang tidak punya nilai di `kiseri` gagal dengan pesan driver; meng-cast-nya di query (`::text`) adalah jalan keluarnya.

Statement yang tidak mengembalikan row tercetak berbeda di dua mode. Statement yang dihitung database (`insert`, `update`, `delete`, atau DDL) melaporkan jumlahnya, dan statement lain, seperti `select` yang tidak cocok dengan apa pun, melaporkan tanpa row. Array JSON tetap di stdout supaya skrip selalu bisa mem-parse-nya, dan jumlahnya masuk ke stderr:

| Statement | stdout teks | stdout `--json` | stderr `--json` |
| --- | --- | --- | --- |
| `select` tanpa kecocokan | `(0 rows)` | `[]` | kosong |
| `update` yang mengubah satu row | `1 row affected` | `[]` | `1 row affected` |
| `create table` | `0 rows affected` | `[]` | `0 rows affected` |

Statement yang gagal keluar dengan kode 1 beserta pesan database sendiri:

```text
error: database error: near "selct": syntax error (code 1)
```
