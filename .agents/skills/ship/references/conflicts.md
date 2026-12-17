# Conflicts

Which conflicts the `ship` skill resolves on its own, and which go to the owner.

## Resolve: both sides added

Two branches each added entries under `## Unreleased` in `docsite/docs/0.x/en/releases.md`:

```text
<<<<<<< HEAD
**Query builder**

- Change `select_from` to accept a table alias.
=======
**Query builder**

- Add a `merge_into` query builder.

**SQLite**

- Change the dialect to bind booleans as integers.
>>>>>>> origin/main
```

Keep every entry, one label per area, in the page's area order (General, Query builder, Schema and migrations, CLI, SQLite, Postgres, Turso/libSQL), and raise the `All changes (N)` count by the entries you merged:

```text
**Query builder**

- Add a `merge_into` query builder.
- Change `select_from` to accept a table alias.

**SQLite**

- Change the dialect to bind booleans as integers.
```

The same rule covers rows added to a doc table, lines added to an index, and imports added to one `use` list: keep both, in the file's order.

## Resolve: one side edited a long line the other also edited

A one-line table row in `.agents/docs/shape.md` changed on both sides for different facts. Take the default branch's line, then reapply this branch's edit as a text replacement (find the phrase it changed in `git show <commit> -- <file>`), and check both facts are present.

## Ask: anything about behavior

Stop and show both sides when the conflict is in code logic, a test's expected value, a decision record's wording of a rule, a config default, a migration, or a route. Say what each side does and which you would keep; wait for the owner.

## After resolving

`git add <file>` for each, `git status --short` shows no `UU`, then continue (`git rebase --continue`, or `git commit --no-edit` for a merge). The test run in step 4 counts only after the last resolution.
