---
title: Planned API
description: The shape the kiseri builder is aiming for. None of it compiles yet.
---

# Planned API

:::warning Planned
This is the shape the API is aiming for. None of it compiles yet, and names or signatures can change before the first release that ships an API.
:::

A query is a method chain that reads like the SQL it produces:

```rust
let wizards = db
    .select_from("wizard as w")
    .inner_join("house as h", "h.id", "w.house_id")
    .select(["w.first_name", "h.name as house"])
    .where_("h.name", "=", "Gryffindor")
    .order_by("w.first_name")
    .compile()?;
```

For Postgres, `compile()` would return this SQL text and a list of parameters. It is shown across lines here to make it easier to read:

```sql
select "w"."first_name", "h"."name" as "house"
from "wizard" as "w"
inner join "house" as "h" on "h"."id" = "w"."house_id"
where "h"."name" = $1
order by "w"."first_name"
```

```text
parameters: ["Gryffindor"]
```

## What the chain is meant to do

- Build a tree, not a string. The tree is the same for every dialect.
- Compile the tree for a dialect. SQLite would get the same query with `?` placeholders instead of `$1`.
- Quote every identifier and bind every value: the house name travels as a parameter and never appears in the SQL text. Raw SQL stays available behind a name that says it is raw.
- Run the compiled query through a driver and decode rows into your types, once the drivers exist.

The exact SQL is fixed when the compilers are tested against a reference set of expected SQL for each dialect, the first item on the [roadmap](/guide/roadmap).
