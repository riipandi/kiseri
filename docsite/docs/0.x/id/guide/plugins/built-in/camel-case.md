---
title: CamelCase
description: CamelCase membuat kode bisa memakai nama camelCase di atas database snake_case.
---

# CamelCase

`CamelCase::new()` mengubah setiap identifier query menjadi snake case: tabel, kolom, alias, nama CTE. Raw SQL, nama function, anggota JSON path, dan nilai dibiarkan. Ia mengubah setiap nama kolom hasil menjadi camel case. Dengan feature `json`, ia juga mengubah key objek JSON di hasil, dan objek di dalam array, kecuali kamu mematikannya.

| Method | Efek |
| --- | --- |
| `upper_case(true)` | Menulis `FIRST_NAME`, dan membaca kembali kolom huruf besar |
| `underscore_before_digits(true)` | `address1` menjadi `address_1` |
| `underscore_between_uppercase_letters(true)` | `userID` menjadi `user_i_d`, bukan `user_id` |
| `maintain_nested_object_keys(true)` | Membiarkan key di dalam nilai JSON seperti yang ditulis database |

## Langkah berikutnya

- [Plugin bawaan](/guide/plugins/built-in) mendaftar keempatnya, beserta plugin Kysely yang masing-masing tiru.
- [ParseJsonResults](/guide/plugins/built-in/parse-json-results) mengubah teks JSON di row menjadi objek, sebelum `CamelCase` membaca key-nya.
- [Menulis plugin](/guide/plugins/writing) menunjukkan cara membuat plugin sendiri.
