---
status: done
created: 2026-12-15T03:09:38+07:00
updated: 2026-12-15T04:10:00+07:00
phases:
    - id: 1
      title: Versioned docs with a 0.x switcher
      status: done
      note: >-
        Verified in @rspress/core 2.2.0: version folders are the only content Rspress scans
        (docs/0.x); the default version has no URL prefix, so every URL is unchanged (55 output
        files identical, link crawl 0 broken before and after). Its own switcher renders only from
        two versions (NavVersions: items.length > 1), so theme/VersionSwitcher.tsx draws the same
        dropdown for one version. A page outside the version folders routes, but the other
        versions' nav and switcher link to a missing /<version>/ copy, so releases.md goes in the
        default version folder (phase 2). Quirk: the default version's own switcher entry drops the
        first path segment of the current page (CONTRIBUTING.md, Adding a version).
    - id: 2
      title: Release notes move into the docsite
      status: done
      note: >-
        releases.md lives in docs/0.x (Rspress routes a page outside the version folders, but the
        other versions' nav and switcher would link to a missing copy). Layout: sticky meta column
        beside each release, built by a rehype plugin that wraps each release in a section (the
        markdown stays one ## per release); no sidebar, page centred with the outline. Area labels
        are bold lines, not h4: Rspress 2.2.0 lists h3 and h4 in the outline. Copy Markdown stays
        (no per-page switch in 2.2.0). release.yml reads the ## vX.Y.Z section and makes site links
        absolute for the GitHub Release; CHANGELOG.md is deleted.
    - id: 3
      title: Docs layout, header, and footer with a width toggle
      status: done
      note: >-
        Rspress sizes its layout from --rp-sidebar-width, --rp-content-max-width, and
        --rp-outline-width, so theme/layout.css only sets those (compact 240 + 720 + 200, wide 260 +
        860 + 200, 60px content padding) and one --k-gutter used by the header, the docs, the
        releases page, and the footer; no Rspress component is replaced. At 1440px the compact
        container measures 1280 (header, sidebar, and outline edges match) and the wide one 1400:
        the 20px minimum gutter keeps the full 1440 for viewports from 1480px. The wide layout and
        its toggle start at 1360px, below which they would change nothing. The toggle
        (WidthToggle.tsx) sets data-layout on html and stores it under kiseri-layout; a head script
        in rspress.config.ts applies it before the first paint. The theme switch and GitHub stay in
        the header down to 1024px (Rspress hides them below 1281px). Version switcher: a chip,
        hidden under 769px with the other menu items.
    - id: 4
      title: Landing page
      status: done
      note: >-
        Home.tsx and home.css rewritten inside the existing teal, hairline look. Hero (one line, Get
        started to the introduction, Star on GitHub with a client-side count cached in
        sessionStorage and no number on failure, and the cargo add command with a copy button beside
        an Unreleased note that links to Installation), a Postgres and SQLite demo with a tab switch,
        four feature rows each linking to its guide, a comparison strip with the four pages, a
        closing call to action, and the shared footer. Surprise item: a "Try it today, from a
        checkout" block, a status list (Works, Planned, and a link to the limitations page) beside
        three copyable commands that clone the repository and run the sqlite-basic example, which
        was run to check the claim. The copy lives in the component, so index.md keeps only the page
        type and title.
    - id: 5
      title: Agent docs sync, ledger close, handover
      status: done
      note: >-
        shape.md already carried the docsite layout from phases 1 to 4 and gains the Limitations
        page; rules.md gains the rule that a change adding or removing a known limit edits
        limitations.md in the same commit; AGENTS.md (the Audience line) was fixed in phase 2;
        CONTRIBUTING.md describes the release notes, the Limitations page, and the theme files.
        handover-00010 written, handover-00009 archived.
    - id: 6
      title: Final validation
      status: done
      note: >-
        Green, no commit of its own. just docsite-build and rumdl check clean; link crawl 23 pages,
        1369 links, 0 broken; the version switcher on all 22 pages with /guide/introduction at 200;
        the release.yml awk on v0.0.0 gives 12 lines; layout measured compact (container 1280,
        sidebar 240, outline 200) and wide (1400, 260, 200) in light and dark, 390px without a
        horizontal scroll, the stored layout applied before first paint on reload; landing CTAs,
        star count (ok, 403, offline, bad body, cached revisit), install copy, and demo tabs checked;
        just verify green (735 tests, the README doc test, cargo deny). The only CHANGELOG hits left
        are this plan, the index and handover rows, the line in shape.md and CONTRIBUTING.md that
        says it is gone, and .git internals.
---

# Revamp the docsite: versions, release notes, layout, and landing page

## Objective

The owner asked for four docsite changes on 2026-12-15:

- docs per major version (`0.x`, `1.x`, `2.x`, and so on);
- a tidier docs layout, with a header and a narrower sidebar;
- a landing page that is easier to follow and turns visitors into users, with content, header, and footer widths that line up;
- a release notes page shaped as a timeline.

The owner also chose to delete `CHANGELOG.md`. The docsite release notes become the single source of truth.

## Current state (verified in the tree, 2026-12-15)

- **Rspress.**
  - Version: `@rspress/core` 2.2.0, set up in `docsite/rspress.config.ts`.
  - Docs root: `docsite/docs/`, holding `index.md`, `guide/` with 15 pages, and `guide/comparison/` with 5.
  - Theme: `docsite/theme/index.tsx` wraps `Layout` with a custom `HomeLayout` (`Home.tsx`, 246 lines). The styles are `index.css` (431 lines, with the sidebar groups from #33 and the Shiki gutter from #32) and `home.css` (579 lines).
  - Navigation: `_nav.json` has one "Guide" item.
- **Multi-version support.** Rspress reads `multiVersion` (`default`, `versions`) from the site data. Its runtime takes the version from the first path segments (`@rspress/core/dist/runtime/initPageData.js:45-53`); the default version is served without a prefix. Phase 1 must verify the folder layout it expects and whether a page can sit outside the version folders.
- **CHANGELOG.md.**
  - It has `[Unreleased]` and `[0.0.0] - 2026-12-11`, in Keep a Changelog form.
  - `release.yml` reads the `## [X.Y.Z]` section as the GitHub Release notes (`.github/workflows/release.yml:5`, `:48-57`) and copies `CHANGELOG.md` into each archive (`:120`).
  - It is named in `AGENTS.md`, `rules.md`, `shape.md`, `index.md`, `CONTRIBUTING.md`, `.github/PULL_REQUEST_TEMPLATE.md`, the `agent-docs`, `ship`, and `triage-issue` skills, `docsite/docs/guide/roadmap.md`, and `docsite/theme/Home.tsx`.

## Decisions (owner picks, 2026-12-15)

- **Q1: versioning.**
  - The `0.x` version exists now, and the switcher shows it in the header.
  - The docs move to the version folder Rspress expects for `0.x`. `0.x` is the default version, so its URLs keep no prefix and existing links do not break.
  - When `1.0` ships, `0.x` is copied to `1.x`, `1.x` becomes the default, and `0.x` keeps its prefix.
- **Q2: release notes.**
  - `CHANGELOG.md` is deleted. Its content moves into the docsite release notes, which are the only record of user-visible changes.
  - `release.yml` reads the release notes for a tag from there.
  - Every rule, skill, template, and doc that names `CHANGELOG.md` is rewritten to name the release notes page.
- **Q3: landing page goals.** The page drives all four of these, plus one feature of the executor's choosing ("surprise me"):
  - "Get started", which links to the introduction and installation;
  - GitHub stars;
  - copying the install command;
  - comparing with SQLx, SeaQuery, Diesel, and hand-written SQL.
- **Q4: layout.**
  - A compact or wide toggle in the header, compact by default.
  - Compact: sidebar about 240px, content about 720px, outline about 200px, all in a container about 1280px wide.
  - Wide: sidebar about 260px, content about 860px, container about 1440px.
  - The header and footer share the container, so their edges line up with the content.

## Design (settled here; a change is a stop-and-ask)

- **Release notes format** (revised by the owner on 2026-12-15 after the first timeline version; the format is the "Release notes" rule in `rules.md`).
  - One markdown page, `releases.md`, in the default version folder (`docs/0.x/`): Rspress routes a page outside the version folders, but the other versions' navigation and switcher then link to a missing copy.
  - `## Unreleased` first, then `## vX.Y.Z` with the date in italics on its own line. Each release has a short summary, `Highlights` (three to six one-line bullets linking to the guide), and its entries grouped by area (General, Query builder, Schema and migrations, CLI, SQLite, Postgres, Turso/libSQL), each entry one line starting with a verb and ending with its pull request. A release with more than about fifteen entries puts them under `All changes (N)`.
  - The layout is two columns: a sticky meta column (version, date, and a `Latest` badge on the newest published release) beside the content, with no sidebar and the page centred with its outline. The markdown stays plain; a small rehype plugin for that page wraps each release in a `section`, and CSS scoped to it does the rest. No parser and no data file, so `release.yml` keeps a small `awk` that extracts one `##` section.
  - The archives ship `README.md` and the licenses, but no release notes copy. The GitHub Release body carries the notes, and the README links to the page.
- **Width toggle.**
  - A header button sets `data-layout="compact|wide"` on `<html>` and stores the choice in `localStorage`.
  - An inline script in `head` applies the stored value before the first paint, so the layout does not flash.
  - Widths are CSS variables on `[data-layout]`.
  - The button is keyboard reachable, has an `aria-pressed` state, and is hidden on narrow screens where the toggle changes nothing.
- **GitHub stars.**
  - A "Star on GitHub" button that fetches the count from the public GitHub API in the browser, with no token, and caches it in `sessionStorage`.
  - If the fetch fails, the button shows no number.
  - No count is baked in at build time, so the build needs no network access.
- **Install command.** A copy button for `cargo add kiseri kiseri-sqlite`. While the crates are 0.0.0, the line next to it says the crates are unreleased and links to the installation page, as `installation.md` does today. The landing page never claims a working `cargo add`.
- **No new dependency.** Rspress built-ins, CSS, and small TSX components only. If something seems to need a package, stop and ask.
- **Skills.**
  - `impeccable` for the landing page and layout design: run its critique on the result.
  - `clarity` for the copy.
  - `agent-docs` for the ledger.
  - `playwright-cli` for screenshots.

## Approval

The owner approved every phase (1 to 6) on 2026-12-15.

## Execution rules

- One atomic commit per phase, with the message named in its heading, pushed to this plan's draft pull request. Merging waits for the owner.
- No product code changes. Only `docsite/`, the docs, the skills, `.github/`, and `CHANGELOG.md` (deleted) change.
- **Validation per phase:**
  - `just docsite-build` and `rumdl check .`;
  - light and dark screenshots on desktop (compact and wide from phase 3 on) and at a 390px mobile width, looked at before each commit;
  - no console error and no hydration warning.
- Every internal link resolves after the version move. The phase 1 check crawls `doc_build` for broken links with a small script, not a new package.
- Copy follows `rules.md`: sample data from Harry Potter and Dan Brown, no claim the tree does not back.

## Phases

1. **Versioned docs with a 0.x switcher.**
   - Move `docsite/docs` content into the `0.x` folder Rspress expects.
   - Set `multiVersion: { default: '0.x', versions: ['0.x'] }` and show the switcher.
   - Keep the URLs, then run the link check.
   - Write a short "Adding a version" section in `CONTRIBUTING.md`.
   - _Commit: `docs: version the docsite, starting with 0.x`._
2. **Release notes move into the docsite.**
   - Write `releases.md` from `CHANGELOG.md` (`Unreleased` and `v0.0.0`) in the area-grouped format, with the sticky two-column layout.
   - Add it to the header nav as "Releases".
   - Delete `CHANGELOG.md`.
   - Point `release.yml` at the page: the `awk` reads `## vX.Y.Z`, and a missing section still fails the tag run. Drop the archive copy.
   - Rewrite every mention listed in "Current state".
   - Check the `awk` on the new file locally for `0.0.0`.
   - _Commit: `docs: keep the release notes on the docsite and drop CHANGELOG.md`._
3. **Docs layout, header, and footer with a width toggle.**
   - Set the container, sidebar, content, and outline widths, and add the toggle and the no-flash script.
   - Restyle the header: logo, Guide and Releases, version switcher, search, width toggle, theme, GitHub.
   - Add a docs footer in the same container.
   - Keep the sidebar groups from #33 and the code gutter from #32.
   - _Commit: `docs: tighten the docs layout and add a width toggle`._
4. **Landing page.**
   - Redesign `Home.tsx` and `home.css`:
     - a hero that says what kiseri is in one line, with "Get started", "Star on GitHub", and the install copy;
     - a short query-to-SQL demo for both dialects;
     - the main features: runtime-agnostic, database-agnostic, safe SQL, migrations and CLI;
     - a comparison strip linking to the four comparison pages;
     - a final call to action and the footer.
   - Add the "surprise me" item, named in the phase note. It stays within no new dependency and no unbacked claim.
   - Balance the widths with the header and footer.
   - Run the `impeccable` critique and fix what it finds.
   - _Commit: `docs: redesign the landing page`._
5. **Agent docs sync, ledger close, handover.**
   - Update `shape.md` (docsite layout, versions, release notes), `rules.md` ("Where a fact lives": release notes instead of `CHANGELOG.md`), and `AGENTS.md` (the Audience line).
   - Update the index rows and write the next handover.
   - _Commit: `docs: record the docsite revamp and close plan-00010`._
6. **Final validation.** Run the matrix below. _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Build | `just docsite-build`, `rumdl check .` | clean |
| Links | link crawl over `doc_build` | no broken internal link |
| Versions | the switcher on every page, URLs unchanged | `/guide/introduction` still resolves |
| Release notes | the page renders the timeline, and the `awk` from `release.yml` extracts `v0.0.0` | non-empty notes |
| Layout | compact and wide, light and dark, 390px mobile, reload keeps the choice with no flash | screenshots match the widths |
| Landing | hero, CTAs, stars (with and without network), install copy, comparison links | every CTA works, no console error |
| No stale name | `grep -rn CHANGELOG` outside `archive/` and `handover/` | no hit, apart from history entries |

## Explicitly out of scope

- A `1.x` copy (it waits for the 1.0 release).
- Search changes beyond what the header restyle moves.
- Analytics or any tracking script.
- Translations.
