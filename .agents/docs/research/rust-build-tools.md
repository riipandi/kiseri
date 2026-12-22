# Rust build tools: kache, forge, and blaze on this workspace

updated: 2026-12-23T03:24:29+07:00

Which tool should build this workspace, alone or combined: `kache` (used today), `forge`, or `blaze`. Decided 2026-12-23: kache stays, with its default settings, and the changes under "What was changed" are in the tree. Measured 2026-12-23 on this repository at `b5ac2a3`. Sources read: kache `bb80db9`, forge `e2971e3`, blaze `9e5d312`, kache-action `main` (all 2026-12-22 or 23). Installed versions tested: kache 2.4.0, then 2.5.1 (latest) for the second round, forge 0.2.3 (latest), blaze 0.20261202.1.

## Answer

1. **Keep kache as the only local tool, with its defaults, and build DuckDB's C++ without debug info.** That one Cargo profile line took kache's cold build from 321 s to 181 s, its second checkout from 16 s to 9 s, and its store from 19.2 GB to 10.2 GB. Plain cargo is still faster cold (151 s) and slower in a second checkout (149 s).
2. **Do not adopt blaze now.** The installed version cannot check this workspace, so kache + blaze has nothing to add either.
3. **Do not adopt forge now.** It beats cargo only when a target directory is empty and its store is full, and kache wins that case by more. Rebuilds after an edit are slower than cargo.
4. **CI had a larger problem than the choice of tool**: every job shared one cache key and the first to finish saved it, so most jobs restored a store that lacked their crates. Each job now has its own entry.

## What was changed

| Change | Where |
| --- | --- |
| `debug = false` for `libduckdb-sys` in the `dev` profile | `Cargo.toml` |
| A kache cache entry per job (`cache-key-prefix`), kache pinned to 2.5.1 | `.github/actions/setup-sdk-rust/action.yml` |
| The Rust 1.90 job compiles through kache | `.github/workflows/ci-rust.yml` |
| GitHub Actions cache limit raised from 10 GB to 40 GB (by the owner) | repository settings |

No kache setting changed. See "Second round" for why.

## What each tool is

| | kache | forge | blaze |
| --- | --- | --- | --- |
| Kind | Cache in front of rustc and the C/C++ compilers | CLI over the real Cargo: its own codegen backend (no LLVM) and a store | Its own compiler, build system, and test runner; no rustc, no Cargo |
| Drop-in for `cargo` | Yes, `cargo` itself still runs | Yes, for Cargo's commands | No: own commands and flags, and no Cargo fallback on failure |
| Hooks in through | `RUSTC_WRAPPER`, a `cargo` shim, `cc` shims | `RUSTC_WRAPPER` | Nothing in Cargo |
| Reuse unit | Crate, link output, build-script run, C/C++ object | Crate, C/C++ object | Item (function, type) |
| Rust version | Whatever the project pins | Plugins for 1.100.1, 1.99.1, nightly-2026-11-13 only | One pinned nightly, whatever the project pins |
| First commit on GitHub | 2026-02 | 2026-11 | 2026-10 |

This repository pins 1.100.0 (`rust-toolchain.toml`). `forge doctor` warns that `forge` builds with 1.100.1 instead, and `forge +1.100.0` falls back to LLVM. Adopting forge means moving the pin to 1.100.1 and then following forge's plugin releases.

## Which combinations work

| Combination | Result |
| --- | --- |
| kache + forge, Rust code | Not possible. Both need `RUSTC_WRAPPER`; forge replaces kache's and says so (`forge: replacing RUSTC_WRAPPER=kache for this build`, `crates/forge-tool/src/front.rs:8862`). |
| kache + forge, C/C++ only | Works: forge takes Rust, kache's `cc` shim takes C/C++. Two stores to manage. Measured below. |
| kache + blaze | Supported by kache behind `cache.blaze` (off by default), only for plain `cargo check` and `cargo run`; build, test, clippy, any option, and CI stay on Cargo. Routing to the standalone `blaze` came with kache 2.5.0; the installed 2.4.0 prints that `blaze-engine` is missing and uses Cargo (tested). From 2.5.0 a blaze failure is returned, not retried with Cargo (kache docs, not tested). |
| forge + blaze | None: two different compilers, no shared artifact. |

## First round: the tools as they were

**Method.** Apple M2 Pro, 10 cores, 16 GB, APFS, AC power. Rust 1.100.1 for all three Cargo-based runs. Every tool started from an empty store and ran alone, one after another, with `CARGO_BUILD_JOBS=6`. "Build" is `test --workspace --all-features --no-run --locked` (632 units, DuckDB's C++ included). "Second checkout" is a fresh clone at another path with the store filled by the first. An edit appends one public function. Cold and second-checkout times are single runs; edits are the median of three.

Why 6 jobs: with the default 10, the machine ran out of memory and the kache run was stopped (see "Memory").

| Scenario | cargo | kache, defaults | kache, lean | forge | forge, own C++ cache | forge + kache for C++ |
| --- | --- | --- | --- | --- | --- | --- |
| Cold build | 176 s | 321 s | 202 s | 177 s | 203 s | 184 s |
| Cold build, CPU | 956 s | 1553 s | 1008 s | 1002 s | 1142 s | 971 s |
| Second checkout | 173 s | **16 s** | 63 s | 150 s | 100 s | 75 s |
| Build, no change | 0.9 s | 0.8 s | | 0.9 s | | |
| Build after a core edit | **19.7 s** | 21.0 s | | 23.6 s | | |
| First core edit alone | 20.7 s | 38.6 s | | 25.0 s | | |
| `kiseri-sqlite` tests after an edit there (second edit) | 1.2 s | 2.0 s | | 1.3 s | | |
| `check` after a core edit | **3.3 s** | 3.9 s | | 5.6 s | | |
| First `check` after the build | 118 s | 66 s | | 51 s | | |

"Lean" is `KACHE_CACHE_EXECUTABLES=0` and `KACHE_BUILD_SCRIPT_OUT_DIR_MAX_SIZE=1GiB`. Its edit times were not measured; the settings touch what is stored, not the incremental path. Blank cells were not run.

| Disk and memory | cargo | kache, defaults | kache, lean | forge | forge, own C++ cache | forge + kache for C++ |
| --- | --- | --- | --- | --- | --- | --- |
| New disk use, cold build | 13.1 GB | 20.5 GB | 14.5 GB | 12.4 GB | 12.1 GB | 13.8 GB |
| New disk use, second checkout | 13.1 GB | **1.5 GB** | 7.9 GB | 11.0 GB | 9.1 GB | 9.0 GB |
| Store size at the end | none | 19.2 GB | 7.2 GB | 2.2 GB + 0.6 GB `ccache` | 1.5 GB + 1.5 GB C++ | 4.8 GB + 1.7 GB |
| Largest single process | 3.5 GB | 6.5 GB | 3.5 GB | 3.5 GB | 3.5 GB | 3.5 GB |
| Peak swap in use (about 2 GB before) | 1.8 GB | 6.0 GB | 2.1 GB | 2.6 GB | 2.4 GB | 2.4 GB |

New disk use is the drop in free space, so blocks shared through APFS clones count once. Store sizes are not like for like: the "kache, defaults" and "forge" stores also hold the edits and the `check` run, the others only the two builds. The two kache setups use about the same disk for two checkouts together (22.0 GB and 22.4 GB, cargo 26.2 GB); each further checkout favors the defaults.

### Why kache's cold build was slow here

- It stored what is expensive to store: `build_script_run` for DuckDB was 3.2 GiB and was stored for more than one feature set, and each test binary that links DuckDB is several hundred MB.
- The 3.2 GiB was debug info. `debug = "line-tables-only"` in the `dev` profile makes Cargo set `DEBUG=true` for build scripts, and `cc` then compiles DuckDB's C++ with `-g`.
- At critical memory pressure its scheduler drops to one compile at a time (`docs/how-it-works/limits.mdx`). The waits recorded in the 10-job battery run name "pressure critical".
- The two lean settings kept those outputs out of the store, and swap stayed near its starting level. They were tested together, so their separate shares are unknown.

### Memory

Two runs used Cargo's default of 10 jobs. On battery, kache took 654 s cold against cargo's 165 s. On AC, cargo took 142 s, and the kache build had not finished after about 21 minutes when it was stopped because the machine was out of memory. The battery numbers for forge (313 s cold) are not comparable: on battery forge limits itself to half the performance cores.

### Default budget

kache's default limit is 5% of the disk, 23 GiB here. Two builds, a few edits, and a `check` of this workspace fill 19.2 GB, so one more feature set or a second project evicts entries. Before this test, `kache stats` showed 438.8 GiB pruned automatically since 2026-11-27 and a 53.7% hit rate over 24 hours.

### Second round: DuckDB's C++ without debug info

Same machine and method, kache 2.5.1, with `[profile.dev.package.libduckdb-sys] debug = false`. "No executables" adds `KACHE_CACHE_EXECUTABLES=0`.

| | cargo | kache, defaults | kache, no executables | kache, defaults, 10 jobs |
| --- | --- | --- | --- | --- |
| Cold build | **151 s** | 181 s | 173 s | 162 s |
| Second checkout | 149 s | 8.9 s | 24.8 s | **8.1 s** |
| Build after a core edit | | 23.3 s | 20.8 s | |
| First core edit alone | | 35.9 s | 29.2 s | |
| `check` after a core edit | | 3.9 s | 4.1 s | |
| New disk use, cold build | 8.8 GB | 10.6 GB | 8.8 GB | 10.7 GB |
| New disk use, second checkout | 8.8 GB | **0.2 GB** | 4.2 GB | 0.2 GB |
| Store size at the end | none | 10.2 GB | 3.9 GB | 9.5 GB (no edits) |
| Largest single process | 2.3 GB | 2.3 GB | 2.3 GB | 2.3 GB |
| Peak swap in use | 1.8 GB | 1.9 GB | 1.8 GB | 1.8 GB |

- The debug info was the cause of the memory trouble too: the 10-job build that ran out of memory in the first round finished in 162 s with no growth in swap.
- kache's defaults cost 30 s on a cold build against cargo (6 jobs) and save 140 s on each later checkout, so they pay off at the first one.
- Leaving executables out saves 8 s cold and about 2.5 s per core edit, and costs 16 s and 4 GB per later checkout. Set `KACHE_CACHE_EXECUTABLES=0` in your own environment if you rarely open a second checkout.
- A project `.kache.toml` would not work for such settings: crates from the registry compile outside the repository and never read it, and it replaces the user's config file instead of merging with it.

### blaze

| Command (`--allow-unsafe`) | Result |
| --- | --- |
| `blaze check -p kiseri`, cold | Exit 1 after 425 s; 2758 items not checked. The build script of `cpufeatures` 0.3.2 asks rustc for `--print target-features`, which this version does not answer. |
| `blaze check -p kiseri-sqlite`, `blaze test -p kiseri --lib` | Same failure |
| `blaze check` on the workspace | Crash, exit 125, after 648 s: `u128::rotate_left` is not compiled (blaze #3757, open) |

`cpufeatures` comes through `sha2`, a direct dependency of `kiseri`, so every crate that uses `kiseri` is blocked. The source on `main` answers `target-features`. No newer release is known to run here: 0.20261203.1 is reported to crash at start on M3 and M4 (blaze #4503, #3378; not tried on this M2), and 0.20261208.0 has no macOS archive.

To see its potential, the core crate was cut down (`sha2` 0.10, no dev-dependencies or integration tests):

| Core crate only | cargo | blaze |
| --- | --- | --- |
| `check`, cold | 4.5 s | 58 s |
| `check` after an edit | 0.4 s | 1.2 s |
| Library tests, cold | 3.8 s | 33.5 s |
| Library tests after an edit | 1.2 s | 10.9 s |

blaze still exited non-zero: it could not finish some borrow checks, and one unit test crashed that passes under Cargo. Its published gains (19 to 83 times) come from other projects on 16-core Linux ARM64. Its home directory grew to about 6 GB, 4.3 GB of it toolchain.

### forge

- The workspace compiled, and the test run passed with as many `ok` result lines as cargo's (134). No Rust unit is known to be miscompiled here.
- In a second checkout, 488 units came from the store and 144 were compiled again.
- With `ccache` on `PATH` forge uses it, and DuckDB's C++ was mostly compiled again at the new path. `FORGE_NATIVE_CACHE=1` reused all 628 objects.
- `cargo` and `forge` must not share a `target/`: each rebuilds what the other made (forge #1202).
- Its strength, optimized builds, was not measured; the `dist` profile is where it could still matter.

## Trade-offs

| Setup | For | Against |
| --- | --- | --- |
| **kache, defaults, no DuckDB debug info** (chosen) | Fastest second checkout and smallest extra disk; the project's compiler and pin; already in CI; memory use like cargo's | Cold build 20% slower than cargo; a 10 GB store; no line numbers inside DuckDB's C++ in a debugger |
| kache, no executables | Smallest kache store, slightly faster edits | Second checkout 2.8 times slower than with defaults, and it takes 4.2 GB |
| Plain cargo (`KACHE=false`) | Fastest cold and incremental; nothing to maintain | Every new checkout costs the full build and 9 GB |
| forge | Small store; first `check` after a build is fastest | Slower edits, pin moved to forge's schedule, a compiler backend six weeks old, own `target/` |
| forge + kache for C++ | Best second checkout of the forge setups | Still slower than kache alone, with two tools and two stores |
| blaze, kache + blaze | Item-level reuse, promising on other projects | Does not work on this workspace |

## GitHub Actions

The state before the change, read from CI runs 51094689823, 51102628223 (`main`), and 51097359409 (pull request), all 2026-12-22, on kache 2.5.1.

| Finding | Evidence |
| --- | --- |
| One cache key for all 17 kache jobs | kache-action builds the key from prefix, version, platform, and `Cargo.lock` (`src/utils.js`, `buildCacheKey`); the job name is not in it. The setup action sets no `cache-key-prefix`. |
| The first job to finish saves, the rest are refused | "Unable to reserve cache with key …" in the other jobs. libSQL won in run 51094689823 and Turso sync in 51102628223, two of the smallest jobs. |
| Jobs restore a store without their crates | Hit rate by count: libSQL 7%, Turso 12%, Postgres, MySQL, MariaDB, and SQL Server 28 to 31%, the gate 39%. `turso_core` (20 s to 1 minute) is compiled again in every kache job that needs it. |
| Setup can cost more than it saves | libSQL: 64 s of setup (toolchain included) for 190 ms of avoided compile work. |
| DuckDB's build script runs again in many jobs | About 3 minutes in the gate and in Postgres 17, with an output of 4.9 GiB: the database jobs also build the CLI with every engine. |
| Over the storage quota | 11.2 GB in use against GitHub's default 10 GB; each kache entry is 1.3 to 1.7 GB, so older entries get evicted. |
| The Rust 1.90 job has no kache | 864 s and 640 s. |

Successful runs take a median of 15 minutes (28 runs, 4 to 25).

| Option for CI | For | Against |
| --- | --- | --- |
| **A `cache-key-prefix` per job** (chosen) | One input, no new service; keeps C/C++ objects | 1.3 to 1.7 GB per entry when measured, so about 20 GB for the 12 or so entries: needs the 40 GB limit |
| S3 or R2 store for kache | Already wired in `setup-sdk-rust`; stored per entry, so jobs add to each other; no quota | kache does not upload C/C++ objects (kache-action README), so every job would compile DuckDB again; a bucket, two secrets, some cost; pull requests from forks get no secrets |
| One job that saves for all | Fits the quota | That job must build everything, and only the next run benefits |
| forge in CI | Its docs have a recipe | Same key and quota problem; Linux x86-64 not measured here; the gate uses `cargo nextest`, which forge 0.2.2 was reported to bypass (forge #1481) |
| blaze in CI | It has an action | The releases checked carry no x86-64 Linux archive (blaze #3407), which is what `ubuntu-latest` needs |

## Next

1. After two runs on `main`, read the hit rates in the job summaries and the size of the cache (`gh cache list`). A job whose restore costs more than it saves (libSQL is the candidate) can drop kache.
2. Raise the pinned kache version by hand in the setup action; each raise starts every job from an empty store once.
3. Look again at forge when it is measured on the `dist` profile or its edits beat cargo's, and at blaze when a macOS release passes `blaze check` on this workspace.

## Not checked

- cargo's edit times in the second round; the first round has them.
- Any of the three on Linux by hand; the effect of the per-job entries shows only once `main` has saved them.
- Release and `dist` builds, and run-time speed of code forge compiles.
- `FORGE_TURBO`, whose features forge calls previews.
