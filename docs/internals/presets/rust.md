# Rust preset

## Near-duplicate units (`languages/rust/adapters/structure/engine/engine-facts.mts`)

The `rust-reuse` report excludes units on test lines or wholly inside an engine-marked test function.
Test functions are grouped by their exact source path once per report, so a unit scans only the test
functions of its own file. The bounds are inclusive; units crossing a function boundary remain eligible.

## Rust build folders (`languages/rust/adapters/execution/build-folders/`)

Below `cargo-target/` (or `nitpicker/` in the `CARGO_TARGET_DIR` of the project):

- `<hash>/`: the builds of one project, by the SHA-256 of its live path (16 hex digits). Its modification time is
  the time of the last run that used it, and `source-folder` in it holds the path.
- `<hash>/checks`, `<hash>/tests`: the Cargo target folders of a workspace, or of a crate without one, for Clippy and
  for the tests under coverage. All crates and both snapshots use them. `tests-2` and so on are for machines with
  eight or more cores. `checks-base` and `tests-base` (or `-head`) are for a snapshot whose `.cargo/config` files, up to
  the top of the repository, differ from the live ones, or name other files (`include`, `relative`): Cargo misses a
  changed `[env]` value that a build script reads without declaring it.
- `<hash>/head`, `<hash>/base`: the other files of the parts of a snapshot, such as the mutation reports. `head-2`
  and so on are for runs that overlap.
- `<hash>/<folder>.<part>.lock`: held while an analyzer part of one run is in that folder. The clippy build of a
  workspace takes no lock: Cargo has its own. Cargo takes a member for fresh by file times, so a run that waited for
  another checkout to build would get that one's diagnostics. It also compares Clippy's arguments, for members only,
  so `--cfg nitpicker_checkout` with the SHA-256 of the checkout's workspace folder keeps different checkouts (such as
  `base` vs `head`, or overlapping `head-2` slots) apart while keeping dependencies shared. Because full head checkouts
  reuse the same path across runs (`core/diff/git/head-checkout/`), `--cfg nitpicker_checkout` stays stable on repeated
  head runs so unchanged workspace members are not rebuilt.
- `<hash>/tests.rust-test-build.lock`: held by one crate of one snapshot from `cargo llvm-cov clean --workspace`,
  which removes what the last one built of the workspace, to the coverage report, which reads every object file and
  every count in the folder (`languages/rust/adapters/tests/shared/`). After a tenth of its time limit, or on a disk
  without locks, the crate builds in its own `<hash>/head` or `<hash>/base`.
- `<hash>/head/mutants-target`: the Cargo target folder of `cargo mutants`. Cargo takes a member of another copy for
  fresh by its file times, which a copy may keep (cargo-mutants 27 sets new ones on Linux), so `cargo clean --workspace` runs first, and a Cargo without that option gets an empty
  folder. `CARGO_BUILD_BUILD_DIR` is set too, so that the clean-up never
  reaches a `build-dir` of the project.
  An explicit `CARGO_MUTANTS_JOBS` leaves the build folders to cargo-mutants and skips job selection.
  Automatic parallelism needs four available cores, or two for a single crate whose Cargo metadata reports
  an empty dependency list. Even build and test dependencies can make a second cold build expensive. Missing
  dependency data keeps the four-core minimum. Below the minimum, or with `CARGO_BUILD_BUILD_DIR` or
  `CARGO_BUILD_TARGET_DIR` set, the adapter uses the kept build without listing.
  Otherwise it counts up to 100 lines of `cargo mutants --list` with the run's package and diff filters.
  An empty list skips testing without cleaning the kept build. A failed listing or fewer than 100 mutants
  keeps one job. At 100 mutants it starts two jobs, with `CARGO_TARGET_DIR` and `CARGO_BUILD_BUILD_DIR` set to the relative
  `target`, so each copy builds in its own folder whatever a Cargo config file names. These cutoffs are heuristics
  (#7072, #7087). On four cores a second cold build cost time at 23 mutants and paid off at 365 and 574.
- `<build>-members.json` beside `tests/llvm-cov-target` and `mutants-target`: the packages the last build knew. The
  clean-up knows the current ones only, so when one is gone, or the file cannot be read, the whole build is removed.
  Its `tmp` and `<triple>/tmp` (`CARGO_TARGET_TMPDIR`) are removed before each build.
- `folders.lock`: held while a folder is marked as used and unused ones are renamed to `<hash>.unused`. They are
  deleted after it is released.

A project with a package built by path that is no workspace member gets a `<hash>` of its checkout instead, because
nothing tells Cargo to build such a package again.

A monorepo run names its selected projects and itself in `NITPICKER_RUN_PROJECTS`
(`{"id", "folders"}`, absolute live paths). The crates of one workspace among them share clippy runs
(`languages/rust/adapters/lint/shared/`): `cargo tree` puts together the crates that
get the same features in one build as alone on the workspace crates they build on and on the direct dependencies of
those, so the same code is linted either way, and one `cargo clippy -p ...` run in the
workspace folder serves a group. For ordinary, unconditional path dependencies within the workspace, the planner
can follow default features, explicitly requested features and local aliases in the existing Cargo metadata.
When all selected crates qualify, one Cargo query checks their resolved paths and combined features.
Each dependency is always active and local aliases only add features. The selection therefore enables the union
of the individual feature sets, so crates can share a group exactly when they agree on every common dependency.
A path override can change a dependency’s defaults even when the combined features agree. A mismatch sends
the planner back to individual queries. External, optional, build, development and target-specific dependencies,
proc macros, feature forwarding and names starting with digits also use individual queries.

Workers skip busy single-crate queries until they have tried the other crates,
then wait for the remaining results. They group crates in the same order regardless of which worker finished first.
Two different feature lists for the same dependency rule out a group immediately. Otherwise Cargo still checks
the combined selection. Clippy output, like that of `cargo tree`, is kept for the run in
`<hash>/checks/nitpicker-shared-runs`. A crate is checked alone when it has its own `.cargo/config` or
toolchain file or lies outside the workspace folder, or when the shared run did not say it finished all the crate
needs: a unit of the crate, the library or build script of a workspace crate it builds on, or any package outside
the workspace failed. A crate takes only the messages of its own build and of the libraries it builds on.

## Clippy lints that are off (`languages/rust/catalog/clippy-lints.mts`)

A pedantic lint that is off is passed as `-A clippy::<lint>`. A lint in `TOO_NEW_TO_NAME` is not: an older Clippy does
not know it, and in a project that denies warnings the unknown name alone fails the build with an error that names no
file. Its reports are dropped after the run instead.

## Generated files (`languages/rust/adapters/structure/rust-sources.mts`)

`isGeneratedRust` marks files with a generator marker or a known generator header from
`shared/conventions/generated/generator-marker.mts`, plus files under a `src/generated/` folder
(including workspace crates such as `crates/api/src/generated/`). The folder check is Rust-only so
other languages do not drop hand-written folders without checking them on real projects. Both the
TypeScript Rust adapters and the Rust engine (`engine/src/stated/facts.rs`) apply it so cross-file
checks (`repeated-policy-decision`, `caller-protocol`, `repeated-condition`, `stated-values`,
`no-unused-public-item`) do not pair generated files with hand-written code.
