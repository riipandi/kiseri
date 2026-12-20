---
title: ParseJsonResults
description: ParseJsonResults mengubah teks JSON yang dikembalikan database menjadi Value::Json.
---

# ParseJsonResults

SQLite tidak punya type JSON, jadi `json_object` dan `json_group_array` mengembalikan teks. `ParseJsonResults::new()` mem-parse setiap nilai teks yang diawali `{` dan diakhiri `}`, atau diawali `[` dan diakhiri `]`, menjadi `Value::Json`. Teks yang tidak bisa di-parse tetap menjadi teks. Ia juga mem-parse string di dalam nilai hasil parse yang tampak seperti JSON. Pasang sebelum `CamelCase`, supaya key sudah berupa objek ketika `CamelCase` membacanya:

```rust
use kiseri::Value;
use kiseri::plugin::{CamelCase, ParseJsonResults};
use kiseri_sqlite::helpers::json_array_from;

// `plain` is a `Kiseri` over the `house` and `wizard` tables of "Running queries".
let db = plain
    .with_plugin(ParseJsonResults::new())
    .with_plugin(CamelCase::new());

let wizards = json_array_from(
    db.select_from("wizard")
        .select(["first_name", "last_name"])
        .and_where_ref("wizard.house_id", "=", "house.id")
        .order_by("wizard.id"),
)?;
let house = db
    .select_from("house")
    .select("name")
    .select_expr(|_| [wizards.as_("wizardList")])
    .execute_take_first_or_throw()
    .await?;

if let Value::Json(json) = house.get::<Value>("wizardList")? {
    println!("{json}");
}
```

```text
[{"firstName":"Harry","lastName":"Potter"},{"firstName":"Hermione","lastName":"Granger"}]
```

## Langkah berikutnya

- [Plugin bawaan](/guide/plugins/built-in) mendaftar keempatnya, beserta plugin Kysely yang masing-masing tiru.
- [CamelCase](/guide/plugins/built-in/camel-case) membaca key objek yang di-parse plugin ini.
- [Menulis plugin](/guide/plugins/writing) menunjukkan cara membuat plugin sendiri.
