---
name: explain
description: >-
    Explain Kiseri to a person from the repository's own files: what it is and why it exists, how a query becomes SQL,
    what each crate and driver does, which databases and features work, how it differs from Kysely and other Rust
    crates, why a decision was made, what a term means, and where the work stands. Use when someone asks what this
    project is, how or why something in it works, whether it supports X, what a K, D, or issue number means, where a
    thing is documented, or runs /explain. Takes an optional topic or question. Read-only.
argument-hint: "[topic or question, e.g. overview | why | architecture | postgres | migrations | safety | kysely | status | K219 | D75 | issue-00009 | 'why is there no ORM?']"
---

# Explain Kiseri

Answer a person's question about this repository from its files, in the language they write in. This skill says where to look, how deep to go, and what shape the answer takes. `AGENTS.md` and `.agents/docs/` win over it.

It only explains. It edits no file, runs no build, test, or database, and opens no issue. When the person wants work done, finish the explanation and name the skill that does it: `triage-issue` (a GitHub issue), `deep-audit` (an audit), `agent-docs` (a plan or a docs change), `ship` (a merge or a release).

## 1. Classify the question

The argument is the topic or the question; with none, give the overview. Pick one row, by what the person wants to know and not by the words they use: "how does a dropped select differ from Kysely" is `kysely`, although it names `select`. When two rows still fit, answer the more specific one and offer the other in one line.

| Argument or question | Topic |
| --- | --- |
| none, `overview`, "what is this" | overview |
| `why`, "why not an ORM", "who is it for" | why |
| `architecture`, a crate name, "how does a query run" | architecture |
| a guide feature: `select`, `joins`, `migrations`, `transactions`, `streams`, `plugins`, `typed`, `cli`, an API item | feature |
| a database or driver: `sqlite`, `postgres`, `neon`, `turso`, … | database |
| `safety`, `injection`, `raw sql` | safety |
| `kysely`, a K number | kysely |
| `compare`, "versus Diesel, SQLx, SeaQuery" | comparison |
| a D number, "why was X chosen" | decision |
| `limits`, "can it do X", "does it support X" | limits |
| `status`, `roadmap`, `release`, "what is next" | status |
| `issue-<n>`, `plan-<n>`, `audit-<n>`, a finding ID such as `F-03` or `M2` | ledger |
| `install`, `run`, `test`, `contribute`, "how do I" | how-to |
| a word the project uses in its own sense | term |
| `docs`, "where is X written" | docs |

## 2. Read only what the topic needs

Site pages are in `docsite/docs/0.x/en/guide/`, written `guide/` below. Read the first source, and go on only when it does not answer.

| Topic | Read, in this order |
| --- | --- |
| overview | `README.md`, `PRODUCT.md`, `guide/introduction.md` |
| why | `PRODUCT.md`, `guide/faq.md`, `README.md` "Why Kiseri" |
| architecture | `guide/how-a-query-runs.mdx`, `.agents/docs/shape.md` (the row of the crate, or "The `kiseri` crate"), then the code |
| feature | the guide page (`grep -rl` the term in `guide/` when it has no page of its own), the item's rustdoc, the matching `examples/` crate |
| database | `guide/drivers/official/<name>.md`, its section and version row in `guide/limitations.md`, the crate's `README.md` |
| safety | `.agents/docs/rust.md` "SQL safety", `guide/query-builder/raw-sql.md`, `crates/kiseri/tests/sql_injection.rs` |
| kysely | `.agents/docs/architecture.md` "Differences with Kysely" (the row), `.agents/docs/research/kysely.md` |
| comparison | `guide/comparison/<crate>.md`, or its `index.md` |
| decision | the `### D<n>.` record in `.agents/docs/architecture.md` |
| limits | `guide/limitations.md`, `guide/roadmap.md`, `.agents/docs/issues/`; for a database, also the list in `guide/drivers/official/` |
| status | `docsite/docs/0.x/en/releases.md` (`## Unreleased` and the newest release), `guide/roadmap.md`, `.agents/docs/index.md` "Ledger", `git log --oneline -15` |
| ledger | for a numbered file, its row in `.agents/docs/index.md`, then the file (a closed one is in `.agents/docs/archive/`); for a finding ID, `grep -rnE '\bM2\b' .agents/docs/{audit,issues,archive}` |
| how-to | `guide/installation.md`, `guide/examples.md`, `CONTRIBUTING.md`; recipes in `.agents/docs/shape.md` "Commands" |
| term | `references/glossary.md`, then the source it names |
| docs | `.agents/docs/index.md`, `.agents/docs/rules.md` "Where a fact lives" |

How to read them:

- `architecture.md` is over 370 KB and its table rows are long. Find the record with `grep -n '^| K219 '` or `grep -n '^### D75\.'` and read that part. Never read the file whole. To find a K row by subject, search the table for more than one word (`grep -n -i '^| K[0-9]* .*drop'`), because a row may name the thing differently from the person.
- A finding ID belongs to one review: `F-03` and `M2` mean nothing without their audit. Search the archive too. An audit, its issue, and its plan that share an ID are one subject. When unrelated documents use the same ID, answer for the newest audit and name the others in one line.
- **The newest dated entry wins.** Ledger files keep their first text and add follow-ups at the end, so search the whole file, and the archived issue, before you call something open. Report the last status with its date.
- **The code wins over every document.** For "does X work now", confirm it in the code or a test before you say yes. Say so when a page is behind.
- `## Unreleased` and `main` are not on crates.io. Name the release a feature ships in from the release notes or rustdoc, never from a version in a nearby sentence: rustdoc ends with `Since v<x.y.z>.`, and the version is in the root `Cargo.toml`.
- "Works", "planned", and "not supported" come from the limitations and roadmap pages, not from a file that happens to exist.
- A Kysely claim comes from `research/kysely.md` or its source at the commit that file names, never from memory.

## 3. Shape the answer

Use the topic's shape in [references/answer-shapes.md](references/answer-shapes.md). All of them:

1. **Start with the answer**, in one or two sentences. A yes-or-no question gets yes or no first.
2. **Support it** with the few facts that carry it. Use a table to compare, a short Rust snippet with its SQL to show a feature, and a small Mermaid diagram only for a flow.
3. **Cite** each claim a reader may want to check: `path:line` for code and agent docs; the published page under `https://riipandi.github.io/kiseri/` for a user of the crate.
4. **Say what limits it**: the release, the database, the feature flag, or "not proven in production". A test run or a timing keeps its date and conditions.
5. **Point to one or two places** to go on.

Fit the reader. A user of the crate gets public API, guide pages, and no plan or decision numbers. A contributor gets crates, files, and the record behind a choice. When you cannot tell, write for the user and offer the internals in one line.

A direct question gets 3 to 10 lines, the overview at most 40. Explain a project term the first time, unless the person already used it correctly.

Snippets come from a guide page, an example, rustdoc, or a test, so they are known to compile. A snippet you adapt is marked as not run. Sample data follows `rules.md`, "Sample data".

## 4. When the files do not answer

Say so, name the files you checked, and stop. General knowledge of a database or another crate goes in its own sentence, marked as not from this repository. Never invent an API item, a version, a number, or a status.

A wrong or missing page is worth telling the person, with the path. Do not fix it here.

## 5. Check before sending

- The answer is in the person's language; code, paths, commands, and API names stay as they are.
- Each claim is in a source you read this time, and each link and path exists.
- Nothing planned or unreleased reads as available.
- No secret or value from a `.env` file is shown.
- You changed no file.
