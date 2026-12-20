---
title: CamelCase
description: CamelCase lets code use camelCase names over a snake_case database.
---

# CamelCase

`CamelCase::new()` snake-cases every identifier of a query: a table, a column, an alias, a CTE name. Raw SQL, function names, JSON path members, and values are left alone. It camel-cases every column name of a result. With the `json` feature it also camel-cases the keys of a JSON object in a result, and the objects in an array, unless you turn that off.

| Method | Effect |
| --- | --- |
| `upper_case(true)` | Writes `FIRST_NAME`, and reads upper-case columns back |
| `underscore_before_digits(true)` | `address1` becomes `address_1` |
| `underscore_between_uppercase_letters(true)` | `userID` becomes `user_i_d`, not `user_id` |
| `maintain_nested_object_keys(true)` | Leaves the keys inside a JSON value as the database wrote them |

## Where to go next

- [Built-in plugins](/guide/plugins/built-in) lists the four,, and the Kysely plugin each one mirrors.
- [ParseJsonResults](/guide/plugins/built-in/parse-json-results) turns the JSON text of the rows into objects, before `CamelCase` reads the keys.
- [Writing a plugin](/guide/plugins/writing) shows how to make one of your own.
