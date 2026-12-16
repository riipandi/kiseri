---
status: awaiting-approval
created: 2026-12-16T18:55:00+07:00
updated: 2026-12-16T18:55:00+07:00
phases:
    - id: 1
      title: English locale layout
      status: pending
      note: —
    - id: 2
      title: Localized theme and the Indonesian landing page
      status: pending
      note: —
    - id: 3
      title: Indonesian guide pages
      status: pending
      note: —
    - id: 4
      title: Locale parity check in CI
      status: pending
      note: —
    - id: 5
      title: Human docs sync
      status: pending
      note: —
    - id: 6
      title: Agent docs sync and ledger close
      status: pending
      note: —
    - id: 7
      title: Final validation
      status: pending
      note: —
---

# Serve the docsite in English and Indonesian

## Objective

The docsite (`docsite/`, Rspress 2.2.0) is English only. After this plan, the landing page and every guide page exist in English and Indonesian through Rspress's i18n support (<https://rspress.rs/guide/basic/i18n>). English stays the default and keeps every URL it has today; Indonesian is served under `/id/`. The boundary: this plan changes the website only. No crate, rustdoc, README, or CLI text is translated, and Kysely has no counterpart (its docs are English only), so no K-row is added.

## Current state (verified in the tree, 2026-12-16, `main` at `abb9ef6`)

- **Config.** `docsite/rspress.config.ts` sets `root: 'docs'`, `base: '/kiseri/'`, and `multiVersion: { default: '0.x', versions: ['0.x'] }`. It sets no `lang` and no `locales` (`rspress.config.ts:27-34`).
- **Pages.** All pages live in `docsite/docs/0.x/`: the landing page `index.md` (only `pageType: home` and the title), `_nav.json` (Guide, Releases), `releases.md`, and 70 files under `guide/` with their `_meta.json` files. `docs/public/` holds the assets.
- **Route order.** Rspress reads a page path as `<version>/<lang>/<path>` and drops the default version and the default language from the URL (`@rspress/core/dist/node/route/normalizeRoutePath.js:10-29`, locked 2.2.0). So `docs/0.x/en/guide/introduction.md` serves `/guide/introduction`, and `docs/0.x/id/guide/introduction.md` serves `/id/guide/introduction`.
- **Locale config (locked 2.2.0).** `lang`, `locales` (`lang`, `label`, `title`, `description`), `i18nSourcePath` (default `i18n.json` in the working directory), `i18nSource`, and `route.localeRedirect: 'auto' | 'never' | 'only-default-lang'`, default `'auto'` (`@rspress/shared/dist/index.d.ts:770`, `:1157-1170`). `themeConfig.locales` and `themeConfig.localeRedirect` are deprecated.
- **Theme text is hard-coded English.**
  - `theme/Home.tsx` (590 lines) holds the landing copy as constants: the hero lines, the trust list, the feature cards, the status list, the comparison rows, the demo labels, and the copy-button text (`Home.tsx:8-93`, `:217-220`, `:332-393`, `:459`).
  - `theme/SiteFooter.tsx` (link labels, `aria-label`), `theme/WidthToggle.tsx:38` (`Wide layout`), and `theme/ExecutionDiagram.tsx:7-14`, `:41` (the step titles and notes) carry English strings too.
- **Theme links do not follow the language.** `Link` from `@rspress/core/theme-original` adds the base, not the language (`@rspress/core/dist/theme/components/Link/getHref.js:12-31`). A theme link to `/guide/installation` on an Indonesian page lands on the English page.
- **Search is per language already.** The search panel loads the index for the page's `lang` and version (`@rspress/core/dist/theme/components/Search/useSearchPanel.js:9`, `:27`).
- **Paths outside the docsite that name `docs/0.x/`.**
  - `.github/workflows/release.yml:51` reads `docsite/docs/0.x/releases.md` for the GitHub Release notes.
  - `CONTRIBUTING.md:42`, `:46`, `:52`, `.agents/docs/shape.md:21`, `:24`, `:89`, and `.agents/docs/rules.md:18`, `:20`, `:23`, `:29` name paths under `docsite/docs/0.x/`.
  - `release-sections.ts:32` matches any file path ending in `releases.md`, so it keeps working after the move.
- **`contributing.mdx`** imports the root `CONTRIBUTING.md` through a relative path four levels up (`docs/0.x/guide/contributing.mdx:6`). The move adds one level.

## Owner picks (decided 2026-12-16)

| ID | Question | Pick |
| --- | --- | --- |
| L1 | Languages | English and Indonesian |
| L2 | Default language | English, without a URL prefix |

## Decisions

- **P1. One folder per language inside the version folder.**
  - **Layout.** `docs/0.x/en/` and `docs/0.x/id/`, each with `index.md`, `_nav.json`, `releases.md`, and `guide/`. `docs/public/` stays shared.
  - **Config.** `lang: 'en'` and `locales: [{ lang: 'en', label: 'English' }, { lang: 'id', label: 'Bahasa Indonesia', description: <the Indonesian description> }]`. The same description string feeds the Open Graph tag for English only; the `head` tags stay English, because a per-language head needs the function form and adds nothing a crawler of `/id/` misses.
  - **Why.** The locked route parser reads the version first and the language second, so this is the only order that works with `multiVersion`.
  - **Cost.** Every English page moves once (`git mv`, so history follows). URLs do not change.
  - **Rejected:** dropping `multiVersion` to keep `docs/en/` at the top: CONTRIBUTING's "Adding a version" depends on it.
- **P2. Browser language does not redirect (`route.localeRedirect: 'never'`).** Open pick O1 below. Recommended because the owner picked English as the default, a shared `/guide/...` link opens the same page for every reader, and the language switcher is one click.
- **P3. Theme text comes from two sources.**
  - **Short strings** (button labels, `aria-label`s, the footer, the width toggle, the diagram steps) go in `docsite/i18n.json`, read with `useI18n` from `@rspress/core/runtime`.
  - **The landing copy** moves out of `Home.tsx` into one module per language, `theme/home-copy/en.ts` and `theme/home-copy/id.ts`, with the same exported shape. `Home.tsx` picks one with `useLang()`. The copy is structured data (arrays of label, text, and link), which a flat key file holds badly.
  - **Links.** One helper, `theme/localePath.ts`, prefixes `/id` to a site path on an Indonesian page. Every internal theme link goes through it.
  - **Cost.** A landing change edits two copy modules. TypeScript does not check `theme/` (`shape.md`, "docsite"), so the shape match between the two modules is checked by the parity step (P6), not the compiler.
  - **Rejected:** keys for every landing sentence in `i18n.json` (about 60 keys, the structure lost); a second `Home` component per language (the layout and the demo code would be duplicated).
- **P4. What is translated.**
  - **Translated:** every Markdown page and its frontmatter `title` and `description` (they feed `llms.txt`), `_nav.json` and `_meta.json` labels, and the landing copy.
  - **Not translated:**
    - Code blocks. Each Indonesian code block is byte-identical to the English one, comments included, so a snippet is run once. A parity script checks this (P6).
    - Identifiers, commands, crate names, config keys, and error text the program prints.
    - The footer's copyright and license line (`theme/SiteFooter.tsx`), which stays the same legal text in both languages.
    - The Contributing page: `id/guide/contributing.mdx` renders the same English `CONTRIBUTING.md`, with one Indonesian sentence above it saying the guide is in English.
  - **Release notes.** Open pick O2 below. Recommended: `id/releases.md` is a short Indonesian page that links to the English release notes, which stay the single source `release.yml` reads.
  - **Wording.** Indonesian follows the `clarity` skill's `references/indonesian.md`. Terms a Rust developer reads as code stay English: query builder, driver, dialect, migration, seed, plugin, stream, row, placeholder, runtime. "Kiseri" keeps its capital K.
- **P5. Coverage.** Open pick O3 below. Recommended: every page at once, so the Indonesian switcher never leads to a 404 and the parity check holds from the first deploy.
- **P6. Parity is checked in CI, not by memory.**
  - **Check.** A step in `.github/workflows/docsite.yml`, before the build, runs a short Node script `docsite/scripts/check-locales.mjs` (no dependency) that fails when:
    - a file exists under `docs/0.x/en/` and not under `docs/0.x/id/`, or the reverse;
    - a fenced code block differs between an English page and its Indonesian page (same count, same text, in order);
    - `theme/home-copy/en.ts` and `id.ts` export different keys or array lengths.
  - **Rule.** The docsite sync rule in `AGENTS.md` and `rules.md` becomes "every docsite change lands in both languages in the same change". `docsite/scripts/` is a new folder inside an existing directory, not a top-level one.
  - **Cost.** Every future docs change is written twice, including plan-00014's Phase 5 (the typed queries guide). That plan's Phase 5 note gets the line when this plan lands.
  - **Rejected:** a just recipe only (not enforced); a translation-status page that tolerates gaps (the switcher would 404).
- **P7. Records.** D73 in `architecture.md` records L1, L2, and P1 to P6 (D72 is taken by plan-00014). No K-row: the docsite language is not a library difference from Kysely. The release notes get one Unreleased line, "The docs are available in Indonesian".

## Open picks

```text
Unclear: O1, browser-language redirect. A wrong pick means Indonesian readers land on a language they did not choose, or the reverse.

1. `never`: every URL opens the language it names; readers switch by hand  [recommended: matches "default English", stable shared links]
2. `auto`: a browser set to Indonesian is sent to /id/ on first visit; the choice is then remembered
3. Other: reply with the design you want
```

```text
Unclear: O2, release notes in Indonesian. A wrong pick means a translation chore on every release, or an English page in the Indonesian nav.

1. A short Indonesian page that links to the English release notes  [recommended: release.yml keeps one source; no per-release translation]
2. Translate every release section into id/releases.md
3. Other: reply with the design you want
```

```text
Unclear: O3, coverage. A wrong pick means 404s from the language switcher, or a larger first change.

1. Every page in this plan  [recommended: the switcher never 404s and the parity check applies at once]
2. Landing page and Get Started first; the rest in a later plan, with the parity check off until then
3. Other: reply with the design you want
```

## Shape and enforcement points

| What | Where | The record |
| --- | --- | --- |
| The locale layout and theme text sources | `shape.md`, "docsite" row; `CONTRIBUTING.md`, the docsite section and "Adding a version" | `docs/0.x/<lang>/`, `i18n.json`, `theme/home-copy/`, `theme/localePath.ts` |
| The two-language sync rule and the term list | `AGENTS.md` ("Docsite sync"), `rules.md` ("Where a fact lives", "Release notes") | Both languages in the same change; code blocks identical |
| Paths | `release.yml`, `rules.md`, `shape.md`, `CONTRIBUTING.md` | `docsite/docs/0.x/en/releases.md` and the other moved paths |
| The decision | `architecture.md` | D73 |
| User-visible change | `docsite/docs/0.x/{en,id}/releases.md` Unreleased | One line |

## Execution rules

- **Branch and pull request.** This plan merges to `main` on its own pull request, at the owner's request. Execution runs later on `docs/docsite-i18n`, recreated from `main`, with one draft pull request. Each phase is one atomic commit with the message its heading names.
- **Execution waits for the owner's go-ahead,** which names the phases it covers and settles O1 to O3.
- **Order with plan-00014.** Phase 1 moves every page. If plan-00014 has not merged when Phase 1 starts, its Phase 5 rebases onto this layout and writes its guide in both languages; the executor of whichever lands second resolves the move.
- **Dependencies.** None added. `@rspress/core` stays at 2.2.0.
- **Validation before each commit.** `just docsite-build`, `rumdl check docsite/docs`, and, from Phase 4, `node docsite/scripts/check-locales.mjs`. Theme changes are checked at 390px, in both widths, and in light and dark.
- **Translation review.** The executor translates; the owner reviews the Indonesian text in the draft pull request before it merges.

## Phases

1. **English locale layout.**
   - **Lands.** `git mv docsite/docs/0.x/{index.md,_nav.json,releases.md,guide} docsite/docs/0.x/en/`; `lang` and `locales` with English only, plus `route.localeRedirect` per O1; the `contributing.mdx` import path; the `release.yml` path; the path mentions in `CONTRIBUTING.md`, `shape.md`, and `rules.md`.
   - **Validation.** Before the move, record `find docsite/doc_build -name '*.html' | sort` from a clean build; after it, the same list (no URL changed). `just docsite-build` has no dead link. `awk` from `release.yml` extracts a section from the new path.
   - _Commit: `docs: serve the docsite under an English locale`._
2. **Localized theme and the Indonesian landing page.**
   - **Lands.** `id` added to `locales`; `i18n.json`; `theme/home-copy/{en,id}.ts`; `theme/localePath.ts`; `Home.tsx`, `SiteFooter.tsx`, `WidthToggle.tsx`, and `ExecutionDiagram.tsx` read from them; `docs/0.x/id/index.md` and `id/_nav.json`.
   - **Validation.** The built `/kiseri/` page holds the same text as before Phase 2 (diff of the HTML text content). `/kiseri/id/` holds none of the English landing sentences (grep the built HTML for each string of `home-copy/en.ts`) and every internal link on it starts with `/kiseri/id/`. The 390px, width, and theme checks.
   - _Commit: `docs: translate the landing page and theme into Indonesian`._
3. **Indonesian guide pages.**
   - **Lands.** Every file of `en/guide/` and `en/releases.md` mirrored under `id/` per P4 and O2, `_meta.json` labels translated, and the Contributing note.
   - **Validation.** `diff <(cd docsite/docs/0.x/en && find . -type f | sort) <(cd docsite/docs/0.x/id && find . -type f | sort)` is empty. `just docsite-build` has no dead link. A search for `transaksi` on `/id/` returns Indonesian pages only.
   - _Commit: `docs: translate the guide into Indonesian`._
4. **Locale parity check in CI.**
   - **Lands.** `docsite/scripts/check-locales.mjs` and its step in `docsite.yml` (P6).
   - **Validation.** The script passes on the tree. It fails on three scratch edits, each undone: a deleted Indonesian page, a changed character in an Indonesian code block, and a key removed from `home-copy/id.ts`.
   - _Commit: `ci: check that the docsite locales match`._
5. **Human docs sync.**
   - **Lands.** `CONTRIBUTING.md` (writing in two languages, the term list, the parity script, "Adding a version" with the language folders); the Unreleased line in both release notes pages.
   - **Validation.** `rumdl check`; `just docsite-build`.
   - _Commit: `docs: explain how to edit the docsite in two languages`._
6. **Agent docs sync and ledger close.**
   - **Lands.** D73; `AGENTS.md` "Docsite sync"; `rules.md`; `shape.md` (the docsite row and `docsite.yml`); `index.md`; plan-00014's Phase 5 note if it is still open; the plan archived and a handover written.
   - **Validation.** `rg -n 'docs/0\.x/(guide|releases|index|_nav)' --glob '!**/archive/**'` finds no old path outside the archive.
   - _Commit: `docs: record the Indonesian docsite and close the plan`._
7. **Final validation.**
   - **Runs.** The matrix below, and PR CI green (`docsite.yml`, `ci-markdown.yml`). Then the pull request is marked ready.
   - _Commit: none if green._

## Test matrix

| What | How | Green |
| --- | --- | --- |
| Build | `just docsite-build` | No dead link, no warning about a missing locale |
| English URLs | the HTML file list before and after Phase 1 | Identical |
| Indonesian coverage | `node docsite/scripts/check-locales.mjs` | Same files, identical code blocks, same copy shape |
| Theme | `/kiseri/` and `/kiseri/id/` at 390px, compact and wide, light and dark | No English string on `/id/`; links stay in the language |
| Search | the search box on `/` and `/id/` | Results in the page's language only |
| Markdown | `rumdl check` | Clean |
| Rust | n/a | No crate changes; code blocks are unchanged copies of already-run snippets |
| E2E | n/a | No app to drive beyond the built site |

## Explicitly out of scope

- Translating the README, `PRODUCT.md`, `CONTRIBUTING.md`, rustdoc, or CLI output.
- A third language, or a translation workflow tool.
- Localized Open Graph images or a per-language `head`.
- Changing any page's content beyond the translation and the moved paths.
