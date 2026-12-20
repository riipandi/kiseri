---
title: DeduplicateJoins
description: DeduplicateJoins drops a join that repeats an earlier join of the same query.
---

# DeduplicateJoins

`DeduplicateJoins::new()` removes a join that is equal to an earlier join of the same select, update, or delete: the same type, table, alias, and condition, with the same bound values. The first one stays, so the order of the joins is kept. It lets code add the joins it needs one helper at a time:

The examples use `db`, the `Kiseri` built in [Install a plugin](/guide/plugins#install-a-plugin).

```rust
use kiseri::plugin::DeduplicateJoins;

let dedup = db.with_plugin(DeduplicateJoins::new());
let query = dedup
    .select_from("wizard")
    .inner_join("house", "house.id", "wizard.house_id")
    .inner_join("house", "house.id", "wizard.house_id")
    .select_all()
    .compile()?;
println!("{}", query.sql);
```

```text
select * from "wizard" inner join "house" on "house"."id" = "wizard"."house_id"
```

## Where to go next

- [Built-in plugins](/guide/plugins/built-in) lists the four,, and the Kysely plugin each one mirrors.
- [Writing a plugin](/guide/plugins/writing) shows how to make one of your own.
