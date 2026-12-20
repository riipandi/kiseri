---
title: MariaDB driver
description: Connect to MariaDB, let Kiseri detect the flavor, and see what MariaDB runs that MySQL does not, what it refuses, and how its errors and JSON columns differ.
---

# MariaDB driver

MariaDB runs on the `kiseri-mysql` crate, next to MySQL. The two share one driver and one pool, on `mysql_async`, and each has a dialect: `MysqlDialect` and `MariadbDialect`. They compile the same SQL except where MariaDB departs from MySQL, such as `returning` on insert and delete. The driver runs on tokio.

Most of what the [MySQL driver](/guide/drivers/official/mysql) page says holds for MariaDB too: the pool, TLS, the session setup, the values, the transactions, and the cancellation. This page covers what differs.

## Install

```toml
[dependencies]
kiseri = "0.4"
kiseri-mysql = "0.4"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

The features are the ones of [MySQL](/guide/drivers/official/mysql#install): `driver` (on by default), `tls`, `json`, `uuid`, and `jiff`. With `default-features = false`, `MariadbDialect::compile_only()` compiles MariaDB SQL and builds no client.

## Supported versions {#supported-versions}

Kiseri supports MariaDB 10.11 and newer, and CI runs its MariaDB suite on 10.11, 11.4, and 11.8. MariaDB 10.6 reached end of life on 6 July 2026 and is not supported. The versions are in the [table of supported versions](/guide/limitations#supported-database-versions).

## Connect {#connect}

`kiseri_mysql::connect(url)` builds the driver, opens one connection, reads `select version()`, and returns the dialect that matches the server. Call it inside a tokio runtime:

```rust
use kiseri::Kiseri;

let db = Kiseri::new(kiseri_mysql::connect("mariadb://hermione:crookshanks@db.example.com:3306/hogwarts").await?);
```

The value it returns is an `AnyMysqlDialect`, an enum with a `Mysql` and a `Mariadb` variant, so the same code runs on either server. A `mariadb://` URL is read as `mysql://`: the scheme only tells the driver how to read the URL, and the server decides the dialect. A `mysql://` URL that points at a MariaDB server gets `MariadbDialect`.

Unlike `MysqlDriver::connect`, which opens its connections on first use, `connect` waits for the server, so a wrong host or password fails here and not on the first query.

To choose the dialect yourself, hand a `MysqlDriver` to `MariadbDialect::new`:

```rust
use kiseri::Kiseri;
use kiseri_mysql::{MariadbDialect, MysqlDriver};

let driver = MysqlDriver::connect("mariadb://hermione:crookshanks@db.example.com:3306/hogwarts")?;
let db = Kiseri::new(MariadbDialect::new(driver));
```

Your choice always wins. When it does not match the server, the pool logs one `tracing` warning that names both flavors and does nothing else: `MysqlDialect` on a MariaDB server runs, and a `returning` fails at the server instead of when the query compiles.

## What MariaDB runs that MySQL does not {#runs}

`MariadbDialect` accepts `returning` on an insert and on a delete, and `if not exists` on `create index` and `if exists` on `drop index`. `MysqlDialect` refuses all four.

This snippet creates a `wand` table, inserts two rows, and deletes one, with `returning` on both. `execute()` returns the rows:

```rust
use kiseri::Kiseri;

let db = Kiseri::new(kiseri_mysql::connect("mariadb://hermione:crookshanks@db.example.com:3306/hogwarts").await?);

db.schema()
    .create_table("wand")
    .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
    .add_column_with("wood", "varchar(40)", |col| col.not_null())
    .add_column_with("core", "varchar(40)", |col| col.not_null())
    .execute()
    .await?;

let wands = db
    .insert_into("wand")
    .values(vec![
        vec![("wood", "Holly".into()), ("core", "Phoenix feather".into())],
        vec![("wood", "Vine".into()), ("core", "Dragon heartstring".into())],
    ])
    .returning(["id", "wood"])
    .execute()
    .await?;
for wand in &wands {
    println!("{} {}", wand.get::<i64>("id")?, wand.get::<String>("wood")?);
}

let removed = db
    .delete_from("wand")
    .and_where("wood", "=", "Holly")
    .returning(["id", "core"])
    .execute()
    .await?;
println!("{} {}", removed[0].get::<i64>("id")?, removed[0].get::<String>("core")?);

for _ in 0..2 {
    db.schema().create_index("wand_wood").if_not_exists().on("wand").column("wood").execute().await?;
}
for _ in 0..2 {
    db.schema().drop_index("wand_wood").if_exists().on("wand").execute().await?;
}
```

```text
1 Holly
2 Vine
1 Phoenix feather
```

Running each index statement twice shows the guard: the second run changes nothing and is not an error.

## What MariaDB cannot run {#limits}

The compiler refuses a clause that MariaDB cannot run when the query compiles, with `Error::UnsupportedClause`, and does not wait for the server to reject it. It refuses what [MySQL refuses](/guide/drivers/official/mysql#limits), except the four forms above, and four more:

- a lateral join (`inner_join_lateral`, `left_join_lateral`, `cross_join_lateral`);
- the JSON operators `->` and `->>`, whether a single step, a chain, or a path;
- the row lock `for share`, because MariaDB writes it `lock in share mode`;
- `returning` on an update.

```rust
use kiseri::Kiseri;
use kiseri_mysql::MariadbDialect;

let db = Kiseri::new(MariadbDialect::compile_only());
let error = db.update_table("wand").set("core", "Unicorn hair").returning_all().compile().unwrap_err();
println!("{error}");
let error = db.select_from("wizard").select_all().for_share().compile().unwrap_err();
println!("{error}");
```

```text
MariaDB cannot run `returning` on an update
MariaDB cannot run `for share`
```

`for update`, `nowait`, and `skip locked` still run. To read a JSON value, use `json_extract` and `json_unquote` in a raw expression.

Two cases are left to the server, and each fails with error 1064: `for update of`, and an alias on a `delete` (`delete from wand as w`).

## Errors {#errors}

Errors behave as on [MySQL](/guide/drivers/official/mysql#errors): a server error is an `Error::Database`, and `DatabaseError::code()` is the error number as text. Two things differ.

- **A failed check is error 4025,** where MySQL says 3819. Both are `DatabaseErrorKind::CheckViolation`. `constraint()` and `table()` come from the message, as they do on MySQL.
- **A duplicate key names no table.** MariaDB's message says ``Duplicate entry '2' for key 'PRIMARY'``, with the key and no table, so `table()` is `None` and `constraint()` is the key.

```rust
let duplicate = db
    .insert_into("wand")
    .values([("id", 2.into()), ("wood", "Vine".into()), ("core", "Unicorn hair".into())])
    .execute_result()
    .await
    .unwrap_err();
println!("{duplicate}");
if let kiseri::Error::Database(database) = &duplicate {
    println!("{:?} {:?} {:?} {:?}", database.kind(), database.code(), database.constraint(), database.table());
}
```

```text
database error: error 1062 (23000): Duplicate entry for key 'PRIMARY'
UniqueViolation Some("1062") Some("PRIMARY") None
```

The driver leaves the colliding value out of the message, as it does on MySQL.

## JSON columns {#json}

MariaDB has no `json` type: `json` is an alias for `longtext`, with a check that the text is valid JSON. So a `json` column decodes to `Value::Text` and not `Value::Json`, and an invalid document is error 4025. Parse the text yourself, for example with `serde_json::from_str`.

```rust
let letter = db.select_from("letter").select_all().execute_take_first_or_throw().await?;
println!("{:?}", letter.values());
```

```text
[I64(1), Text("{\"to\": \"Harry Potter\"}")]
```

A `serde_json::Value` still binds, as JSON text.

## Indexes on expressions {#indexes}

MariaDB has no functional index, so an index on an expression, such as `column_expr(sql::raw("(lower(last_name))"))`, fails at the server. Index the column, or add a generated column and index that.

## What stays the same {#shared}

These behave as on MySQL, and the MySQL page explains them: [the pool and the statement cache](/guide/drivers/official/mysql#pool), [TLS](/guide/drivers/official/mysql#tls), [what every connection sets up](/guide/drivers/official/mysql#session), [values](/guide/drivers/official/mysql#values), [transactions](/guide/drivers/official/mysql#transactions), [cancellation](/guide/drivers/official/mysql#cancellation), and [migrations](/guide/drivers/official/mysql#migrations). MariaDB commits a DDL statement at once, as MySQL does, so a migration is not atomic here either.

The [`kiseri` command](/guide/cli) reads a `mariadb://` URL, and a `mysql://` URL to a MariaDB server, and picks the dialect from the server. See [Configuration](/guide/cli/configuration#the-database-url).
