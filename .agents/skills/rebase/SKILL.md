---
name: rebase
description: >-
    Fetch origin and rebase the current branch onto the latest default branch (origin/HEAD), keeping every uncommitted
    change (staged, unstaged, and untracked) in place, without git stash. Handles a shallow clone that
    floods add/add conflicts by aborting, unshallowing, and rebasing again. Use when the owner says rebase, "sync with
    main", "update the branch", or /rebase. Stops before rewriting a branch that is already pushed.
---

# Rebase

Bring the current branch up to date with the default branch by rebasing, and leave the working tree exactly as it was. `AGENTS.md` and `.agents/docs/` win over this skill.

## House rules

- **No stash, no temporary commit.** The rebase runs in a temporary worktree, so uncommitted work never moves: it stays in the main checkout, staged and unstaged as it was.
- **No force.** `.claude/settings.json` denies `git push --force` and `--force-with-lease`, so a branch that is already on origin is not rebased without the owner's word (step 2).
- **No resets.** `git reset`, `git checkout .`, and `git clean` are not needed here; the owner's settings may deny them.

## 1. Where things stand

1. **The default branch.** Run `git symbolic-ref --short refs/remotes/origin/HEAD` (`origin/main` here). If it is unset, run `git remote set-head origin --auto` first.
2. **Stop on these states:**
   - a detached `HEAD`;
   - a rebase, merge, or cherry-pick already in progress (`.git/rebase-merge`, `.git/rebase-apply`, `.git/MERGE_HEAD`, or `.git/CHERRY_PICK_HEAD` in `git rev-parse --git-dir`);
   - the default branch itself. Rebasing `main` onto `origin/main` is a pull: use `git pull --ff-only`, and if it does not fast-forward, stop and ask.
3. **Fetch.** Run `git fetch origin`. If `git merge-base --is-ancestor origin/<default> HEAD` holds, the branch is already current: say so and stop.

## 2. Already pushed?

Run `git ls-remote --heads origin <branch>`. If the branch is on origin and its commits are not all in the default branch, a rebase rewrites published commits. Its next push would need a force push, which this project denies. Stop and ask:

```text
Unclear: <branch> is already on origin; rebasing rewrites its pushed commits, and pushing them needs a force push, which this project denies.

1. Merge origin/<default> into <branch> instead (no rewrite, a normal push) [recommended]
2. Rebase onto a new branch name (<branch>-2), push that, and close the old PR
3. Other: reply with what you want
```

If the owner already said to rebase this branch in the thread and knows about the push, go on: the rebased branch is pushed later under a new name, or the owner pushes it.

## 3. Rebase in a temporary worktree

Record `git status --short` and `old=$(git rev-parse HEAD)`, then rebase a detached copy of the branch. Shell variables do not outlive one command, so note the values of `old`, `dir`, and `new` and write them out in later commands:

```sh
dir=$(mktemp -d)/rebase
git worktree add --detach "$dir" HEAD
git -C "$dir" rebase origin/<default>
```

- **Conflicts.** Resolve them in the worktree as `.agents/skills/ship/references/conflicts.md` says: keep both sides of a mechanical conflict (changelog entries, table rows, lists); stop and ask for a conflict in behavior. After each resolution: `git -C "$dir" add <file>`, check that `git -C "$dir" status --short` shows no `UU`, then `GIT_EDITOR=true git -C "$dir" rebase --continue`.

- **An add/add flood.** Many `AA` conflicts in files this branch never changed (check against `git diff --name-only $(git merge-base HEAD origin/<default>)..HEAD`) usually mean a shallow clone with no common history. If `git rev-parse --is-shallow-repository` prints `true`:

  ```sh
  git -C "$dir" rebase --abort
  git fetch --quiet --unshallow origin HEAD
  git -C "$dir" rebase origin/<default>
  ```

  If the clone is not shallow, abort and stop: the flood has another cause, and the owner decides.

- **Giving up.** `git -C "$dir" rebase --abort`, then `git worktree remove "$dir"`. The branch and the uncommitted work were never touched.

## 4. Move the branch

```sh
new=$(git -C "$dir" rev-parse HEAD)
git switch -C <branch> "$new"
git worktree remove "$dir"
```

`git switch` carries the uncommitted changes over, or refuses and changes nothing when one of those files also changed in the rebase. If it refuses, keep the worktree, name the files it lists, and ask the owner to commit them first; do not work around it.

## 5. Check

- `git log --oneline origin/<default>..HEAD` shows the branch's own commits on top, and `git status --short` matches the one from step 3. The old tip stays reachable as `$old`.
- Run the gates the changed areas need (`just verify`, plus the database suites in `.agents/docs/shape.md` for a driver or migrator change) if any conflict was resolved, or if code changed on the default branch since the branch's old base. A docs-only update needs no run.
- Do not push. Pushing is the owner's call, or the `ship` skill's.

## Report

Report these:

- the default branch and the new base commit;
- the commits replayed;
- each conflict and how it was resolved;
- whether the clone was unshallowed;
- the uncommitted work carried over, or the files that blocked it;
- the gate result.

If the branch is on origin, say that pushing it needs the owner's choice from step 2.
