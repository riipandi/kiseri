---
title: Membaca schema
description: Cantumkan tabel, view, dan kolom sebuah database dengan introspeksi, dan sembunyikan tabel migration.
---

# Membaca schema

:::warning Belum dirilis
Schema builder sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Snippet memakai `db` dari [ikhtisar](/guide/schema) dan tabel dari [Tabel](/guide/schema/tables), dan berjalan di dalam `async fn` yang mengembalikan `kiseri::Result<()>`.

`db.introspection()` membaca apa yang dimiliki sebuah database. `get_tables()` mengembalikan setiap tabel dan view beserta kolomnya, dan `get_schemas()` mencantumkan schema dari database yang memilikinya.

```rust
for table in db.introspection().get_tables().await? {
    println!("{} (view: {})", table.name, table.is_view);
    for column in &table.columns {
        println!("  {} {} nullable={}", column.name, column.data_type, column.is_nullable);
    }
}
```

Di SQLite, hasilnya:

```text
artifact (view: false)
  id INTEGER nullable=true
  name TEXT nullable=true
house (view: false)
  id INTEGER nullable=true
  name TEXT nullable=false
```

Kolom membawa `name`, `data_type`, `data_type_schema`, `is_nullable`, `is_auto_incrementing`, `has_default_value`, dan `comment`. Tipenya adalah nama yang dilaporkan database, jadi Postgres menyebut `int4` di tempat kamu menulis `integer`. Tabel membawa `name`, `schema`, `is_view`, `is_foreign`, dan `columns`.

`get_tables()` tidak menyertakan tabel milik migrator sendiri (`kiseri_migration`) dan tabel internal `sqlite_` milik SQLite. `get_tables_with(DatabaseMetadataOptions { with_internal_tables: true, ..Default::default() })` menyertakannya. Pemanggilan berjalan lewat handle mana pun yang kamu panggil, jadi `trx.introspection()` melihat perubahan transaksi yang belum di-commit.

Kalau kamu mengganti nama tabel migrator dengan `.table(...)`, beri tahu introspector nama yang sama lewat `migration_table`, atau tabel itu dicantumkan seperti tabel lain. Ia menerima `table` atau `schema.table`, seperti `.table(...)`:

```rust
use kiseri::introspection::DatabaseMetadataOptions;

db.schema().create_table("spell_log").add_column("name", "text").execute().await?;
db.schema().create_table("wizard").add_column("name", "text").execute().await?;

let options = DatabaseMetadataOptions {
    migration_table: Some("spell_log".to_owned()),
    ..Default::default()
};
for table in db.introspection().get_tables_with(options).await? {
    println!("{}", table.name);
}
```

`spell_log` tidak dicantumkan dan `wizard` dicantumkan. Dengan `migration_table` diatur, `kiseri_migration` tidak lagi disembunyikan, jadi tabel dengan nama itu akan muncul. Di Postgres, nama tanpa schema menyembunyikan tabel itu di setiap schema, dan `schema.table` menyembunyikannya hanya di schema itu. SQLite tidak punya schema: `main.spell_log` menyembunyikan `spell_log`, dan nama schema lain tidak menyembunyikan apa pun. `with_internal_tables: true` mencantumkan setiap tabel apa pun isi `migration_table`. Nama yang kosong atau punya lebih dari dua bagian menghasilkan `Error::InvalidReference`.
