---
title: ParseJsonResults
description: ParseJsonResults turns the JSON text a database returns into Value::Json.
---

# ParseJsonResults

SQLite has no JSON type, so `json_object` and `json_group_array` return text. `ParseJsonResults::new()` parses each text value that starts with `{` and ends with `}`, or starts with `[` and ends with `]`, into a `Value::Json`. A text that does not parse stays text. It also parses a string inside a parsed value that looks like JSON. Install it before `CamelCase`, so the keys are an object by the time `CamelCase` reads them:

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

## Where to go next

- [Built-in plugins](/guide/plugins/built-in) lists the four,, and the Kysely plugin each one mirrors.
- [CamelCase](/guide/plugins/built-in/camel-case) reads the keys of the objects this plugin parses.
- [Writing a plugin](/guide/plugins/writing) shows how to make one of your own.
