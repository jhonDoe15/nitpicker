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
