# Answer shapes

One shape per topic, so the same question gets the same kind of answer. Fill each slot from the sources `SKILL.md` names, and drop a slot with nothing to say.

## Overview

1. What it is, in one sentence from `PRODUCT.md` "Purpose".
2. One query and the SQL it compiles to, from `guide/query-builder/index.md`.
3. What sets it apart: the points of `README.md` "Why Kiseri", one line each.
4. The databases that work, and which drivers need an async runtime.
5. What it is not: `PRODUCT.md` "Out of scope".
6. Where it stands: the current release, and the warning in `README.md` about production use and compatibility before 1.0.
7. Two places to go on.

## Why

1. The problem: SQL-shaped queries without string concatenation and without an ORM.
2. The principle that answers the question, from `PRODUCT.md`.
3. What that costs. Each principle has a price; name it.

## Architecture

1. The path of a query: builder, node tree, plugins, compiler, driver, rows. A Mermaid flow helps here.
2. For one crate: its job, what it depends on, and its main modules from `shape.md`.
3. The rule that shapes it: `kiseri` names no database, and each dialect is in its driver crate.
4. The entry point in the code, as `path:line`.

## Feature

1. What it does, in one sentence.
2. A short snippet and the SQL it writes. Name the dialect, because the SQL can differ.
3. The dialects and the feature flag it needs, and the release it came in.
4. Its limit, if it has one.
5. The guide page.

## Database

| Slot | Source |
| --- | --- |
| Crate, and the client or engine under it | the driver page |
| Supported versions | `guide/limitations.md` "Supported database versions" |
| Async runtime and TLS | the driver page |
| What it adds or cannot do | the driver page and its limitations section |
| First release | the release notes |

MariaDB is in `kiseri-mysql`, and Neon runs on `kiseri-postgres`. Say so when asked for either.

## Safety

1. The rule: values are bound, identifiers are quoted, and raw SQL says so in its name.
2. What raw SQL accepts, and where the caller is responsible.
3. The tests that hold the rule.

This explains a design. It is not a security review; name the `security-review` skill for one.

## Kysely

1. The same or different, first.
2. Both behaviors side by side, from the K row.
3. The reason, and the record it points to.

For "what is different in general", group the rows by area and give the few a Kysely user meets first. Do not list them all.

## Comparison

1. The one difference that decides most choices.
2. At most six rows of the comparison table.
3. When the other crate is the better pick. The pages say so, and so does the answer.
4. The versions the page compares.

## Decision

1. What was decided, when, and by whom.
2. The reason.
3. The options turned down, one line each.
4. Whether it was amended: search the later records for its number.

## Limits

1. Yes, no, or partly, and since which release.
2. The reason when the page gives one, and the way around it.
3. Whether it is on the roadmap or has an open issue. "Not scheduled" is an answer.

## Status

1. The current release and its date, in one sentence.
2. What is merged and waits for the next release, from `## Unreleased`.
3. Open plans and issues, one line each.
4. What comes next, from the roadmap. Give no date the page does not give.

## Ledger

1. What the record is about, and its status.
2. What was found or done, with the commit or pull request.
3. What is left, and who or what it waits for.

## How-to

1. What you need first.
2. The commands in order, in one code block, from a page or a `just` recipe.
3. What you should see when it worked.
4. The page with the details.

Give the commands; do not run them.

## Term

The meaning from [glossary.md](glossary.md), one example from this project, and where it is defined.

## Docs

One row per document that fits: its path and what it holds. Say whether it is for users or for agents.
