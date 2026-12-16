---
title: Bekerja dengan LLM
description: Arahkan coding agent ke docs Kiseri dengan llms.txt, llms-full.txt, dan markdown per halaman, sesuaikan docs dengan checkout lokal, dan periksa SQL yang ditulis agent.
---

# Bekerja dengan LLM

Docs ini ditulis untuk manusia, dan diterbitkan juga dalam bentuk yang bisa dibaca LLM: setiap halaman juga tersedia sebagai markdown biasa, dan dua file indeks mendaftarkannya. Coding agent yang membaca ini menulis kode Kiseri lebih baik daripada yang menebak dari ingatan, karena Kiseri masih baru dan API-nya belum dirilis.

## Yang diterbitkan situs

| URL | Isinya |
| --- | --- |
| [`llms.txt`](https://riipandi.github.io/kiseri/llms.txt) | Indeks: judul setiap halaman, link markdown-nya, dan deskripsi satu kalimat. Cukup kecil untuk dibaca lebih dulu |
| [`llms-full.txt`](https://riipandi.github.io/kiseri/llms-full.txt) | Semua halaman dalam satu file. Besar, jadi pakai ketika agent perlu memegang seluruh dokumentasi sekaligus |
| `<page>.md` | Satu halaman sebagai markdown: tambahkan `.md` ke URL halaman, seperti <https://riipandi.github.io/kiseri/guide/query-builder/joins.md> |

Setiap halaman juga punya tombol **Copy Markdown** di bawah judulnya, yang menyalin markdown yang sama, jadi kamu bisa menempelkan halaman ke chat.

## Arahkan agent ke docs

Berikan indeks ke agent dan biarkan ia mengambil halaman yang dibutuhkan:

```text
Read https://riipandi.github.io/kiseri/llms.txt, then fetch the pages that
cover what you are about to write before you write it.
```

Untuk proyek yang memakai Kiseri, taruh dua baris yang sama di file yang dibaca agent-mu di awal sesi, seperti `AGENTS.md`. Agent yang tidak bisa mengambil URL bisa diberi `llms-full.txt` sebagai file.

## Sesuaikan versinya

Halaman menjelaskan repositori di `main`, dan version selector menampilkan `0.x`. Kiseri belum dirilis: crate di crates.io (0.0.0) belum punya API. Suruh agent bergantung pada checkout lokal lewat path, dan jangan menambahkan `kiseri = "0.0.0"`: lihat [Instalasi](/guide/installation#try-the-library). Nama bisa berubah sebelum v0.1.0, jadi ketika docs dan checkout berbeda, source di checkout yang benar, dan [catatan rilis](/releases) menjelaskan apa yang berubah.

## Contoh prompt

```text
Write a function that lists the wizards of one house with Kiseri, on SQLite.

Read https://riipandi.github.io/kiseri/llms.txt first. Kiseri is unreleased,
so depend on the checkout at ../kiseri by path, not on crates.io. Build the
query with the query builder, call compile() and show me the SQL and the
parameters, and only then run it with execute(). Bind every value; do not
build SQL text from input.
```

## Tips

- **Minta `compile()` sebelum `execute()`.** SQL dan parameter adalah data biasa, jadi kamu bisa memeriksanya tanpa database, dan instance `SqliteDialect::compile_only()` tidak butuh driver sama sekali. Lihat [Bagaimana query berjalan](/guide/how-a-query-runs).
- **Harapkan nama ala Kysely.** Agent mengenal [Kysely](https://kysely.dev) dengan baik dan bisa membawa nama camel case-nya. Builder Kiseri memakai `snake_case`, dan filter adalah `and_where`, bukan `where`.
- **Jauhkan input dari raw SQL.** `sql::raw` sengaja hanya menerima string literal, dan nilai masuk ke `and_where` sebagai parameter yang di-bind: lihat [Raw SQL](/guide/query-builder/raw-sql).
- **Tunjuk sebuah contoh.** [Contoh](/guide/examples) adalah program kecil yang jalan, jadi agent bisa menyalin bentuk yang berfungsi.

## Untuk kontributor

Agent yang mengerjakan Kiseri sendiri punya instruksi di repositori: [`AGENTS.md`](https://github.com/riipandi/kiseri/blob/main/AGENTS.md) berisi aturan yang selalu berlaku, dan [`.agents/docs/`](https://github.com/riipandi/kiseri/tree/main/.agents/docs) berisi layout, perintah, arsitektur, dan daftar perbedaan dari Kysely. Semuanya ditulis untuk agent, dan [Berkontribusi](/guide/contributing) adalah halaman untuk manusia.
