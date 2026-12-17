# PR title and body

Written from the actual diff and commits (`git log origin/<default>..HEAD`, `git diff origin/<default>...HEAD --stat`), never from the plan's intent alone. English, plain words (`clarity` skill). At most about 20 lines before the trailer.

## Title

Imperative, under about 70 characters, conventional prefix when one change dominates: `fix(sqlite): compile default insert values as null`. A stack of several features: `feat: merge queries, window functions, and the camel-case plugin`.

## Body

```markdown
## Summary

- <what changed and why, one to three bullets>

## Changes

- **<area>:** <the change that matters to a reviewer>
- **<area>:** <…>

## Testing

- `just verify`: <N> passed, <M> skipped (Rust). `just test-ui`, `just test-web`, `just check-ui-docs`: <result>, for the areas the PR touches.
- Live check: <what was checked, light and dark, at which widths>, or "none: <reason>".

## Heads-up

- <an action the merger must take: merge #18 first; run `just compose-up` before trying it>

## Notes

- <context: a recorded decision and where it is recorded; a known limit>

Closes #<n>

🤖 Generated with [Claude Code](https://claude.com/claude-code)
```

Drop `## Heads-up` and `## Notes` when empty. The last line is the PR trailer from the session's attribution reminder.

## What goes where

- **Testing** says what ran and its result, and a pre-existing failure verified on the default branch: "the macOS leg fails on `main` too, unrelated".
- **Heads-up** is actions: merge order for stacked branches, a new dependency the owner must know, an owner check that needs a real database server or a crates.io login.
- **Notes** is context: a behavior decision (name its `architecture.md` record), a new rule, a limit left on purpose.

## Example

```markdown
## Summary

- Insert queries take an `on_conflict` clause, compiled to `on conflict … do update` on Postgres and SQLite.

## Changes

- **kiseri:** `OnConflictNode`, `OnConflictBuilder`, and the compiler's visit for it.
- **kiseri-sqlite:** a snapshot test for the `excluded.` reference.
- **Docs:** `docsite/docs/0.x/en/releases.md`, `README.md`.

## Testing

- `just verify`: 412 passed.
- `just test-pg` against Postgres 18: 57 passed.
```
