---
title: Plugin bawaan
description: Empat plugin yang dibawa Kiseri, WithSchema, CamelCase, ParseJsonResults, dan DeduplicateJoins, dan apa yang dilakukan masing-masing pada query atau row-nya.
---

# Plugin bawaan

Empat plugin ada di `kiseri::plugin`. Masing-masing dipasang dengan `with_plugin` (lihat [Memasang plugin](/guide/plugins#install-a-plugin)), dan `ParseJsonResults` membutuhkan feature `json`.

| Plugin | Fungsinya | Versi Kysely |
| --- | --- | --- |
| [`WithSchema`](/guide/plugins/built-in/with-schema) | Menaruh schema di depan setiap tabel | `WithSchemaPlugin` |
| [`CamelCase`](/guide/plugins/built-in/camel-case) | Mengubah setiap identifier di query menjadi snake case, dan kolom row menjadi camel case | `CamelCasePlugin` |
| [`ParseJsonResults`](/guide/plugins/built-in/parse-json-results) | Mengubah teks JSON di row menjadi `Value::Json` (feature `json`) | `ParseJSONResultsPlugin` |
| [`DeduplicateJoins`](/guide/plugins/built-in/deduplicate-joins) | Membuang join yang sudah ada di query | `DeduplicateJoinsPlugin` |

Kysely membutuhkan plugin, `HandleEmptyInListsPlugin`, untuk dua perbaikan yang sudah dilakukan compiler Kiseri: ia menulis `in ()` sebagai `1 = 0`, dan perbandingan dengan `None` sebagai `is null`. Plugin seperti itu tidak ada di sini.

## Langkah berikutnya

- [Menulis plugin](/guide/plugins/writing) menunjukkan cara membuat plugin sendiri.
