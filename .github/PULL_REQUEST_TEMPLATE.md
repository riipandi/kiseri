<!--
Thanks for contributing. Keep the title in the commit style: `type(scope): what changed`,
for example `fix(sqlite): compile default insert values as null`.
Delete any section that does not apply.
-->

## What and why

<!-- What this changes, and the problem it solves. One short paragraph is enough. -->

Closes #

## Type of change

- [ ] Bug fix (behavior that was wrong is now right)
- [ ] Feature (new behavior)
- [ ] Breaking change (a public type, function, trait, or generated SQL changes shape)
- [ ] Refactor or performance (no change in behavior)
- [ ] Docs, tooling, or CI

## Crates and dialects

<!-- The crates this touches (`kiseri`, `kiseri-sqlite`, `kiseri-turso`, `kiseri-postgres`, `kiseri-cli`) and the dialects whose SQL changes. -->

## Generated SQL

<!-- For a compiler or builder change: the SQL and parameters before and after, per dialect. -->

## How it was tested

<!--
The commands you ran and what they reported, and what you checked by hand.
For a bug fix, the test that failed before the change and passes after it.
-->

- [ ] `just verify` (format, clippy, tests, docs, licenses)
- [ ] `just test-pg` (Postgres integration, needs `DATABASE_URL`)
- [ ] `just test-mysql` (MySQL integration, needs `MYSQL_URL`)
- [ ] `just test-mariadb` (MariaDB integration, needs `MARIADB_URL`)
- [ ] Checked by hand:

## Breaking changes and migration

<!-- What a crate user has to change. Write "None" if nothing. -->

## Checklist

- [ ] The branch is up to date with `main`, and the commits follow `type(scope): what changed`.
- [ ] Tests cover the new or fixed behavior, with SQL snapshots for each affected dialect.
- [ ] Public items are documented, and a new item ends its doc comment with `Since v<x.y.z>.`
- [ ] Docs the change touches are updated (README, `docsite/docs/`, rustdoc).
- [ ] The release notes (`docsite/docs/0.x/en/releases.md`) have a one-line entry under `## Unreleased`, in its area, for a user-visible change (rule: `.agents/docs/rules.md`, "Release notes").
- [ ] No secrets, credentials, or personal data in the diff.
