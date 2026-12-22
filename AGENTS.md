# Agents Instructions

Always-on rules. Detail lives in `.agents/docs/` (map: `index.md`); `crates/AGENTS.md` adds the must-knows of the crates. Before a change, read `.agents/docs/shape.md` (layout, commands) and the section of the area file it touches: `rust.md` (Rust code, SQL safety, tests), `rules.md` (cross-area), `architecture.md` (decisions).

[Kysely](https://github.com/kysely-org/kysely) is the design reference: follow its source at a named commit (`.agents/docs/research/kysely.md` maps the files), and record every difference from it, deliberate or forced (concept, behavior, emitted SQL, API shape, errors), as a row of "Differences with Kysely" in `architecture.md`, in the commit that introduces it.

## Working rules

- Verify behavior in the tree before documenting, testing, or building on it; a declared module, a file, or a doc entry is not proof. A claim in a plan or doc is a hypothesis until the tree confirms it.
- Early-stage project: no backward compatibility, no legacy shims; a replaced name or shape is removed.
- Do not add, remove, or rename a top-level directory or a crate unless asked; extend an existing crate or module.
- No new dependency without the owner's approval (`rules.md`, "Dependencies").
- The public API is the product. A new or changed `pub` item, a renamed builder method, or a change to the SQL a builder emits is an ask-first decision unless a plan already settles it.
- Comments (`rules.md`, "Comments and names"):
  - A comment carries what the code cannot (a why, a contract, a trap); never restate the next line.
  - It never cites a plan, a roadmap entry, a decision ID, or a doc file; it states the reason itself.
  - Names (branches, tests, functions, files, scripts, CI jobs, PR titles) say what a thing does, never which plan made it.
  - The doc comment of an item a feature adds ends with `Since v<x.y.z>.`, the release that first ships it.
- Chat follows the user's language. Files, code, identifiers, and commit messages are English.
- Sample data comes from Dan Brown's novels and Harry Potter, never `John Doe`, `foo`, or lorem ipsum (`rules.md`, "Sample data").
- Never print a secret or rewrite a `.env` without consent. Never drop a database or schema you did not create in the same turn.

## Ambiguous decisions

Stop and ask before writing code, public APIs, or config when the request fits more than one crate or module; implies an unnamed builder method, trait, feature flag, CLI command, or config key; is hard to undo (a published crate name, a public trait, the migration table schema, a CLI flag users script against); or needs an invented rule where Kysely is silent. A rule the docs already settle is not a question.

Ask in this shape, then wait; if the owner already chose in the thread, do not re-ask (confirm only a delta that new facts cause):

```text
Unclear: <decision>. A wrong pick means <cost>.

1. <option>: <consequence>
2. <option>: <consequence>  [recommended: <one reason>]
3. Other: reply with the design you want
```

## Workflow

- **Docs sync.** A change lands its documentation in the same commit; `rules.md` ("Where a fact lives") says which file. Outdated prose is a defect of the change. The `agent-docs` skill carries the closing sweep.
- **Docsite sync.** Every feature, bug fix, or other change a user can see updates `docsite/docs/` (and `docsite/theme/` when the homepage states it) in the same change, in both languages (`en/` and `id/`; `CONTRIBUTING.md`, "Writing in two languages"), so the site always matches `main`: status labels, examples, and the comparison page. Run every Rust snippet you add or change before committing it; a page that describes behavior the tree no longer has is a defect, and so is a page that exists in one language only (`docsite/scripts/check-locales.mjs` fails on it). Every plan carries a docsite sync phase.
- **Findings.** A finding that outlives the turn goes to `.agents/docs/issues/` when found (`agent-docs`).
- **Plans.** A plan in `.agents/docs/plans/` is a contract, and the owner reviews it before any code. Without asking, the agent writes it on the branch that will carry the work (`feat/…`), commits it, pushes, and opens a draft pull request; open picks go in the plan and in the reply ("Ambiguous decisions" shape). The owner's approval records the picks and names the phases it covers; each phase is then committed and pushed to that pull request without asking. Merging waits for the owner's word.
- **Validation.** Run the gates in `shape.md` ("Commands") before claiming a change works. A compiler or builder change carries SQL snapshot tests (SQL text and parameters) for each dialect it touches. A driver, executor, or migrator change also runs the suite of each database it touches against a real database (`just test-sqlite`, `test-turso`, `test-libsql`, `test-duckdb`, `test-pg`, `test-mysql`, `test-mariadb`, `test-mssql`; `shape.md` says what each needs). A CLI change gets a live run against a scratch database under `/tmp`.
- **Owner check.** When finished work leaves something for the owner, end the reply with an `Owner check` section: a numbered list, each item saying what to do and why. It covers a check only the owner can do, a decision the agent needs, a command the agent was denied (as `! <command>`), and a push or cleanup waiting for approval. Leave it out when nothing waits. A subagent's report carries the same section, and the coordinator relays it.
- **Library docs.** Check crates against the docs of the locked version (docs.rs, changelogs); the locked source wins. Check Kysely against its source, not its website.
- **Audience.** `.agents/docs/` is for agents (English, `file:line` evidence). Human docs are `README.md`, `PRODUCT.md` (purpose, users, principles), `CONTRIBUTING.md`, `docsite/docs/` (the Rspress site: landing page, guides, and the release notes page `0.x/en/releases.md`), and the rustdoc of public items: no internals beyond what a crate user or contributor needs.

## Subagents

Match the model to the work. Project agents live in `.claude/agents/`, each with its model in the frontmatter; use them instead of a fork (a fork runs on the main model). A commit's attribution trailer names the model that made it.

- **Haiku 5.5** for light work: `committer` (stage, commit, push, PR and release chores, small doc or config edits), `scout` (narrow read-only lookups), `tester` (gates, reproductions, database checks).
- **Sonnet 5.5** for medium work: `executor` (approved plan phases and other implementation), `researcher` (comparing crates or approaches; reading Kysely and other upstream source; scratch experiments), each escalating to the main thread when the work gets harder.
- **Opus 5.5** in the main thread: thinking, API and system design, research that needs deep reasoning, and heavy tasks.

Delegate when the work splits. The main thread reads, decides, designs, and coordinates; a piece big enough to repay an agent's start-up reading (a plan phase, a gate run, a wide lookup, research across sources) goes to its agent, and independent pieces run in parallel. A piece the main thread can finish in a handful of tool calls stays in the main thread. Brief an agent once, fully, and do not redo its work after it reports. Where two agents fit:

- A plan phase goes to `executor`.
- `researcher` never edits the repo; `tester` never fixes product code; `committer` changes nothing beyond the brief and stops on a failing check.

Agents that run at the same time on overlapping files each get their own worktree (`isolation: "worktree"`). Every brief names the branch, the release the work ships in (for `Since v<x.y.z>.`), what to stop for, and the report's `Owner check`.

## Skills

A skill advises; this file and `.agents/docs/` win. Project skills live in `.agents/skills/` (`.claude/skills` links there).

- `agent-docs`: any ledger or docs work (plan, issue, roadmap, handover, audit, research, index, `docsite/docs/`); `handoff` writes a handover on request.
- `rust-verify-harden`: before a Rust change claims done.
- `deep-audit`: evidence-based audit of a feature or the whole crate set; reports go to `.agents/docs/audit/`.
- `security-review`: before a change to identifier quoting, value binding, raw SQL helpers, or the CLI's handling of connection strings claims done.
- `rebase`: sync the current branch onto the default branch, keeping uncommitted work without a stash.
- `ship`: commit, push, PR, merge, and, when the merged work warrants it, the release (the tag triggers the archives, the Homebrew tap, the crates.io publish, and the GHCR image).
- `triage-issue`: resolve a GitHub issue (number, URL, or search), verify it against the tree, decide the outcome, and plan or fix it with `Closes #N`.
- `clarity`: human prose (commit and PR text, docs, rustdoc).

## Git

- New work never starts on `main`. Before the first edit run `git branch --show-current`; on `main`, create a branch for the work (`feat/…`, `fix/…`, `docs/…`, `chore/…`, `refactor/…`, `ci/…`, `release/vX.Y.Z`). Subagents stay on the branch the brief names. Work reaches `main` through a pull request.
- Stage explicit paths and check `git status`; never `git add -A` or `git add .`.
- Message: `{feat,fix,docs,refactor,test,chore,ci}[(scope)]: <concise message>`; the scope is a crate without its prefix (`core`, `sqlite`, `turso`, `libsql`, `duckdb`, `postgres`, `mysql`, `mssql`, `macros`, `conformance`, `cli`) or a top-level area (`docsite`, `release`, `deps`). Push only a branch whose work is authorized (a plan, `ship`, or the owner's request); never `main`.
- Commit only when asked. Writing a plan covers its commit, push, and draft pull request; a plan go-ahead covers its phases' commits and pushes; invoking `ship` covers its commits, push, PR, and merge. Otherwise recommend the message and paths.
- Never `git reset --hard`, `git checkout .`, `git clean -fd`, `git stash`, `git commit --no-verify`, or `git push --force`.
