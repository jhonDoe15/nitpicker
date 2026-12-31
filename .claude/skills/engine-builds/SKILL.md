---
name: engine-builds
description: Use when starting any ticket in this repository that needs the nitpicker engine (`nitpicker-engine`), and before building, copying or running that binary. Picks the cheapest build the ticket allows - none, the unoptimized (debug) one to save build time, or the optimized one when speed or resources matter. Not for release binaries, which the release skill covers.
---

# Choosing an engine build

Compiling the optimized engine is slow and takes every core. Most tickets are about what the engine
finds, not how fast, and the unoptimized build finds the same things. Use it for those, and pay for the
optimized build only where a step needs it.

## Choose when the ticket starts

Take the first row that fits:

| The ticket                                                                                    | Build                                      |
| --------------------------------------------------------------------------------------------- | ------------------------------------------ |
| Doesn't run the engine: docs, workflows, issue text, code whose tests don't use it            | none                                       |
| Is about time, CPU or memory: speed work, benchmarks, profiles, timeouts, rule-proof timings  | optimized from the start                   |
| Everything else: a new or fixed rule, a false positive, parity, a crash, messages, a refactor | unoptimized, then optimized if step 4 asks |

## Work on the unoptimized build

1. Reuse before you build. `engine/target/debug/nitpicker-engine`, here or in another worktree, will do
   when the engine sources it was built from are the same as yours. Copy it only into `engine/target/debug/`.
2. Otherwise run `cargo build --locked` in `engine/`. Rebuild the same way after each engine edit.
3. Iterate on the smallest input that shows the behaviour:
   - Rust tests: `cargo test --locked <name>` in `engine/`, without `--release`.
   - nitpicker on a small project or a few files:
     `NITPICKER_ENGINE=<absolute path to the debug binary> node core/cli.mts --analyzer <name> ...`.
     Set the variable for that command only; don't export it.
4. Build the optimized engine once, when the change is otherwise finished, if a remaining step is:
   - a test that looks for the engine only in `engine/target/release/`, or a whole test suite;
   - `npm run check`, `npm run check:coverage` or the self-gate;
   - a run on a whole repository, or anything that reports a time, CPU or memory number.

   If none remains, finish without it.

Switch to the optimized build early when a step on the unoptimized one hits a timeout, or its runs have
cost more than the build would. A timeout there says nothing about the code. A stack overflow only
there can come from the larger debug stack frames: repeat it on the optimized build before you call it a bug.

## Get the optimized engine

Try a download first. The `typescript` workflow uploads the engine it built for each `integration` push
it ran on and keeps it for one day. A download takes seconds where a build takes many minutes.

1. Take the newest commit that has the same engine sources as yours: `git merge-base HEAD origin/integration`
   when your branch and working tree change nothing under `engine/`, `shared/library-behaviours/` or
   `languages/java/gradle/`.
2. On Linux x64, find that commit's run and download it into a new, empty folder:

   ```sh
   gh run list --workflow typescript.yml --commit <sha> --json databaseId --jq '.[].databaseId'
   gh run download <run id> --name typescript-engine --dir <new folder>
   ```

3. Check it as described below, make it executable and copy it to `engine/target/release/`.

Build it when your change touches the engine, the platform differs, or no run has the artifact. In
`engine/`, with the settings CI uses:

```sh
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release --locked
```

nitpicker and the tests look for it in `engine/target/release/` by default.

## Compare before and after a speed change

This is the optimized build for before and after comparisons. To tell whether a change helped, use an incremental optimized build. In `engine/`:

```sh
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_INCREMENTAL=true \
  cargo build --release --locked --config 'profile.release.package.nitpicker-engine.codegen-units=256'
```

| Build, on 4 cores                        | First build  | After a one-line edit |
| ---------------------------------------- | ------------ | --------------------- |
| The command above                        | 14 min       | 2.5 min               |
| The same without incremental compilation | 13.5 min     | about 10 min          |
| `--profile dist`                         | 12 to 17 min | about 12 min          |

Build both sides with it, run the affected engine command alone (`taskset -c 0` steadies CPU time) in
alternating order, and compare the outputs before the times. On three earlier speed-ups it saved what `dist`
saved: 16.9 % and 17.6 % on `typescript-functions`, 22.3 % and 21.4 % on `typescript-knip-report`, 83 % on
`skipped-request-validation`, with identical output.

It can't judge a change to `Cargo.toml` profiles, the allocator or other musl replacements, the release
recording, or one that depends on inlining between crates. A gain of a few percent has not been checked
against `dist`: confirm it there. For absolute numbers, use `--profile dist`.

Adding `--config 'profile.release.package.nitpicker-engine.opt-level=0'` rebuilds in under a minute, but the
engine runs 1.4 to 4 times slower and gains come out distorted (7 % where `dist` had 18 %). Don't quote it.

A first build spends about 3.5 minutes on dependencies. `engine/target/release/build/` without its
`nitpicker-engine/` folder can be copied to another checkout with the same toolchain and flags (400 MB
compressed), and only the engine's own crate then compiles.

## Keep the two apart

- Never put an unoptimized binary in `engine/target/release/` or `engine/bin/`. Every later run in that
  checkout would use it without saying so.
- Quote no time, CPU or memory number from an unoptimized run.
- Check a binary somebody else put in `engine/target/release/` before you rely on its speed:
  `nm -C engine/target/release/nitpicker-engine | grep -c precondition_check` prints `0` for an optimized
  one. When `nm` finds no symbols, the check says nothing, so build it yourself.

## Done

Every check the ticket needs ran on a build the table and step 4 allow, and the hand-off says which
build that was.
