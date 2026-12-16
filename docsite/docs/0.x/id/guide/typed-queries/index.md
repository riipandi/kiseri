---
title: Typed query
description: Derive Table untuk mendapat handle tabel dan kolom yang diterima setiap builder sebagai ganti string, filter yang menolak nilai bertipe salah saat kompilasi, dan struct yang sama sebagai row.
---

# Typed query

:::warning Belum dirilis
Typed query sudah berjalan di repositori untuk SQLite dan Postgres. Belum ada yang dirilis, dan nama serta signature bisa berubah sebelum v0.1.0. Lihat [Instalasi](/guide/installation#try-the-library).
:::

Tabel dan kolom di [query builder](/guide/query-builder) berupa string, jadi typo atau nilai bertipe salah menjadi error dari database saat query dijalankan. Lapisan bertipe bersifat opsional dan membangun query yang sama: `#[derive(Table)]` pada sebuah struct memberimu handle untuk tabel dan satu handle untuk setiap kolom, dan builder menerima handle di mana pun mereka menerima nama. Handle tahu tipe Rust kolomnya, sehingga filter dengan jenis nilai yang salah tidak akan dikompilasi.

Yang diperiksa adalah apa yang kamu tulis, bukan apa yang kamu pilih. Tidak ada tipe hasil yang disimpulkan dari kolom yang kamu pilih: kamu sendiri yang memilih struct untuk membaca row, seperti pada [`FromRow`](/guide/running-queries/from-row).

Snippet memakai `compile_only()` untuk menampilkan SQL, dan berjalan di dalam fungsi yang mengembalikan `kiseri::Result<()>`. [`sqlite-typed-queries`](https://github.com/riipandi/kiseri/tree/main/examples/sqlite-typed-queries) menjalankan pemanggilan yang sama terhadap database.

## Derive sebuah tabel {#derive-a-table}

Aktifkan feature `macros` pada `kiseri`, impor derive dari `kiseri::table`, lalu pasang pada struct dengan field bernama, satu field per kolom:

```rust
use kiseri::table::Table;

#[derive(Debug, Table)]
struct House {
    id: i64,
    name: String,
}

#[derive(Debug, Table)]
struct Wizard {
    #[kiseri(generated)]
    id: i64,
    first_name: String,
    last_name: String,
    house_id: Option<i64>,
    year: i64,
}
```

Derive menulis item berikut pada `Wizard`:

| Item | Isinya |
| --- | --- |
| `Wizard::TABLE` | Handle tabel, `"wizard"`. Nama tabel adalah nama struct dalam snake case dan tidak pernah dijamakkan (`WizardHouse` menjadi `wizard_house`) |
| `Wizard::FIRST_NAME` | Handle sebuah kolom, satu konstanta per field dalam huruf besar. Tipe nilainya adalah tipe field |
| `FromRow` | Struct membaca row, jadi `execute_as::<Wizard>()` bisa dipakai. Jangan derive `FromRow` juga |
| `NewWizard`, `WizardPatch` | Struct untuk [insert dan update](/guide/typed-queries/writes) |

Atribut [`FromRow`](/guide/running-queries/from-row#attributes) berlaku di sini (`rename`, `rename_all`, `default`, `flatten`, `try_from`, `json`). Tiga atribut lain khusus untuk tabel:

| Atribut | Letak | Efek |
| --- | --- | --- |
| `table = "name"` | struct | Nama tabel, kalau bukan nama struct dalam snake case |
| `schema = "name"` | struct | Schema, ditulis sebelum tabel: `"hogwarts"."wizard"` |
| `generated`, `db_default`, `updatable` | field | Apa yang diisi database, untuk [struct insert dan update](/guide/typed-queries/writes) |

Struct tidak boleh generic, dan field bernama `table` adalah error karena `TABLE` adalah handle tabel itu sendiri: beri field nama lain dan pertahankan kolomnya dengan `#[kiseri(rename = "table")]`. Konstanta mengikuti visibilitas struct.

## Handle di dalam query

Handle dipakai di tempat nama tabel atau kolom: `select_from`, `select`, `and_where`, `order_by`, `group_by`, dan lainnya. Handle kolom menulis tabelnya juga (`"wizard"."year"`, dengan schema kalau struct menyebutkannya), karena handle sama mungkin muncul di sebuah join seperti di query satu tabel:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from(Wizard::TABLE)
    .select((Wizard::FIRST_NAME, Wizard::LAST_NAME))
    .and_where(Wizard::YEAR, ">=", 5)
    .order_by(Wizard::FIRST_NAME)
    .compile()?;

println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "wizard"."first_name", "wizard"."last_name" from "wizard" where "wizard"."year" >= $1 order by "wizard"."first_name"
[I64(5)]
```

## Nilai bertipe salah

`Wizard::YEAR` menyimpan `i64`, jadi `and_where` menerima apa yang bisa dikonversi ke `i64` tanpa kehilangan (sebuah `i32` atau literal integer) dan tidak ada yang lain. Teks untuk angka adalah error kompilasi, bukan error database saat runtime:

```rust
// error[E0277]: the trait bound `&str: OperandFor<i64>` is not satisfied
db.select_from(Wizard::TABLE)
    .select_all()
    .and_where(Wizard::YEAR, ">=", "five");
```

Nilai yang diterima setiap tipe kolom adalah daftar tetap. Kolom `String` menerima `&str` dan `String`; kolom nullable (`Option<i64>`) menerima nilainya, `None`, atau `Some`; `in` menerima list atau array; dan [ekspresi atau subquery](/guide/query-builder/expressions) cocok dengan kolom bertipe apa pun. Kolom bertipe di luar daftar, seperti newtype, tidak bisa dikompilasi sebagai target filter: baca lewat `try_from`, atau filter dengan string.

## Join {#joins}

Dua handle dalam sebuah join harus bertipe sama. Foreign key yang nullable bertemu dengan key yang ditunjuknya, jadi `Option<i64>` bisa di-join dengan `i64`:

```rust
let query = db
    .select_from(Wizard::TABLE)
    .inner_join(House::TABLE, Wizard::HOUSE_ID, House::ID)
    .select((Wizard::FIRST_NAME, House::NAME))
    .and_where(House::NAME, "=", "Gryffindor")
    .compile()?;

println!("{}", query.sql);
```

```text
select "wizard"."first_name", "house"."name" from "wizard" inner join "house" on "wizard"."house_id" = "house"."id" where "house"."name" = $1
```

Menggabungkan dua kolom bertipe berbeda tidak akan dikompilasi:

```rust
// error[E0277]: the trait bound `String: ComparableWith<i64>` is not satisfied
db.select_from(Wizard::TABLE)
    .inner_join(House::TABLE, Wizard::YEAR, House::NAME);
```

Handle boleh berdampingan dengan string atau ekspresi di `and_where_ref` dan di sebuah join, dan saat itu tidak ada yang diperiksa.

## Membaca row ke struct

Struct yang sama adalah row-nya. Pada instance yang punya driver, `execute_as` membaca setiap kolom tabel ke dalamnya:

```rust
let wizards = db
    .select_from(Wizard::TABLE)
    .select_all()
    .and_where(Wizard::YEAR, ">=", 5)
    .execute_as::<Wizard>()
    .await?;
```

`Wizard::column_names()` mencantumkan nama kolom sesuai urutan field, dan `Wizard::table_name()` serta `Wizard::schema_name()` membaca kembali namanya.

## String tetap bisa dipakai {#strings-still-work}

String di tempat handle berperilaku seperti biasa, dan menerima nilai apa pun:

```rust
let query = db
    .select_from("wizard as w")
    .select("w.first_name")
    .and_where("w.year", "=", "five")
    .compile()?;

println!("{}", query.sql);
```

```text
select "w"."first_name" from "wizard" as "w" where "w"."year" = $1
```

Ini juga cara menjangkau tabel dengan alias. Handle menyebut tabelnya dan tidak pernah alias, jadi query yang memberi alias pada tabel menulis kolomnya sebagai string. Statement write `insert_into`, `update_table`, `delete_from`, dan `merge_into` menerima handle atau nama, bukan ekspresi ber-alias.

## Menghasilkan struct

Kamu tidak harus menulis struct dengan tangan. [`kiseri schema:generate`](/guide/cli/schema) membaca databasemu dan menulis satu struct `#[derive(Table)]` untuk setiap tabel dan view.

## Yang tidak dilakukannya

- **Tidak ada tipe hasil yang disimpulkan.** `select((Wizard::FIRST_NAME, House::NAME))` tetap mengembalikan row yang kamu baca lewat nama atau ke struct pilihanmu.
- **Tidak ada handle ber-alias.** Lihat [String tetap bisa dipakai](#strings-still-work).
- **`having`, `case`, `eb.cmp`, `JoinBuilder::on`, dan cabang `merge`** menerima handle sebagai referensi tetapi tidak memeriksa tipe nilainya.

Daftar lengkapnya ada di [Batasan](/guide/limitations#query-builder).
