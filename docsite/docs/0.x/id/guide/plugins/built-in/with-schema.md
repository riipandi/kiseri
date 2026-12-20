---
title: WithSchema
description: WithSchema menulis schema di depan setiap tabel yang disebut sebuah query.
---

# WithSchema

`WithSchema::new(schema)` menulis schema di depan setiap tabel yang disebut query: tabel di `from`, join, `into`, `update`, dan `using`, bagian tabel dari referensi kolom, dan tabel yang ditunjuk foreign key. Alias tidak disentuh, tabel yang sudah punya schema mempertahankannya, dan nama yang didefinisikan clause `with` bukan tabel, jadi tetap seperti yang ditulis. Subquery mengualifikasi tabelnya sendiri.

Contoh memakai `db`, `Kiseri` yang dibuat di [Memasang plugin](/guide/plugins#install-a-plugin).

```rust
let hogwarts = db.with_schema("hogwarts");

let query = hogwarts
    .select_from("wizard as w")
    .inner_join("house", "house.id", "w.house_id")
    .select(["w.first_name", "house.name"])
    .compile()?;
println!("{}", query.sql);
```

```text
select "w"."first_name", "hogwarts"."house"."name" from "hogwarts"."wizard" as "w" inner join "hogwarts"."house" on "hogwarts"."house"."id" = "w"."house_id"
```

Schema dikutip sebagai identifier. SQLite tidak punya schema, jadi di sana namanya harus berupa database yang di-attach (`attach database 'archive.db' as archive`). `json_agg(wizard)` dan `to_json(wizard)` menerima argumen tabel yang merupakan row, bukan nama, dan dibiarkan seperti yang ditulis.

## Langkah berikutnya

- [Plugin bawaan](/guide/plugins/built-in) mendaftar keempatnya, beserta plugin Kysely yang masing-masing tiru.
- [Menulis plugin](/guide/plugins/writing) menunjukkan cara membuat plugin sendiri.
