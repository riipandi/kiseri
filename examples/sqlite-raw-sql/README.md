# Raw SQL

Raw SQL when the builder has no method for it, and which helper to pick: `sql::raw` for text you wrote, `AssertSqlSafe` for text you built, a plain bound value for anything that comes from outside, and `sql::id` for an identifier that does. A raw expression also runs as a whole statement with `execute(&db)`; here it creates a view. The injection attempt in the output is bound as a value, so it matches nothing. Read [`src/main.rs`](src/main.rs).

```sh
cargo run -p example-sqlite-raw-sql
```

Output:

```text
long incantations, shortest name first: ["Patronus Charm", "Levitation Charm"]
select "name" from "spell" order by lower(incantation)
by incantation: ["Patronus Charm", "Disarming Charm", "Levitation Charm"]
select "name" from "spell" where "name" = ? with [Text("x'; drop table spell; --")]
matches: 0
quoted identifier, descending: ["Patronus Charm", "Levitation Charm", "Disarming Charm"]
view made by a raw statement: ["Levitation Charm", "Patronus Charm"]
```
