---
title: Struct insert dan update
description: Struct NewWizard dan WizardPatch yang ditulis #[derive(Table)], dan atribut yang menyatakan kolom mana yang diisi database.
---

# Struct insert dan update

:::warning Belum dirilis
Typed query sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Selain handle, `#[derive(Table)]` menulis dua struct untuk struct `Wizard`, sehingga insert atau update adalah nilai bertipe, bukan daftar pasangan nama dan nilai. Keduanya punya visibilitas `Wizard`, dan men-derive `Debug`, `Clone`, serta `PartialEq` (patch juga `Default`), jadi tipe field-nya perlu memenuhi itu juga. Snippet memakai `Wizard` dari [Typed query](/guide/typed-queries#derive-a-table), dengan `year` ditandai `#[kiseri(db_default)]`.

```rust
use kiseri::table::Table;

#[derive(Debug, Table)]
struct Wizard {
    #[kiseri(generated)]
    id: i64,
    first_name: String,
    last_name: String,
    house_id: Option<i64>,
    #[kiseri(db_default)]
    year: i64,
}
```

## Insert

`NewWizard` adalah satu row untuk disisipkan. Ia punya field untuk setiap kolom kecuali yang `generated`, dan `values` menerima satu, atau `Vec` atau array berisi beberapa:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .insert_into(Wizard::TABLE)
    .values(vec![
        NewWizard { first_name: "Harry".into(), last_name: "Potter".into(), house_id: Some(1), year: Some(5) },
        NewWizard { first_name: "Hermione".into(), last_name: "Granger".into(), house_id: Some(1), year: None },
    ])
    .compile()?;

println!("{}", query.sql);
```

```text
insert into "wizard" ("first_name", "last_name", "house_id", "year") values ($1, $2, $3, $4), ($5, $6, $7, default)
```

Field `db_default` berupa `Option` di `NewWizard`, dan `None` berarti "default kolom". Pada insert satu row, kolomnya dilewati; di antara beberapa row yang berbeda, ia ditulis sebagai `default`. SQLite menulis `default` itu sebagai `null`, jadi di SQLite kolom `not null` yang punya default butuh nilai di setiap row insert multi-row, atau satu insert per row. Pada kolom nullable, field-nya berupa `Option<Option<_>>`, tempat `Some(None)` menulis `null`.

## Update

`WizardPatch` memuat kolom yang akan diubah. Setiap field berupa `Option`: `None` membiarkan kolom, `Some` menulisnya, dan pada kolom nullable `Some(None)` menulis `null`. `set_from` menerimanya:

```rust
let query = db
    .update_table(Wizard::TABLE)
    .set_from(WizardPatch { year: Some(6), house_id: Some(None), ..Default::default() })
    .and_where(Wizard::LAST_NAME, "=", "Potter")
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
update "wizard" set "house_id" = $1, "year" = $2 where "wizard"."last_name" = $3
[Null, I64(6), Text("Potter")]
```

Patch tanpa field `Some` tidak punya apa pun untuk di-set, dan `compile()` mengembalikan `Error::EmptyUpdate` sebelum database melihat apa pun.

## Atribut

| Atribut | Efek pada `NewWizard` | Efek pada `WizardPatch` |
| --- | --- | --- |
| tidak ada | Field wajib bertipe kolom | `Option` dari tipe itu |
| `#[kiseri(generated)]` | Field dilewati: database yang menulis kolomnya (identity, serial, atau kolom hasil komputasi) | Dilewati |
| `#[kiseri(generated, updatable)]` | Dilewati | Field `Option`: kolom di-generate saat insert, dan kamu boleh mengubahnya |
| `#[kiseri(db_default)]` | Field `Option`; `None` menyerahkan kolom ke defaultnya | `Option` dari tipe itu |

`generated` dan `db_default` saling meniadakan. `default` bukan atribut untuk ini: pada struct `FromRow` atau `Table`, artinya `Default::default()` ketika kolom tidak ada di row. Field `try_from` menyimpan tipe sumbernya di kedua struct, dan field `json` menyimpan `serde_json::Value` yang kamu serialisasi sendiri, karena insert tidak boleh gagal di tengah jalan.

## Trait di baliknya

`NewWizard` mengimplementasikan `IntoRow` dan `WizardPatch` mengimplementasikan `IntoAssignments`, keduanya item publik `kiseri`. `Vec` atau array berisi nilai `IntoRow` adalah `IntoRows`, yang diterima `values`. Kamu bisa mengimplementasikan trait ini untuk struct buatanmu sendiri yang tidak di-derive.
