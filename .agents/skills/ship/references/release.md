# Release

The kiseri release. A release is a release notes section, a version bump, and a tag; the tag runs `.github/workflows/release.yml`, which builds the `kiseri` archives, publishes the GitHub Release, pushes `Formula/kiseri.rb` to `riipandi/homebrew-tap`, and runs `cargo publish --workspace`. All crates share one version (`version.workspace = true` in each member, set once in the root `Cargo.toml`), so a release bumps them together.

## Version

The version lives in the root `Cargo.toml` (`[workspace.package] version`), the path dependencies in `[workspace.dependencies]`, the release notes page (`docsite/docs/0.x/en/releases.md`), and the tags (`git tag`, `vX.Y.Z`). The bump comes from `## Unreleased` on that page:

| `## Unreleased` holds | Bump | Example |
| --- | --- | --- |
| Any entry that starts with Add, Change, or Remove | minor | 0.2.0 → 0.3.0 |
| Only entries that start with Fix | patch | 0.3.0 → 0.3.1 |
| A breaking change after 1.0 | major | 1.4.2 → 2.0.0 |

Before 1.0 Kiseri keeps no backward compatibility: a breaking change needs no deprecation release, is a minor bump, and is marked `Breaking:` at the start of its entry. The owner's `patch`, `minor`, or `major` wins, but a `patch` over a `Breaking:` entry is a question to ask first. The tag is `vX.Y.Z`.

## No release when

- No commit since the last tag touches a path a crate user receives (anything outside `.agents/`, `.claude/`, `.github/`, `AGENTS.md`, and the scoped `AGENTS.md` files).
- The tag `vX.Y.Z` already exists (`git ls-remote --tags origin vX.Y.Z`): the work is already released; report it.
- The owner said `no-release`.

Say which reason applied.

## Steps

1. **Branch.** From the updated default branch: `git switch -c release/vX.Y.Z`.
2. **Version.** Set `[workspace.package] version = "X.Y.Z"` and the `version = "X.Y.Z"` of every `kiseri*` path dependency in `[workspace.dependencies]`, and of the `kiseri-sqlite` dependency that `kiseri-turso` and `kiseri-libsql` declare themselves (it turns off the default features the workspace entry keeps on; `git grep -n 'version = "<previous>"' -- '*Cargo.toml'` finds any other), then `cargo check --workspace` so `Cargo.lock` follows. The release workflow fails when the tag and this version differ.
3. **Release notes.** On the page above, under `## Unreleased`, insert `## vX.Y.Z` (the date from `date +"%b %-d, %Y"`) followed by the date in italics (`_Dec 20, 2026_`), write the release's summary and `Highlights`, and move the area groups under it; leave `## Unreleased` empty above. The format is the "Release notes" rule in `.agents/docs/rules.md`. The `release.yml` job reads the section that starts with `## vX.Y.Z` as the first GitHub Release body (step 10 rewrites it), so it must read on its own, and a missing section fails the tag run. After a new major docs version, the page and the path in `release.yml` live in the new default version's folder.
4. **Doc comments.** `git grep -n "Since vX.Y.Z"` lists what this release first ships; a feature item without the line gets it now, and a line naming a version that this release skipped is corrected.
5. **Wording.** `rg -n -i "unreleased|0\.0\.0|until v0\.1\.0" docsite/docs README.md crates/*/README.md docsite/theme` returns only the `## Unreleased` heading and planned-driver pages; a page that still calls the released version unreleased, or shows an old version, is fixed in this commit.
6. **Gate and commit.** `just verify` and `cargo publish --workspace --dry-run` (or `cargo package --workspace`), then commit `Cargo.toml`, `Cargo.lock`, `docsite/docs/0.x/en/releases.md` (and any `Since` fixes) as `chore(release): X.Y.Z` with the trailer.
7. **PR and merge.** Push, open `chore(release): X.Y.Z` with a one-line body naming the PRs it releases, wait for CI, read the job summaries of `Public API changes` and `Public API changes (DuckDB)` (they never block, so they stay green) and give every breaking item they name a `Breaking:` entry in the release notes, then merge with `--merge --delete-branch` (SKILL.md steps 5 to 8).
8. **Tag.** Ask the owner before pushing the tag: it publishes to crates.io, and a published version cannot be deleted, only yanked. Then `git switch <default> && git pull --ff-only`, confirm the release notes page has `## vX.Y.Z`, and `git tag vX.Y.Z && git push origin vX.Y.Z`. Never delete or move a pushed tag without asking the owner.
9. **Watch the release workflow.** `gh run watch` on the `Release` run the tag started. A tag also starts the `Release - Docker image` run (`docker.yml`), independent of this one: watch it the same way. A failed job is read with `gh run view <run> --log-failed` and reported; never re-tag to retry. The first job fails with "is not set" when `HOMEBREW_TAP_TOKEN` or `CARGO_REGISTRY_TOKEN` is empty, before anything is built or released: list the missing secret under Owner check; once the owner has set it, the failed run is re-run (`gh run rerun <run>`) and the tag stays.
10. **Rewrite the release body.** Write the body in the format of `references/github-release.md` from the `## vX.Y.Z` section and GitHub's generated PR list, save it under the session scratchpad, and `gh release edit vX.Y.Z --notes-file <file>`. The title is the tag, `vX.Y.Z`: every crate shares one version and one tag, so one release covers them all.
11. **Check every channel.**
    - GitHub: `gh release view vX.Y.Z` shows the rewritten body, and `gh release view vX.Y.Z --json assets` lists `kiseri-X.Y.Z-<target>.tar.gz` and its `.sha256` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, plus `kiseri.rb`; the release is marked Latest.
    - Homebrew: `gh api repos/riipandi/homebrew-tap/commits -q '.[0].commit.message'` is `kiseri X.Y.Z`; `brew update && brew info riipandi/tap/kiseri` shows `stable X.Y.Z`.
    - crates.io: `cargo search kiseri` lists `X.Y.Z` for each crate; `cargo binstall --dry-run kiseri-cli` resolves the archive for this machine.
    - GHCR: `gh run list --workflow docker.yml --limit 1` is green, and `docker buildx imagetools inspect ghcr.io/riipandi/kiseri:X.Y.Z` lists `linux/amd64` and `linux/arm64`; the tags `X.Y.Z` and `X.Y` exist (no `v`), and `latest` points at this release only when it is the highest. The package starts private: after the first image, the owner makes it public in the package settings (Owner check).
    - Backfill an older tag that has no image: `gh workflow run docker.yml --ref main -f tag=vX.Y.Z`. It builds that tag's Dockerfile, and `latest` stays with the highest release.
