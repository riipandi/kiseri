---
status: done
created: 2026-12-15T03:55:00+07:00
plan: plan-00010-docsite-revamp
---

# Handover: the docsite is versioned, with release notes, a width toggle, and a new landing page

## What this session did

Ran plan-00010 on `docs/docsite-revamp` (draft PR #34); the owner approved phases 1 to 6 on 2026-12-15 and chose the picks in the plan (Q1 to Q4). The docs live in `docsite/docs/0.x/` with `multiVersion` making `0.x` the default (no URL prefix, so every old URL still works), and `theme/VersionSwitcher.tsx` draws the switcher while there is one version. The release notes are a page of the site, `docsite/docs/0.x/releases.md` (a timeline with a sticky meta column, built by the rehype plugin `docsite/release-sections.ts` and `theme/releases.css`), and `CHANGELOG.md` is deleted; `release.yml` reads the `## vX.Y.Z` section with `awk`. The layout is two widths (compact and wide) set by variables in `theme/layout.css`, switched by `theme/WidthToggle.tsx` with a head script that applies the stored choice before the first paint; `theme/SiteFooter.tsx` is the shared footer. The landing page (`theme/Home.tsx`, `theme/home.css`) has the install copy, a client-side GitHub star count, a Postgres and SQLite demo, and a "Try it today, from a checkout" block. Three commits went beyond the plan at the owner's request: a README revamp (`563cee4`), a Limitations page (`70458a6`, which also replaced the "git dependency" advice with "local checkout": the repository uses SHA-256 object IDs and Cargo fetches only SHA-1 ones), and a release notes tidy (`4fbc32e`).

Ledger moves: `handover-00009` moved to `archive/` (its plan, plan-00008, is archived and done; the two open issues it names stay in `issues/`). `rules.md` ("Where a fact lives") gained the rule that a change which adds or removes a known limit edits `limitations.md` in the same commit, and `shape.md`, `CONTRIBUTING.md`, and `AGENTS.md` (the Audience line) describe the docsite as built. `index.md` points at this handover and the plan row.

## Commits (this slice)

- `26d100a` `docs: plan the docsite revamp` and `155f210` `docs: approve the docsite revamp plan`.
- `7df12c5` `docs: version the docsite, starting with 0.x` and `87cba46` `docs: configure multiVersion and document adding a version` (phase 1).
- `36aeb94` `docs: keep the release notes on the docsite and drop CHANGELOG.md`, `4bb2823` `docs: add the release notes page and point the rules and release workflow at it`, and `4fbc32e` `docs: tidy the release notes page` (phase 2).
- `e5d1a99` `docs: tighten the docs layout and add a width toggle` (phase 3).
- `9823982` `docs: redesign the landing page` (phase 4).
- `563cee4` `docs: tidy the README with badges, features, and a status column` and `70458a6` `docs: add a limitations page and drop the git-dependency advice` (extra).
- Phase 5: `docs: record the docsite revamp and close plan-00010`, the commit that carries this file.

## What stayed open / the trap

- **Merging PR #34 waits for the owner.** Nothing else of plan-00010 is open once the final validation is recorded.
- **When 1.0 ships**, copy `docs/0.x` to `docs/1.x`, change `multiVersion`, and change the `notes=` path in `release.yml` (`CONTRIBUTING.md`, "Adding a version").
- **Trap: in Rspress 2.2.0 the default version's own switcher entry drops the first path segment of the current page** (`/guide/errors` becomes `/errors`). `VersionSwitcher.tsx` works around it for the single version; check the entry again with a second version, and crawl `doc_build` for broken links.
- **Trap: Rspress lists h3 and h4 headings in the page outline.** The release notes use bold lines for area labels so the outline lists versions only.
- **Trap: `theme/` is not type-checked** (`tsconfig.json` covers `docs/` and the config); a TSX mistake shows up in the build or in the browser, so run `just docsite-build` and open the page.

Suggested skills for the next session: `ship` only when the owner asks to merge PR #34; `agent-docs` for the next plan.
