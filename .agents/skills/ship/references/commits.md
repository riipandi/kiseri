# Commits

How the `ship` skill splits work into atomic commits without interactive git.

## Grouping

One commit is one reason to change: a feature with its tests and its docs, a fix with its regression test, a refactor that changes no behavior, a CI change. Each commit builds and passes the gates of the areas it touches on its own (`just verify` for Rust; `just typecheck` and the `packages/` suites in `.agents/docs/shape.md`); when two units depend on each other, the one depended on goes first.

Signals that changes belong apart:

- They would get different commit types (`feat` and `ci`).
- One could be reverted without breaking the other.
- The owner made one of them (an edit you did not make and were not asked to ship stays out; ask if unsure).

## Staging whole files

```sh
git add crates/kiseri/src/lib.rs crates/kiseri-sqlite/src/lib.rs docsite/docs/0.x/en/releases.md
git status --short
git commit -F /tmp/kiseri-msg.txt
```

## Staging part of a file

`git add -p` is interactive and unavailable. Write the hunks you want as a patch and apply it to the index only:

```sh
git diff -- crates/kiseri/src/compiler.rs > /tmp/kiseri-compiler.diff
# edit /tmp/kiseri-compiler.diff: keep the hunks of this unit, delete the others (whole @@ blocks)
git apply --cached --check /tmp/kiseri-compiler.diff
git apply --cached /tmp/kiseri-compiler.diff
git diff --cached --stat
```

The working tree keeps every change; only the index takes the chosen hunks. When a hunk mixes two units, split the edit in the file instead (commit one state, then make the second edit).

## Message

```text
feat(open): open the selected file with the default app

<why, only when the subject and the diff do not make it obvious>

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

Use the trailer from the session's attribution reminder; the line above is an example.

## Never

`git add -A`, `git add .`, `git commit --no-verify`, `git commit --amend` on a pushed commit, or a commit on the default branch.
