# Release

The kiseri release. A release is a changelog section, a version bump, and a tag; the tag runs `.github/workflows/release.yml`, which builds the `kiseri` archives, publishes the GitHub Release, pushes `Formula/kiseri.rb` to `riipandi/homebrew-tap`, and runs `cargo publish --workspace`. All crates share one version (`version.workspace = true` in each member, set once in the root `Cargo.toml`), so a release bumps them together.

## Version

The version lives in the root `Cargo.toml` (`[workspace.package] version`), the path dependencies in `[workspace.dependencies]`, `CHANGELOG.md`, and the tags (`git tag`, `vX.Y.Z`). The bump comes from `## [Unreleased]`:

| `[Unreleased]` holds | Bump | Example |
| --- | --- | --- |
| Any `### Added`, `### Changed`, `### Removed`, or `### Deprecated` entry | minor | 0.2.0 → 0.3.0 |
| Only `### Fixed` or `### Security` | patch | 0.3.0 → 0.3.1 |
| A breaking change after 1.0 | major | 1.4.2 → 2.0.0 |

Before 1.0 a breaking change is a minor bump, marked `**Breaking (<crate>)**:` at the start of its entry. The owner's `patch`, `minor`, or `major` wins. The tag is `vX.Y.Z`.

## No release when

- No commit since the last tag touches a path a crate user receives (anything outside `.agents/`, `.claude/`, `.github/`, `AGENTS.md`, and the scoped `AGENTS.md` files).
- The tag `vX.Y.Z` already exists (`git ls-remote --tags origin vX.Y.Z`): the work is already released; report it.
- The owner said `no-release`.

Say which reason applied.

## Steps

1. **Branch.** From the updated default branch: `git switch -c release/vX.Y.Z`.
2. **Version.** Set `[workspace.package] version = "X.Y.Z"` and the `version = "X.Y.Z"` of every `kiseri*` path dependency in `[workspace.dependencies]`, then `cargo check --workspace` so `Cargo.lock` follows. The release workflow fails when the tag and this version differ.
3. **Changelog.** Under `## [Unreleased]`, insert `## [X.Y.Z] - YYYY-MM-DD` (today, from `date +%F`) with a one-sentence lead that names the release's main changes, and move the entries under it; leave `## [Unreleased]` empty above. At the bottom: `[Unreleased]: https://github.com/riipandi/kiseri/compare/vX.Y.Z...HEAD` and a new `[X.Y.Z]: https://github.com/riipandi/kiseri/compare/v<previous>...vX.Y.Z` line. The section becomes the release notes, so it must read on its own.
4. **Doc comments.** `git grep -n "Since vX.Y.Z"` lists what this release first ships; a feature item without the line gets it now, and a line naming a version that this release skipped is corrected.
5. **Gate and commit.** `just verify` and `cargo publish --workspace --dry-run` (or `cargo package --workspace`), then commit `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md` (and any `Since` fixes) as `chore(release): X.Y.Z` with the trailer.
6. **PR and merge.** Push, open `chore(release): X.Y.Z` with a one-line body naming the PRs it releases, wait for CI, merge with `--merge --delete-branch` (SKILL.md steps 5 to 8).
7. **Tag.** Ask the owner before pushing the tag: it publishes to crates.io, and a published version cannot be deleted, only yanked. Then `git switch <default> && git pull --ff-only`, confirm `CHANGELOG.md` has `## [X.Y.Z]`, and `git tag vX.Y.Z && git push origin vX.Y.Z`. Never delete or move a pushed tag without asking the owner.
8. **Watch the release workflow.** `gh run watch` on the `Release` run the tag started. A failed job is read with `gh run view <run> --log-failed` and reported; never re-tag to retry. A job that logs "is not set" (`HOMEBREW_TAP_TOKEN`, `CARGO_REGISTRY_TOKEN`) skipped its channel: list the missing secret under Owner check.
9. **Check every channel.**
    - GitHub: `gh release view vX.Y.Z --json assets` lists `kiseri-X.Y.Z-<target>.tar.gz` and its `.sha256` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, plus `kiseri.rb`; the release is marked Latest.
    - Homebrew: `gh api repos/riipandi/homebrew-tap/commits -q '.[0].commit.message'` is `kiseri X.Y.Z`; `brew update && brew info riipandi/tap/kiseri` shows `stable X.Y.Z`.
    - crates.io: `cargo search kiseri` lists `X.Y.Z` for each crate; `cargo binstall --dry-run kiseri-cli` resolves the archive for this machine.
