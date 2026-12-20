---
title: Built-in plugins
description: The four plugins that ship with Kiseri, WithSchema, CamelCase, ParseJsonResults, and DeduplicateJoins, and what each one does to a query or its rows.
---

# Built-in plugins

Four plugins ship in `kiseri::plugin`. Each is installed with `with_plugin` (see [Install a plugin](/guide/plugins#install-a-plugin)), and `ParseJsonResults` needs the `json` feature.

| Plugin | What it does | Kysely's version |
| --- | --- | --- |
| [`WithSchema`](/guide/plugins/built-in/with-schema) | Puts a schema in front of every table | `WithSchemaPlugin` |
| [`CamelCase`](/guide/plugins/built-in/camel-case) | Snake-cases every identifier in the query, and camel-cases the columns of the rows | `CamelCasePlugin` |
| [`ParseJsonResults`](/guide/plugins/built-in/parse-json-results) | Turns JSON text in the rows into `Value::Json` (feature `json`) | `ParseJSONResultsPlugin` |
| [`DeduplicateJoins`](/guide/plugins/built-in/deduplicate-joins) | Drops a join that the query already has | `DeduplicateJoinsPlugin` |

Kysely needs a plugin, `HandleEmptyInListsPlugin`, for two fixes that Kiseri's compiler already makes: it writes `in ()` as `1 = 0`, and a comparison with `None` as `is null`. There is no such plugin here.

## Where to go next

- [Writing a plugin](/guide/plugins/writing) shows how to make one of your own.
