---
title: Expression, function, dan JSON
description: Cast, between, dan tanda kurung, function, aggregate, window function, case, dan kolom JSON di expression builder.
---

# Expression, function, dan JSON

Expression builder pada [query builder](/guide/query-builder): cast dan range, function dan `case`, serta kolom JSON. Setiap snippet memakai `compile_only()`, jadi menampilkan SQL tanpa database.

## Cast, range, dan tanda kurung {#casts-ranges-and-parentheses}

Expression builder punya `cast`, `between`, `between_symmetric`, dan `parens` di samping `cmp`, `and`, dan `or`. Tipe data pada `cast` adalah salah satu tipe kolom [schema builder](/guide/schema/tables) sebagai teks, diperiksa sebelum sampai ke SQL, atau sebuah ekspresi seperti `sql::raw("int4range")`. `parens` membungkus ekspresi satu kali, jadi membungkus untuk kedua kalinya tidak mengubah apa pun:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("artifact")
    .select("name")
    .select_expr(|eb| [eb.cast("price", "double precision").as_("price")])
    .and_where_expr(|eb| {
        eb.and([
            eb.between("year", 1980, 1990),
            eb.parens(eb.or([eb.cmp("location", "=", "Gringotts"), eb.cmp("location", "=", "Louvre")])),
        ])
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "name", cast("price" as double precision) as "price" from "artifact" where ("year" between $1 and $2 and ("location" = $3 or "location" = $4))
[I64(1980), I64(1990), Text("Gringotts"), Text("Louvre")]
```

SQLite tidak punya `between symmetric`, jadi `compile()` mengembalikan `Error::UnsupportedClause` di sana, bukan SQL yang akan ditolak SQLite.

## Function, aggregate, dan case {#functions-aggregates-and-case}

`eb.fn_()` membangun pemanggilan function (`fn` adalah keyword, jadi ada garis bawah). Di luar closure ekspresi, modul yang sama adalah `db.fn_()`, untuk sort key. Argumen berupa referensi, seperti di Kysely: string adalah kolom, jadi nilai lewat `eb.val` dan literal lewat `eb.lit`. Beberapa argumen sejenis ditulis dalam array, dan yang campuran dalam tuple, seperti pada `coalesce(("nickname", eb.val("none")))`. `count`, `sum`, `avg`, `min`, `max`, dan `count_all` mengembalikan `AggregateFunctionBuilder`, yang menerima `distinct`, `order_by` dan `within_group_order_by`, `filter_where`, `filter_where_ref`, dan `filter_where_expr`, `over`, dan `as_`. Ia juga bisa berdiri di tempat kolom, pada `having`, `order_by`, atau perbandingan:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("house_id")
    .select_expr(|eb| {
        [
            eb.fn_().count_all().as_("wizards"),
            eb.fn_().max("year").as_("last_year"),
            eb.fn_().count("id").filter_where("year", ">", 4).as_("seniors"),
            eb.fn_().coalesce(("nickname", eb.val("none"))).as_("nickname"),
        ]
    })
    .group_by("house_id")
    .having_expr(|eb| eb.cmp(eb.fn_().count_all(), ">", 1))
    .order_by((db.fn_().count_all(), "desc"))
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "house_id", count(*) as "wizards", max("year") as "last_year", count("id") filter(where "year" > $1) as "seniors", coalesce("nickname", $2) as "nickname" from "wizard" group by "house_id" having count(*) > $3 order by count(*) desc
[I64(4), Text("none"), I64(1)]
```

`call(name, args)` adalah function lain, dan `agg(name, args)` adalah aggregate lain, seperti `string_agg` dengan `distinct` dan `order by` di dalam tanda kurung. Nama function ditulis ke SQL apa adanya, jadi harus berupa `name` atau `schema.name`. Setiap bagian diawali huruf ASCII atau garis bawah dan hanya berisi huruf ASCII, angka, dan garis bawah. Nama lain adalah error yang dikembalikan `compile()`, dan nama yang perlu di-quote lewat `sql::raw`:

```rust
use kiseri::{Kiseri, sql};
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select_expr(|eb| {
        [
            eb.fn_()
                .agg("string_agg", ("first_name", sql::raw("', '")))
                .distinct()
                .order_by(("first_name", "desc"))
                .as_("names"),
            eb.fn_().call("upper", ["last_name"]).as_("shout"),
        ]
    })
    .compile()?;
println!("{}", query.sql);

let bad = db
    .select_from("wizard")
    .select_expr(|eb| [eb.fn_().call("upper; drop table wizard", ["last_name"]).as_("shout")])
    .compile();
println!("{}", bad.unwrap_err());
```

```text
select string_agg(distinct "first_name", ', ' order by "first_name" desc) as "names", upper("last_name") as "shout" from "wizard"
invalid function name `upper; drop table wizard`
```

`over` mengubah aggregate menjadi window function. Closure-nya menerima `OverBuilder` dengan `partition_by` dan `order_by`; `|over| over` adalah window kosong, `over()`. Kiseri tidak punya frame clause (`rows between ..`), seperti Kysely; tulis dengan `sql::raw` kalau kamu membutuhkannya. `row_number`, `rank`, dan function lain yang hanya ada sebagai window adalah panggilan `agg`:

```rust
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("first_name")
    .select_expr(|eb| {
        [
            eb.fn_()
                .agg("row_number", ())
                .over(|over| over.partition_by("house_id").order_by(("year", "desc")))
                .as_("place"),
            eb.fn_().sum("year").over(|over| over).as_("all_years"),
        ]
    })
    .compile()?;
println!("{}", query.sql);
```

```text
select "first_name", row_number() over(partition by "house_id" order by "year" desc) as "place", sum("year") over() as "all_years" from "wizard"
```

`eb.case()` memulai ekspresi `case when .. then .. end`, dan `eb.case_value(column)` memulai bentuk yang membandingkan satu nilai, `case column when .. then .. end`. Tipe-tipenya menjaga urutan: `when` menerima kondisi setelah `case()` dan nilai setelah `case_value`, `then` mengikuti setiap `when`, dan `else_` datang paling akhir, sehingga case tanpa `when` tidak bisa ditulis. Pada `then` dan `else_`, angka, boolean, dan `Value::Null` ditulis ke SQL, sedangkan teks di-bind. `then_ref` dan `else_ref` membaca kolom, dan `then_expr` serta `else_expr` menerima ekspresi atau subquery. Case adalah ekspresi, jadi bisa masuk ke `select_expr` dengan `as_`, ke sebuah function, atau ke `where`:

```rust
use kiseri::{Kiseri, Value};
use kiseri_postgres::PostgresDialect;

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("wizard")
    .select("first_name")
    .select_expr(|eb| {
        [eb.case()
            .when("year", ">=", 6)
            .then("prefect")
            .when("year", ">=", 5)
            .then("senior")
            .else_(Value::Null)
            .end()
            .as_("rank")]
    })
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);

let query = db
    .select_from("wizard")
    .select_expr(|eb| {
        [eb.fn_()
            .count(eb.case_value("house_id").when(1).then(1).end())
            .as_("gryffindors")]
    })
    .compile()?;
println!("{}", query.sql);
```

```text
select "first_name", case when "year" >= $1 then $2 when "year" >= $3 then $4 else null end as "rank" from "wizard"
[I64(6), Text("prefect"), I64(5), Text("senior")]
select count(case "house_id" when $1 then 1 end) as "gryffindors" from "wizard"
```

Aggregate dengan `filter(where ..)`, window, dan `order by` di dalam pemanggilan berjalan di kedua database. SQLite tidak punya `within group (order by ..)` dan tidak punya argumen wildcard tabel seperti `count("wizard".*)` (`count_all_from`), jadi `compile()` mengembalikan `Error::UnsupportedClause` di sana. Postgres menjalankannya.

## Kolom JSON {#json-columns}

`eb.ref_json(column, op)` membaca ke dalam kolom JSON, dan `key` serta `at` menambahkan langkahnya. `JsonOp` memilih operator:

| `JsonOp` | Menulis | Berjalan di |
| --- | --- | --- |
| `Arrow` | `"profile"->'auth'->'roles'` | Postgres, SQLite |
| `ArrowText` | `"profile"->'auth'->>'roles'` (langkah terakhir mengembalikan teks) | Postgres, SQLite |
| `ArrowPath` | `"profile"->'$."auth"."roles"'` | SQLite |
| `ArrowTextPath` | `"profile"->>'$."auth"."roles"'` | SQLite |

Bentuk path adalah sintaks SQLite, jadi query Postgres yang memakainya gagal di `compile()` dengan `UnsupportedClause`. `at` menerima posisi array, `at_from_end(1)` adalah `[#-1]` milik SQLite (elemen terakhir), dan `as_` memberi nama hasil untuk `select_expr`. Lokasi array buatan tangan yang bukan integer atau `#-` diikuti angka menggagalkan `compile()` dengan `Error::InvalidJsonArrayLocation`. Builder ini juga bisa berdiri sebagai sisi kiri perbandingan di `and_where_expr`. Nama member ditulis sebagai string literal yang di-escape, tidak pernah sebagai raw SQL:

```rust
use kiseri::{JsonOp, Kiseri};
use kiseri_sqlite::SqliteDialect;

let db = Kiseri::new(SqliteDialect::compile_only());

let query = db
    .select_from("wizard_metadata")
    .select_expr(|eb| {
        [
            eb.ref_json("profile", JsonOp::ArrowText).key("auth").key("roles").as_("roles"),
            eb.ref_json("profile", JsonOp::ArrowTextPath).key("tags").at(0).as_("main_tag"),
            eb.ref_json("nicknames", JsonOp::ArrowTextPath).at_from_end(1).as_("last_nickname"),
        ]
    })
    .and_where_expr(|eb| eb.cmp(eb.ref_json("profile", JsonOp::ArrowText).key("house"), "=", "Gryffindor"))
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "profile"->'auth'->>'roles' as "roles", "profile"->>'$."tags"[0]' as "main_tag", "nicknames"->>'$[#-1]' as "last_nickname" from "wizard_metadata" where "profile"->>'house' = ?
[Text("Gryffindor")]
```

Di Postgres, langkah teks berupa string `E'..'`, seperti setiap teks yang ditulis ke SQL Postgres: `"profile"->E'auth'->>E'roles'`. DuckDB menulis seluruh referensi dalam tanda kurung, `("profile"->'auth'->'roles') = $1`, karena `->`-nya mengikat lebih longgar dari `=`: lihat [DuckDB](/guide/drivers/official/duckdb#limits). Penelusuran tidak bisa langsung masuk ke `order_by`; beri alias di `select_expr` lalu urutkan berdasarkan alias itu.

### Row bersarang

`kiseri_postgres::helpers` dan `kiseri_sqlite::helpers` mengubah subquery menjadi satu nilai JSON, sehingga row induk membawa anak-anaknya. `json_array_from` memberi array (`[]` kalau tidak ada row), `json_object_from` memberi row pertama sebagai object, dan `json_build_object` membangun object dari key dan ekspresi. Di Postgres nilainya `json`, yang terbaca sebagai `serde_json::Value` dengan feature `json`; di SQLite nilainya teks, yang di-parse untukmu oleh [plugin `ParseJsonResults`](/guide/plugins/built-in/parse-json-results). Helper SQLite menyusun ulang daftar key dari pilihan kolom subquery, jadi hanya menerima kolom bernama: `select_all` dan `table.*` adalah error `InvalidReference`, yang dikembalikan oleh `json_array_from` dan `json_object_from` sendiri:

```rust
use kiseri::Kiseri;
use kiseri_sqlite::SqliteDialect;
use kiseri_sqlite::helpers::json_array_from;

let db = Kiseri::new(SqliteDialect::compile_only());

let wizards = json_array_from(
    db.select_from("wizard")
        .select(["id", "first_name"])
        .and_where_ref("wizard.house_id", "=", "house.id"),
)?;
let query = db
    .select_from("house")
    .select("name")
    .select_expr(|_| [wizards.as_("wizards")])
    .compile()?;
println!("{}", query.sql);
println!("{:?}", query.parameters);
```

```text
select "name", (select coalesce(json_group_array(json_object(?, "agg"."id", ?, "agg"."first_name")), '[]') from (select "id", "first_name" from "wizard" where "wizard"."house_id" = "house"."id") as agg) as "wizards" from "house"
[Text("id"), Text("first_name")]
```

Helper Postgres adalah panggilan yang sama tanpa `?`: `json_array_from(query)` menulis `(select coalesce(json_agg(agg), '[]') from (query) as agg)`. Key di-bind sebagai parameter, tidak ditulis ke SQL.
