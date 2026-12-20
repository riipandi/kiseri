---
title: Raw SQL
description: Put raw SQL into a query behind a name that says it is raw, and bind or quote everything that comes from outside.
---

# Raw SQL

How to write raw SQL in the [query builder](/guide/query-builder) without opening it to injection. The first snippet uses `compile_only()`, so it shows the SQL without a database; [Run a statement](#run-a-statement) needs one.

## Raw SQL

Raw SQL stays available behind a name that says it is raw. `sql::raw` puts text into the query as written, so it accepts only a string literal. A `String` does not compile. Text built at runtime needs an explicit `AssertSqlSafe`, which is your promise that it holds no input from a user:

```rust {15,19}
use kiseri::Kiseri;
use kiseri_postgres::PostgresDialect;
use kiseri::sql::{self, AssertSqlSafe};

let db = Kiseri::new(PostgresDialect::compile_only());

let query = db
    .select_from("spell")
    .select(["name"])
    .and_where("created_at", "<", sql::raw("now()"))
    .order_by(sql::raw("random()"))
    .compile()?;
println!("{}", query.sql);

let column = String::from("name");
let query = db
    .select_from("spell")
    .select(["id"])
    .order_by(sql::raw(AssertSqlSafe(format!("lower({column})"))))
    .compile()?;
println!("{}", query.sql);
```

```text
select "name" from "spell" where "created_at" < now() order by random()
select "id" from "spell" order by lower(name)
```

The other `sql` helpers follow the usual rules: `sql::val` binds a value, and `sql::id`, `sql::ref_`, and `sql::table` quote names.

## Run a statement {#run-a-statement}

A raw expression is also a statement you can run. `execute(&db)` sends it as written and returns its rows, and `execute_as::<T>(&db)` decodes each row as `T`. A statement that returns no rows, such as `create view`, gives an empty list. `execute_result(&db)` returns the whole `QueryResult` instead: the rows, `num_affected_rows` for an `insert`, `update`, or `delete`, and `insert_id` where the database reports one (SQLite). The builders have no view, so a raw statement is how Rust code runs DDL they do not write:

```rust
use kiseri::{Kiseri, Row, sql};
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
db.schema()
    .create_table("spell")
    .add_column_with("id", "integer", |column| column.primary_key())
    .add_column("name", "text")
    .add_column("incantation", "text")
    .execute()
    .await?;
db.insert_into("spell")
    .values([("name", "Patronus Charm".into()), ("incantation", "Expecto Patronum".into())])
    .execute()
    .await?;

sql::raw("create view long_incantation as select name from spell where length(incantation) > 12")
    .execute(&db)
    .await?;

let rows: Vec<Row> = sql::raw("select name from long_incantation").execute_as(&db).await?;
println!("{}", rows[0].get::<String>("name")?);

let result = sql::raw("update spell set name = 'Patronus' where length(incantation) > 12")
    .execute_result(&db)
    .await?;
println!("{:?}", result.num_affected_rows);
```

```text
Patronus Charm
Some(1)
```

`db` is a `Kiseri`, a transaction, a connection, or the `&QueryCreator` a [Rust migration](/guide/migrations/rust#raw-ddl) receives. Inside a transaction the statement runs on its connection and rolls back with it, and the plugins of `db` rewrite it as they do a builder.

Two limits to know. A call runs one statement: a second one after a semicolon is refused. The text is not checked or escaped, so a statement is a string literal or text you wrap in `AssertSqlSafe`, and a value from a user never goes in it: put it between pieces with `sql::join([sql::raw("select"), sql::val(id)], sql::raw(" "))`, which binds it. For DDL the counts carry no meaning: SQLite repeats those of an earlier statement. See [Limitations](/guide/limitations#query-builder).

## Explain a query and add SQL at the end {#explain-and-modify-end}

`explain(format, options)` puts `explain` before a select, insert, update, or delete. It returns the builder, so `compile()` shows the SQL and `execute()` returns the rows of the plan. `format` is an `Option<ExplainFormat>` (`Text`, `Xml`, `Json`, `Yaml`, `Traditional`, or `Tree`), and `options` is an `Option<Expression>` written as given, usually `sql::raw("analyze")`. Each database reads a few of the formats and rejects the rest when the statement runs: Postgres takes `Text`, `Xml`, `Json`, and `Yaml`, MySQL takes `Traditional`, `Json`, and `Tree`, and MariaDB takes `Traditional` and `Json`. Postgres writes the options in parentheses and MySQL writes them bare, and the compiler picks the form. SQLite has no formats, so it refuses one with `UnsupportedClause`, and it takes options bare, as in `explain query plan`. Options such as `analyze` run the statement, so on an insert, update, or delete they change data.

`modify_end(expression)` adds SQL after the statement, as written, on the same four builders. It is for a clause the builder has no method for, so the same rule as `sql::raw` applies: a string literal, or an `AssertSqlSafe` text you vouch for.

```rust
use kiseri::{ExplainFormat, Kiseri, sql};
use kiseri_mysql::MysqlDialect;
use kiseri_postgres::PostgresDialect;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

let postgres = Kiseri::new(PostgresDialect::compile_only());
let query = postgres
    .select_from("wizard")
    .select_all()
    .and_where("house_id", "=", 1)
    .explain(Some(ExplainFormat::Json), Some(sql::raw("analyze")))
    .compile()?;
println!("{}", query.sql);

let mysql = Kiseri::new(MysqlDialect::compile_only());
let query = mysql
    .select_from("wizard")
    .select_all()
    .and_where("house_id", "=", 1)
    .explain(Some(ExplainFormat::Tree), Some(sql::raw("analyze")))
    .compile()?;
println!("{}", query.sql);

let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
sql::raw("create table wizard (id integer primary key, first_name text not null)")
    .execute(&db)
    .await?;
let plan = db
    .select_from("wizard")
    .select("first_name")
    .and_where("id", "=", 1)
    .explain(None, Some(sql::raw("query plan")))
    .execute()
    .await?;
println!("{}", plan[0].get::<String>("detail")?);

let query = postgres
    .select_from("wizard")
    .select("first_name")
    .and_where("house_id", "=", 1)
    .modify_end(sql::raw("for update"))
    .compile()?;
println!("{}", query.sql);
```

```text
explain (analyze, format json) select * from "wizard" where "house_id" = $1
explain analyze format=tree select * from `wizard` where `house_id` = ?
SEARCH wizard USING INTEGER PRIMARY KEY (rowid=?)
select "first_name" from "wizard" where "house_id" = $1 for update
```

The `explain` is written only when the query is the statement you run, not when it is a subquery. A second call to `explain` replaces the first. The text of `modify_end` is not checked, so a keyword the database lacks, such as `for update` on SQLite, fails when the statement runs. Inside a subquery it stays inside the parentheses. `merge_into` has neither method.
