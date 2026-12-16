---
title: Working with LLMs
description: Point a coding agent at Kiseri's docs with llms.txt, llms-full.txt, and per-page markdown, match the docs to a local checkout, and check the SQL an agent writes.
---

# Working with LLMs

The docs are written for people, and they are published in a form an LLM can read too: every page is also plain markdown, and two index files list them. A coding agent that reads these writes better Kiseri code than one that guesses from memory, because Kiseri is new and the API is unreleased.

## What the site publishes

| URL | What it is |
| --- | --- |
| [`llms.txt`](https://riipandi.github.io/kiseri/llms.txt) | An index: every page's title, its markdown link, and a one-sentence description. Small enough to read first |
| [`llms-full.txt`](https://riipandi.github.io/kiseri/llms-full.txt) | Every page in one file. Large, so use it when an agent should hold the whole documentation at once |
| `<page>.md` | One page as markdown: add `.md` to a page's URL, as in <https://riipandi.github.io/kiseri/guide/query-builder/joins.md> |

Every page also has a **Copy Markdown** button under its title, which copies the same markdown, so you can paste a page into a chat.

## Point an agent at the docs

Give the agent the index and let it fetch the pages it needs:

```text
Read https://riipandi.github.io/kiseri/llms.txt, then fetch the pages that
cover what you are about to write before you write it.
```

For a project that uses Kiseri, put the same two lines in the file your agent reads at the start of a session, such as `AGENTS.md`. An agent that cannot fetch URLs can be given `llms-full.txt` as a file instead.

## Match the version

The pages describe the repository on `main`, and the version selector shows `0.x`. Kiseri is unreleased: the crates on crates.io (0.0.0) have no API. Tell the agent to depend on a local checkout by path, and not to add `kiseri = "0.0.0"`: see [Installation](/guide/installation#try-the-library). Names can change before v0.1.0, so when the docs and the checkout disagree, the source in the checkout is right, and the [release notes](/releases) say what changed.

## An example prompt

```text
Write a function that lists the wizards of one house with Kiseri, on SQLite.

Read https://riipandi.github.io/kiseri/llms.txt first. Kiseri is unreleased,
so depend on the checkout at ../kiseri by path, not on crates.io. Build the
query with the query builder, call compile() and show me the SQL and the
parameters, and only then run it with execute(). Bind every value; do not
build SQL text from input.
```

## Tips

- **Ask for `compile()` before `execute()`.** The SQL and the parameters are plain data, so you can check them without a database, and a `SqliteDialect::compile_only()` instance needs no driver at all. See [How a query runs](/guide/how-a-query-runs).
- **Expect Kysely's names.** Agents know [Kysely](https://kysely.dev) well and may carry its camel case names over. Kiseri's builders are `snake_case`, and a filter is `and_where`, not `where`.
- **Keep input out of raw SQL.** `sql::raw` takes a string literal on purpose, and a value belongs in `and_where` as a bound parameter: see [Raw SQL](/guide/query-builder/raw-sql).
- **Point it at an example.** The [examples](/guide/examples) are small programs that run, so an agent can copy a shape that works.

## For contributors

An agent that works on Kiseri itself has its own instructions in the repository: [`AGENTS.md`](https://github.com/riipandi/kiseri/blob/main/AGENTS.md) holds the always-on rules, and [`.agents/docs/`](https://github.com/riipandi/kiseri/tree/main/.agents/docs) holds the layout, the commands, the architecture, and the list of differences from Kysely. They are written for agents, and [Contributing](/guide/contributing) is the page for people.
