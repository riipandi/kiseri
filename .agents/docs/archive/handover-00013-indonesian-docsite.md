---
status: done
created: 2026-12-17T02:00:00+07:00
plan: plan-00015-docsite-indonesian-locale
---

# Handover: the docsite is served in English and Indonesian

## What this session did

Executed plan-00015 (phases 1 to 7) on `docs/docsite-i18n` (PR #53, draft until CI is green). The docsite serves English at the old URLs and Indonesian under `/id/`: pages moved to `docs/0.x/en/` (history kept), every page has an Indonesian copy, theme text comes from `docsite/i18n.json` and `theme/home-copy/{en,id}.ts`, and a CI script keeps the two in step. D73 records the design; there is no K-row. Owner picks O1 (`route.localeRedirect: 'never'`), O2 (the Indonesian release notes are a stub that links to the English page), and O3 (every page) were applied as decided.

The footer lost its `Docs 0.x` label (owner request, folded into Phase 2) and the legal row is a single wrapping line.

## Commits

- `docs: serve the docsite under an English locale` (`b87c775`): the move, `lang`/`locales`/`route`, the import and workflow paths.
- `docs: translate the landing page and theme into Indonesian` (`5071f2f`): `i18n.json`, `home-copy`, `localePath.ts`, the footer change, `id/index.md`, `id/_nav.json`, `id/releases.md`.
- `docs: translate the guide into Indonesian` (`6ca429a`): 75 Indonesian files under `id/guide/`.
- `ci: check that the docsite locales match` (`21254c1`): `docsite/scripts/check-locales.mjs` and its `docsite.yml` step.
- `docs: explain how to edit the docsite in two languages` (`758d7b4`): CONTRIBUTING and the Unreleased line (count 140).
- `docs: record the Indonesian docsite and close the plan`: D73, the sync rule, `shape.md`, `rules.md`, the index, the archive.

## Validation

Clean `pnpm build` (dead links and anchors are checked on a cold build only, so remove `doc_build` and `node_modules/.cache` first), `node docsite/scripts/check-locales.mjs` (fails on a deleted page, a changed code character, and a removed home-copy key; each tried and undone), `rumdl check .`, the nav active state on `/id/` pages, a `transaksi` search that returns Indonesian pages only, and the theme at 390px and 1280px in light and dark. The Postgres and SQLite gates did not run: no Rust changed.

## What stayed open / the trap

- **The owner reviews the Indonesian text** in the PR before it merges; merging waits for the owner.
- **Trap: a heading that another page links to** needs its English slug in the Indonesian page (`## Heading {#english-slug}`), including slugs with an underscore (`why-and_where`); a cold build lists the dead ones.
- **Trap: theme links** are not prefixed by Rspress; use `useLocalePath()`.
- **Observation:** the landing page says "Thirteen runnable examples" while the examples page lists fifteen rows; both languages carry the old number.
- Plan-00014's Phase 5 note: that plan is archived, so there is nothing to add (n/a).
