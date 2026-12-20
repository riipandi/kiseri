---
title: DeduplicateJoins
description: DeduplicateJoins membuang join yang mengulang join sebelumnya di query yang sama.
---

# DeduplicateJoins

`DeduplicateJoins::new()` membuang join yang sama dengan join sebelumnya di select, update, atau delete yang sama: type, tabel, alias, dan kondisi yang sama, dengan nilai bind yang sama. Yang pertama dipertahankan, jadi urutan join terjaga. Ini memungkinkan kode menambahkan join yang dibutuhkannya satu helper demi satu:

Contoh memakai `db`, `Kiseri` yang dibuat di [Memasang plugin](/guide/plugins#install-a-plugin).

```rust
use kiseri::plugin::DeduplicateJoins;

let dedup = db.with_plugin(DeduplicateJoins::new());
let query = dedup
    .select_from("wizard")
    .inner_join("house", "house.id", "wizard.house_id")
    .inner_join("house", "house.id", "wizard.house_id")
    .select_all()
    .compile()?;
println!("{}", query.sql);
```

```text
select * from "wizard" inner join "house" on "house"."id" = "wizard"."house_id"
```

## Langkah berikutnya

- [Plugin bawaan](/guide/plugins/built-in) mendaftar keempatnya, beserta plugin Kysely yang masing-masing tiru.
- [Menulis plugin](/guide/plugins/writing) menunjukkan cara membuat plugin sendiri.
