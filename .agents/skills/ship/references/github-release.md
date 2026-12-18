# GitHub Release body

The body of every GitHub Release follows this format. The release workflow publishes the release with the `## vX.Y.Z` section of `docsite/docs/0.x/en/releases.md`; once its run is green, rewrite the body in this format with `gh release edit vX.Y.Z --notes-file <file>`. The docsite page keeps its own format.

The title is the tag, `vX.Y.Z`, with no product name. All crates share one version and one tag, so one release covers every crate, and the bold area prefix says which crate a line is about.

## Format

````markdown
Release Date: <Mon D, YYYY>

## Summary

<Two or three sentences: the most important change, and who should upgrade.>

## Release Notes

### <Kind>

- **[<Area>]** <One line a user can act on, in the pattern of its kind.>

### Breakings

- **[<Area>]** <What breaks, and what to write instead.>

  ```rust
  // before
  // after
  ```

## Compatibility

- <A changed minimum Rust version, database version, feature flag, or binary target.>

## Known Issues

- <A limit to know before using this release, and the way around it if there is one.>

## New Contributors

- @<username> made their first contribution in #<PR>

<details>
<summary>What's Changed (<n>)</summary>

- <PR title> by @<username> in #<PR>

</details>

Full Changelog: [vA.B.C...vX.Y.Z](https://github.com/riipandi/kiseri/compare/vA.B.C...vX.Y.Z)
````

Every section and heading except Release Date, Summary, What's Changed, and Full Changelog appears only when it has content.

## Release Notes

The entries come from the release notes page's `## vX.Y.Z` section, grouped by kind of change. Each `###` heading is a kind, in this order: `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`. Each item starts with its area in bold brackets, so a reader scans by area: `**[General]**`, `**[Query builder]**`, `**[Schema and migrations]**`, `**[Running queries]**`, `**[CLI]**`, `**[SQLite]**`, `**[Postgres]**`, and the like, taken from the page's area groups; within a kind, keep the page's area order.

The heading already says the kind, so an item never opens with `Add`, `Change`, or `Fix`. It names what the user gets, with the API item as the subject where there is one, in the pattern of its kind:

| Kind | Pattern | Example |
| --- | --- | --- |
| Added | What `X` does, and the limit that matters | **[Postgres]** `PostgresDriver` runs on Postgres 17 or newer, with a bounded pool, a statement cache, and optional TLS. |
| Changed | The old behavior, then the new one | **[CLI]** `migration:create` numbers files with eight digits (`00000001_…`) instead of six; older names still load. |
| Deprecated | What, its replacement, and the release that removes it | **[Query builder]** `where_` is deprecated in favor of `and_where` and goes away in v0.3.0. |
| Removed | What is gone, and its replacement | **[Postgres]** `PostgresDriver::from_pool` is gone; use `PostgresDriver::builder(url)`. |
| Fixed | The symptom a user saw, which no longer happens | **[SQLite]** A cancelled query no longer leaves a thread waking every 5 ms. |
| Security | The impact, the affected versions, and what to do | **[CLI]** Error output masks the password of a connection string; upgrade if you log CLI errors. |

Merge the page's entries into a few lines per area and leave the full detail to the page. Link a docsite page where it helps, with an absolute `https://riipandi.github.io/kiseri/` URL. No PR links in this part, and no internal work (refactors, CI, agent docs): that stays in What's Changed.

## Other sections

- Release Date is the date in the page's `## vX.Y.Z` section, spelled the same way (`Dec 18, 2026`).
- Summary says what matters most in this release and who should upgrade. The page's summary paragraph is the starting point.
- Breakings lists only changes that break code written against an earlier published release (entries marked `Breaking:` on the page). Each item has its area prefix and a before and after snippet. A first release has none.
- Compatibility lists the minimum Rust version, the minimum database versions, new or renamed feature flags, and the binary targets, whenever one of them changed, and all of them in a first release.
- Known Issues lists limits a user should know before adopting the release (a pre-release dependency, a missing platform, a behavior that differs from the other drivers), each with its workaround if there is one.
- New Contributors lists people whose first merged PR is in this release.
- What's Changed lists every merged PR in the range, in merge order, one line each: its title, `by @<author>`, `in #<number>`. `<n>` is the line count. Take the list from `gh api repos/riipandi/kiseri/releases/generate-notes -f tag_name=vX.Y.Z -f previous_tag_name=vA.B.C -q .body` and rewrite each `* title by @user in https://github.com/riipandi/kiseri/pull/N` as `- title by @user in #N`; the same call lists the new contributors.
- Full Changelog compares with the previous tag. For the first tag, link `https://github.com/riipandi/kiseri/commits/vX.Y.Z` as `Full Changelog: vX.Y.Z`.

Write the Summary, Release Notes, Compatibility, and Known Issues with the `clarity` skill: short and plain, one fact per line, no marketing words, no dashes as connectors, and no bold beyond the area prefix. Check every name and number against the tree. Check the result with `gh release view vX.Y.Z` before calling the release done.

## Example

````markdown
Release Date: Jan 20, 2027

## Summary

Kiseri now runs on embedded Turso databases. Upgrade if you want Turso, or if you build the Postgres driver on a custom runtime, whose `connect_tcp` signature changed.

## Release Notes

### Added

- **[Turso]** `TursoDriver` runs Kiseri queries on an embedded Turso database, in a file or in memory ([Turso](https://riipandi.github.io/kiseri/guide/drivers/official/turso)).

### Fixed

- **[SQLite]** A cancelled query no longer leaves a thread waking every 5 ms.

### Breakings

- **[Postgres]** `Runtime::connect_tcp` takes a third argument, the keepalive settings of the connection string.

  ```rust
  // before
  fn connect_tcp(&self, host: &str, port: u16) -> ...
  // after
  fn connect_tcp(&self, host: &str, port: u16, options: TcpOptions) -> ...
  ```

## Compatibility

- The minimum Rust version is 1.90 (was 1.89).

## Known Issues

- **[Turso]** The driver pins `turso` 0.9.0-pre.10, a pre-release of the engine.

<details>
<summary>What's Changed (2)</summary>

- feat(turso): run Kiseri queries on an embedded Turso database by @riipandi in #64
- fix(sqlite): end the cancel threads with the worker by @riipandi in #65

</details>

Full Changelog: [v0.1.0...v0.2.0](https://github.com/riipandi/kiseri/compare/v0.1.0...v0.2.0)
````

The example is illustrative: its PR numbers, signatures, and dates are not real.
