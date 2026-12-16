---
title: Decode row ke struct
description: Derive FromRow untuk men-decode row ke struct milikmu, dan atribut yang mengganti nama, memberi default, atau mengonversi sebuah field.
---

# Decode row ke struct

:::warning Belum dirilis
Menjalankan query sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Snippet memakai tabel `house` dan `wizard` serta `db` dari [ikhtisar](/guide/running-queries); `run_statement` adalah helper dari [Schema untuk dijalankan](/guide/running-queries#a-schema-to-run-against). Semuanya berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

Aktifkan feature `macros` pada `kiseri` dan derive `FromRow`. Setiap field dibaca dari kolom bernama sama dengan `Row::get`:

```rust
use kiseri::FromRow;

#[derive(Debug, FromRow)]
struct Wizard {
    first_name: String,
    last_name: String,
    wand: Option<String>,
}

let wizards = db
    .select_from("wizard")
    .select(["first_name", "last_name", "wand"])
    .order_by("first_name")
    .execute_as::<Wizard>()
    .await?;
println!("{wizards:?}");

let riddle = db
    .select_from("wizard")
    .select(["first_name", "last_name", "wand"])
    .and_where("last_name", "=", "Riddle")
    .execute_take_first_or_throw_as::<Wizard>()
    .await;
println!("{riddle:?}");
```

```text
[Wizard { first_name: "Draco", last_name: "Malfoy", wand: None }, Wizard { first_name: "Harry", last_name: "Potter", wand: Some("Holly") }, Wizard { first_name: "Hermione", last_name: "Granger", wand: None }]
Err(NoResult)
```

Derive ini berlaku untuk struct dengan field bernama. Tuple struct, enum, atau union adalah error kompilasi.

## Atribut {#attributes}

`#[kiseri(...)]` mengubah cara sebuah kolom dibaca. Satu atribut dipasang pada struct:

| Atribut | Efek |
| --- | --- |
| `rename_all = "camelCase"` | Memetakan setiap nama field ke nama kolom berdasarkan sebuah aturan: `snake_case`, `lowercase`, `UPPERCASE`, `camelCase`, `PascalCase`, `SCREAMING_SNAKE_CASE`, atau `kebab-case` |

Sisanya dipasang pada field:

| Atribut | Efek |
| --- | --- |
| `rename = "column"` | Membaca kolom ini sebagai ganti nama field. Menang atas `rename_all` |
| `default` | Memakai `Default::default()` ketika kolom tidak ada di row. Kolom yang ada tetapi gagal di-decode tetap gagal |
| `try_from = "i64"` | Membaca kolom sebagai tipe itu, lalu mengonversi dengan `TryFrom`. Konversi yang gagal adalah `Error::Decode` |
| `json` | Membaca kolom JSON dan men-deserialize-nya ke tipe field, yang harus mengimplementasikan `serde::Deserialize`. Butuh feature `json`. `null` SQL terbaca sebagai JSON `null`, jadi field `Option` mendapat `None` |
| `flatten` | Membaca field dari row yang sama dengan `FromRow`-nya sendiri, tanpa mengambil kolom tersendiri |

`flatten` hanya bisa digabung dengan `default`. `json`, `try_from`, dan `flatten` saling meniadakan.

```rust
use kiseri::FromRow;
use serde::Deserialize;

#[derive(Debug, FromRow)]
struct Wand {
    wood: String,
    core: String,
}

#[derive(Debug, Deserialize)]
struct Spell {
    name: String,
}

#[derive(Debug, FromRow)]
#[kiseri(rename_all = "camelCase")]
struct Student {
    first_name: String,
    #[kiseri(rename = "houseName")]
    house: String,
    #[kiseri(default)]
    owl: String,
    #[kiseri(try_from = "i64")]
    year: u8,
    #[kiseri(json)]
    spells: Vec<Spell>,
    #[kiseri(flatten)]
    wand: Wand,
}

run_statement(
    &driver,
    "create table student (firstName text, houseName text, year integer, spells text, wood text, core text)",
)
.await?;
db.insert_into("student")
    .values([
        ("firstName", "Hermione".into()),
        ("houseName", "Gryffindor".into()),
        ("year", 5.into()),
        ("spells", r#"[{"name": "Alohomora"}]"#.into()),
        ("wood", "Vine".into()),
        ("core", "Dragon heartstring".into()),
    ])
    .execute_result()
    .await?;

let students = db.select_from("student").select_all().execute_as::<Student>().await?;
println!("{students:?}");
```

```text
[Student { first_name: "Hermione", house: "Gryffindor", owl: "", year: 5, spells: [Spell { name: "Alohomora" }], wand: Wand { wood: "Vine", core: "Dragon heartstring" } }]
```

Di sini `first_name` membaca kolom `firstName`, dan `owl` mengambil `String::default()` karena tabel tidak punya kolom itu. Snippet ini butuh `kiseri` dengan `macros` dan `json`, serta `serde` dengan feature `derive`.
