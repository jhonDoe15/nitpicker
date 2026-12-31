# Rust preset

The Rust preset checks a Cargo package or workspace and fails a change only for the problems it adds.
It runs the build, the format check, clippy, the tests with coverage and mutation testing, the
dependency checks and [nitpicker's own rules](#rules-of-its-own) on the commit your branch started from
and on your change, and compares the two reports.

Rust already settles a lot: rustfmt fixes the layout, the compiler rejects most unsafe sharing and
unhandled cases, and clippy ships with the toolchain. What is left open is which of several
equivalent forms to write, how failures are handled (`unwrap()`, `expect()`, `let _ =`), and what
debugging leftovers reach the main branch. The preset turns on the clippy lints that settle those
choices. Its own rules look for what those lints do not report: a transaction that writes and is never
committed, a lock taken again while it is still held, a string sliced at a byte that may be inside a
character.

## Selection

`"preset": "rust"` in `nitpicker.config.json`. Like `go`, `java` and `python` it is not picked
silently for one project: a project without a `preset` whose source roots hold no TypeScript or
JavaScript but that has a `Cargo.toml` stops with a config error naming the preset to set. The
members of a Cargo workspace at the top of a repository get it without being named, also beside a
top project of another language; `"projects": []` in the top config turns that off.

The project root is a folder with a `Cargo.toml`: one package, or a workspace.

### Cargo workspaces

A `[workspace]` in the top `Cargo.toml` makes the run a [monorepo run](usage.md#monorepos) without
needing a top `nitpicker.config.json`: each member is a project with its own report, thresholds and exceptions, and only the members the change
touches, and those that depend on them by path, run. Members are found the way cargo finds them:
`members` with its globs, less `exclude`, plus the path dependencies inside the workspace folder. The
root is a project too when its `Cargo.toml` has a `[package]`. A change to the root `Cargo.toml`,
`Cargo.lock`, toolchain, rustfmt, clippy or cargo-deny file runs every member.

- In a member's folder cargo checks that package only. At the root, the members that are projects of
  their own are left out (`--workspace --exclude <member>`, or `--package <name>` for each package
  that is left).
- When a package the member builds on does not compile, the member gets a `build/compile-error` on
  its `Cargo.toml` that names the broken file.
- The [feature boundary rules](#feature-boundaries) see one member at a time, so a use of another
  member is not checked. With `"projects": []` they see the whole workspace (#5550).
- The tests of a member count for that member's coverage and mutation testing only.
- `"projects": []` in `nitpicker.config.json` keeps the workspace one project, checked with
  `--workspace`, so tests in one member count for the code of another.
- The settings of the top `nitpicker.config.json` apply to every member. A `paths` or `exclude`
  entry there is written from the top; in a member's own config it is written from the member.

The project provides the toolchain: `cargo`, `cargo clippy` and `cargo fmt` must work in the
project folder, so a `rust-toolchain.toml` picks the version as it does for your own builds. The
preset installs nothing. It needs Rust 1.74 or newer
([oldest versions](compatibility.md#oldest-versions)). A missing `cargo` or a missing component is a tool error that names the
command to run, such as `rustup component add clippy`. The file limits and nitpicker's own rules
read only the files, so they still report when cargo is missing or cannot load the project; the
tool error still fails the run. To check the files on purpose without a build, see
[source-only runs](#source-only-runs).

The tests, mutation and dependency checks also need these cargo tools (all MIT and/or
Apache-2.0); a missing one is a tool error of its own analyzer that names its install command:

| Tool           | Install                                                                               | Needed by            |
| -------------- | ------------------------------------------------------------------------------------- | -------------------- |
| cargo-llvm-cov | `cargo install cargo-llvm-cov --locked` and `rustup component add llvm-tools-preview` | `rust-tests`         |
| cargo-nextest  | `cargo install cargo-nextest --locked`                                                | optional: test times |
| cargo-mutants  | `cargo install cargo-mutants --locked`                                                | `mutation`           |
| cargo-deny     | `cargo install cargo-deny --locked`                                                   | `rust-dependencies`  |
| cargo-machete  | `cargo install cargo-machete --locked`                                                | `rust-dependencies`  |

In CI, an action that downloads prebuilt binaries (such as `taiki-e/install-action`) saves the
build time of `cargo install`.

### Upgrading a workspace from 0.1.0-rc.5

Up to 0.1.0-rc.5 a Cargo workspace was one project. To keep that, set `"projects": []` in the top
`nitpicker.config.json`. That turns off every other workspace kind too, so a repository that also has
npm, pnpm, uv or other workspace members lists its earlier projects instead, such as
`"projects": [".", "packages/*"]`. Otherwise:

- Reports and thresholds are per member. An `exceptions` or `exclude` path in the top config is
  still written from the top; one in a member's own config is written from the member.
- Each member needs tests of its own. A test in one member no longer covers the code of another.
- The feature boundary rules no longer see a use of another member (#5550).
- A repository whose top project is in another language gets a Rust project for each member of a
  Cargo workspace at its top, and those runs need the Rust tools.

## How it works

The preset has four analyzers, so a missing tool or a slow step holds up only its own part:

| Analyzer            | Runs                                                    |
| ------------------- | ------------------------------------------------------- |
| `rust`              | the build, the format check, clippy and the file limits |
| `rust-tests`        | the tests under coverage, the coverage gate and CRAP    |
| `mutation`          | cargo-mutants on the changed lines, after `rust-tests`  |
| `rust-dependencies` | cargo-deny and cargo-machete                            |

Each can be turned off with `"disable": ["<analyzer>"]`, as in the other presets.

### Source-only runs

`"disable": ["build"]` checks a project nobody has built: a fresh clone, a large repository, or a
machine without the toolchain or the project's native dependencies. It keeps all four analyzers but
runs no cargo step. The `rust` analyzer still runs the file limits and nitpicker's own rules
(`rust-rules/<rule>`, with the engine). In place of what needs cargo, each analyzer leaves a
descriptive `<analyzer>/build-skipped` finding, listed under "Notices (not failing)" on every run,
so a passing source-only run is never read as a full pass:

| Analyzer            | Not run in a source-only run |
| ------------------- | ---------------------------- |
| `rust`              | rustc, clippy and rustfmt    |
| `rust-tests`        | the tests, coverage and CRAP |
| `mutation`          | mutation testing             |
| `rust-dependencies` | cargo-deny and cargo-machete |

A missing `cargo` does not fail a source-only run. Without `"build"` in `"disable"` the run is a
full run, and a missing `cargo` is a tool error.

For each snapshot (the merge base and head) the `rust` analyzer runs:

1. `cargo metadata --no-deps` to find the workspace root and its packages.
2. `cargo fmt --check` (with `--all` at the root of a workspace that is one project), which follows
   the project's own `rustfmt.toml` or `.rustfmt.toml`.
3. One build: `cargo clippy --all-targets --keep-going --message-format=json` with the preset's
   lint flags after `--`. Its compile errors, rustc warnings and clippy lints all come from this one
   run, so the code is checked once, not once for `cargo check` and again for clippy. When a lint
   error stops the build, clippy runs a second time with `--cap-lints warn`, so
   the packages and targets behind it are checked too.
4. The file limits over every hand-written `.rs` file under the project root, except `target/`
   (generated files are left out; see [Generated files](#generated-files)).
5. The function limits, near-duplicate functions and the condition rules, from the engine's
   `rust-structure` and `rust-reuse` commands on the production sources.
6. nitpicker's own rules, `shallow-module`, `repeated-policy-decision`, `repeated-condition` and
   `caller-protocol`, from the engine's `rust` command.

Builds go to a `nitpicker` folder inside the one that `CARGO_TARGET_DIR` names when the project sets
it, and otherwise under `~/.cache/nitpicker/cargo-target/`. Nothing is written into the project,
unless `CARGO_TARGET_DIR` is a relative path: it starts at the project, so keep that folder in
`.gitignore`. Each project has its own folder there, named after the project's path and not after the
temporary checkout a comparison run analyzes, so the dependencies build in the first run and are
reused in the next ones. The members of a workspace share one folder for the clippy build and one for
the test build, and so do the merge base and head, so what they have in common builds once. Each
member that a change touches has a folder of its own for mutation testing.

- The workspace members build again in each comparison run. Cargo decides freshness by file times,
  and could otherwise replay the diagnostics or the coverage of an earlier checkout.
- The test runs of a workspace take turns in the test build folder: one at a time for every four
  cores. A member that waits longer than a tenth of its time limit (2.5 minutes when none is set)
  builds in a folder of its own.
- A project that builds on a package by path that is not a member of its workspace builds everything
  again in each comparison run, in a folder of its own, for the same reason.
- Two overlapping runs of one project wait for each other in these folders. Their other files go to a
  numbered folder (`head-2`).
- A side of a comparison whose `.cargo/config.toml` differs from the one in your working tree, or
  uses `include` or `relative`, builds in folders of its own, because Cargo does not build everything
  again that such a setting changes.
- A run removes the build folders beside its own that no run used for two weeks, or for a day when
  the project or checkout they belong to is gone.

## What runs

| Check                               | Tool                                                | Finding                                                                 |
| ----------------------------------- | --------------------------------------------------- | ----------------------------------------------------------------------- |
| Format                              | rustfmt (`cargo fmt`)                               | `rustfmt/format`                                                        |
| Build                               | the clippy build (rustc)                            | `build/compile-error`                                                   |
| Compiler warnings                   | rustc, through the build                            | `rustc/<lint>`                                                          |
| Lints                               | clippy, through the build                           | `clippy/<lint>`                                                         |
| File lines                          | nitpicker                                           | `structure/file-lines-limit`                                            |
| Line length                         | nitpicker                                           | `structure/line-length-limit`                                           |
| Files in a folder                   | nitpicker                                           | `structure/folder-files-limit`                                          |
| Function size and shape             | nitpicker engine (`rust-structure`)                 | `structure/function-lines-limit` and the other `function-*-limit` rules |
| Near-duplicate functions            | nitpicker engine (`rust-reuse`)                     | `structure/near-duplicate`                                              |
| Second libraries (report-only)      | nitpicker engine (`stated-values`)                  | `structure/second-library`                                              |
| Copied regexes (report-only)        | nitpicker engine (`stated-values`)                  | `structure/repeated-format`                                             |
| Conditions                          | nitpicker engine (`rust-reuse`)                     | `structure/decided-condition`, `shorter-condition`                      |
| Shallow modules (report-only)       | nitpicker engine (`rust`)                           | `structure/shallow-module`                                              |
| Repeated decisions (report-only)    | nitpicker engine (`rust`)                           | `structure/repeated-policy-decision`                                    |
| Repeated conditions                 | nitpicker engine (`rust`)                           | `structure/repeated-condition`                                          |
| Repeated steps (report-only)        | nitpicker engine (`rust`)                           | `structure/caller-protocol`                                             |
| Feature boundaries                  | nitpicker engine (`rust`)                           | `coupling/feature-internal-import`, `shared-imports-feature`, `-cycle`  |
| Module cycles (report-only)         | nitpicker engine (`rust`)                           | `coupling/package-cycle`                                                |
| Repository hygiene                  | nitpicker (every preset)                            | `repository-hygiene/<rule>`                                             |
| Tests                               | cargo-nextest or `cargo test`, under cargo-llvm-cov | `tests/tests-failed`, `tests/no-tests-ran`                              |
| Test time                           | cargo-nextest's JUnit report                        | `test-runtime/slow-test`                                                |
| Coverage                            | cargo-llvm-cov                                      | `coverage/changed-branch-coverage`                                      |
| CRAP                                | cargo-llvm-cov and nitpicker                        | `crap/crap-score-limit`                                                 |
| Mutation                            | cargo-mutants                                       | `mutation/mutant-survived`                                              |
| Advisories, bans, sources, licenses | cargo-deny                                          | `cargo-deny/<code>`                                                     |
| Unused dependencies                 | cargo-machete                                       | `dependencies/unused-dependency`                                        |
| nitpicker's own rules               | the nitpicker engine                                | `rust-rules/<rule>`                                                     |

## Generated files

A Rust source counts as generated when its leading comments carry a generator marker or a known
generator header (`shared/conventions/generated/generator-marker.mts`), or when it lies in a folder
named `generated` directly under `src` (`src/generated/`, including inside a workspace crate such as
`crates/api/src/generated/pbjson.rs`). Generated files need no `exclude` and are left out of format
checks and `nitpicker --fix`, preset clippy and rustc warnings, file and function limits,
`near-duplicate`, conditions, stated-value checks, depth and design checks, feature boundaries,
module cycles, `rust-rules/*`, coverage, CRAP and mutation testing. Compile errors
(`build/compile-error`) and lints the project itself denies stay reported because they fail the
build.

## Feature boundaries

The three rules the other presets have run on the crate's module graph: `feature-internal-import`,
`shared-imports-feature` and `feature-cycle`. A direct subfolder of a `features` folder is a
feature and a `shared` folder is shared; `layout.featureRoots` and `layout.sharedRoots` change
both. Top-level modules of a crate are not features by default.

- `a.rs` and `a/mod.rs` are the same module, so `features/billing.rs` is the `billing` feature when
  `features/billing/` holds its modules. A single file directly in `features` is not a feature, as
  in the other presets, and neither is the `src` folder of a crate. Generated files are left out.
- A feature is used through its root module (`src/lib.rs` when the feature is a crate) or a module
  directly under it. Anything deeper is internal.
- The graph has one edge per `use`, `pub use` and written path (`crate::`, `self::`, `super::`, a
  child module, an imported name or a workspace crate reached by a path dependency, when both crates
  are in the same project). Re-exports are not followed.
- Test code adds no edge. A path the module tree cannot place adds none, and neither does a path
  inside a macro call, a module a macro declares, or a path reached only through a glob import.
- A source-only run has them too. Without the engine they do not run.

## Module cycles

`coupling/package-cycle` lists modules of one crate that use each other, directly or in a ring of
three or more. It is report-only: listed, never fails the run.

- Compared are the modules directly under the crate root, each with its whole folder, and below
  that the modules of one parent that have modules of their own, such as `api/read/` and
  `api/write/`. A single file inside a module counts as that module. A module written inline in another
  file has no file of its own, so a cycle of it is not reported.
- Each module gets one finding, at its own file, named from the crate root (`api::read`).
- Silent: one direction only, a module and its own child module, two files inside one module, the
  crate root (`lib.rs`, `main.rs`), test code, generated files, and a cycle that a reported
  `feature-cycle` explains.
- A name that the crate root hands on with `use` counts for the module it comes from. A glob of the
  crate root itself (`use crate::*;`, `use super::*;` in a top-level module) adds no edge. This is a
  known miss: a cycle that exists only through such a glob is not reported.

## Format check

`cargo fmt --check` lists the files rustfmt would change; each one is a `rustfmt/format` finding.
The project's `rustfmt.toml` always applies: the preset has no formatter settings of its own. A
file that does not parse is left to the build, which reports it as a compile error.

`nitpicker --fix` formats the changed `.rs` files with `rustfmt`, from each file's folder so the
project's `rustfmt.toml` is found, and with the edition of the package the file belongs to. It leaves a file that `cargo fmt --check` does not
cover as it is, such as a crate `cargo vendor` wrote.
`nitpicker --fix --all --rule rustfmt/format` formats every file `cargo fmt --check` lists, also one
that was unformatted on the merge base.

## Build

A compile error is a `build/compile-error` finding at its line: fix it first, since a crate that
does not compile has no lints. `--keep-going` lets the other crates of a workspace still build and
report.

## Lints

The preset runs clippy with these flags, after the project's own `[lints]` table, so for the lints
named here the preset's level wins; every other lint keeps the level the project gives it. The
project's `clippy.toml` (such as `disallowed-methods` or `too-many-arguments-threshold`) still
applies. A lint's finding is `clippy/<lint>`, for example `clippy/unwrap_used`.

### Groups

- `clippy::all` (correctness, suspicious, style, complexity and perf) as warnings.
- `clippy::pedantic` as warnings: it settles many "two ways to write the same thing" questions,
  such as `manual_let_else`, `redundant_else` and `uninlined_format_args`.

### Pedantic lints turned off

| Lint                                        | Why it is off                                                                                                                                   |
| ------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `doc_markdown`                              | Only asks for backticks around words in doc comments; it is about how docs render, not code                                                     |
| `doc_comment_double_space_linebreaks`       | Only restates how a doc comment line break is written, which rustfmt and the doc renderer own                                                   |
| `unnecessary_trailing_comma`                | A trailing comma is layout, and rustfmt owns layout                                                                                             |
| `large_digit_groups`                        | Only restates how a number literal is grouped with underscores                                                                                  |
| `unreadable_literal`                        | Only restates how a number literal is grouped with underscores                                                                                  |
| `too_many_lines`                            | Function size is nitpicker's own function-lines-limit, so clippy's longer limit would only repeat it                                            |
| `assert_is_empty`                           | Its rewrite compares with `[] as [T; 0]`, which is harder to read than `is_empty()` and can name a type that is out of scope                    |
| `must_use_candidate`                        | Asks for an attribute on every small public getter; a dropped result of one is already dead code to the reader                                  |
| `similar_names`                             | Most names that differ by a letter or two, such as `line` and `lint` or `owner` and `owned`, are the clearest names there are                   |
| `cast_possible_truncation`                  | Nearly every cast turns a length, an index or a number checked before into a smaller type, and `try_from` then adds an error that never happens |
| `cast_sign_loss`                            | As `cast_possible_truncation`: the sign was checked before, or the cut is the point                                                             |
| `cast_possible_wrap`                        | As `cast_possible_truncation`: no length or index gets near the limit                                                                           |
| `cast_precision_loss`                       | A count becomes a float for a ratio or a time, where the lost digits do not matter                                                              |
| `case_sensitive_file_extension_comparisons` | Compilers match extensions such as `.rs` exactly, and the text is often no path at all                                                          |
| `default_trait_access`                      | `Default::default()` is used where the field or parameter already names the type; writing it again only adds an import                          |
| `verbose_bit_mask`                          | `flags & 0x0007 == 0` says it tests a mask; `trailing_zeros() >= 3` hides that                                                                  |
| `float_cmp`                                 | Nearly every comparison is exact on purpose: with a constant, or with a value that was assigned and not computed                                |
| `format_collect`                            | Its rewrite is a `fold` with `write!`, three lines in place of one                                                                              |
| `struct_excessive_bools`                    | A record of independent facts needs one flag for each; the lint cannot tell flags that exclude each other from these                            |

### Restriction lints turned on

Clippy's restriction group is off by default because each lint forbids something that is sometimes
fine. The preset turns on the ones that pick one way of doing a thing:

| Lint                              | Why it is on                                                                                        | Where                |
| --------------------------------- | --------------------------------------------------------------------------------------------------- | -------------------- |
| `let_underscore_must_use`         | `let _ = value_that_must_be_used();` drops a result silently; handle it, or except it with a reason | everywhere           |
| `unwrap_used`                     | `unwrap()` panics without saying why; return the error, or use `expect` only where a test may panic | outside tests        |
| `expect_used`                     | Production code returns errors instead of panicking; tests may panic, so tests are left alone       | outside tests        |
| `dbg_macro`                       | `dbg!` is a debugging aid that should not be committed                                              | everywhere           |
| `todo`                            | `todo!()` is unfinished code that panics when it runs                                               | everywhere           |
| `print_stdout`                    | Printing belongs to a binary's entry point; library code returns values or logs through the caller  | outside entry points |
| `print_stderr`                    | Printing belongs to a binary's entry point; library code returns errors or logs through the caller  | outside entry points |
| `mem_forget`                      | `mem::forget` leaks; use `ManuallyDrop` when skipping a destructor is the point                     | everywhere           |
| `allow_attributes_without_reason` | An `#[allow]` must carry `reason = "..."` so the next reader knows why the lint is wrong here       | everywhere           |

A lint that the project itself denies (`#![deny(clippy::unwrap_used)]`) is reported in tests and
entry points too, because it fails the build. An error that only a blanket `deny(warnings)` or
`-D warnings` raised keeps the scope in the table, because the preset turned the lint on. rustc does
not say when the project turned the same lint on as a warning (`#![warn(clippy::unwrap_used)]`), so
such a lint in a test is not reported either; deny the lint by name to have it reported.

Some results have no failure to answer. `unwrap_used` and `expect_used` leave these alone, unless
the project denies the lint by name:

- a regular expression of the `regex` or `fancy-regex` crate whose whole text is in the source and
  that compiles: a literal, a constant, `concat!`, or `format!` of those, also through a builder or a
  set. It must compile with the features and the version of the crate the package has. One that takes
  a value the program gets at run time, or a constant that only some builds have, is reported.
- `write!` and `writeln!` into a `String`. Into anything else they are reported.

In tests, `let_underscore_must_use` leaves `let _ =` on `remove_file`, `remove_dir` and
`remove_dir_all` alone, since there is often nothing to remove. Any other result dropped in a test is
reported. In other code `no-silent-error-drop` decides, as described below.

The nitpicker engine finds these places; without it the lints report them.

"Tests" are files under `tests/` and `benches/`, files named `test.rs` or `tests.rs` or ending in
`_test.rs` or `_tests.rs`, modules under `#[cfg(test)]` or `#[cfg(all(test, ...))]`, and functions
under `#[test]`, `#[<path>::test(...)]` or `#[rstest]` (found by their rustfmt layout). A file that another file declares as a test module (`#[cfg(test)] mod fixtures;`) is a test too; only the nitpicker engine finds these, so without it they count as production code. "Entry points" are
the root file of a binary, an example and a build script (`src/main.rs`, `src/bin/*.rs`,
`examples/*.rs`, `build.rs`); their other modules are held to the rule like library code.

### Compiler warnings

The warnings rustc gives by default (`unused_variables`, `dead_code`, `unused_must_use` and the
rest) come from the same build and are `rustc/<lint>` findings.

The preset turns on one allow-by-default rustc lint, `unreachable_pub`: a `pub` item that nothing
outside the crate can reach is written `pub(crate)` or `pub(super)`, so `pub` keeps meaning public
API. It reports in library targets (`lib`, `dylib`, `cdylib`, `rlib`, `staticlib`), test code
included. It does not report in binaries or proc-macro crates: nothing outside them can reach an
item, so there the two spellings mean the same. The preset passes it as `--force-warn`, so it never
fails a build, and a project's own level for it (`#[allow]`, `#[deny]` or `[lints]`) does not apply
in the preset's run: use an exception in `nitpicker.config.json`.

## File limits

The shared limits, with Rust's test layout:

- At most 300 production lines in a file (`thresholds.fileLines`). Lines of `#[cfg(test)]` modules
  and `#[test]` functions do not count toward it; a file with inline tests is also held to 500
  lines in total (`thresholds.testFileLines`).
- At most 500 lines in a test file under `tests/` or `benches/` (`thresholds.testFileLines`).
- Lines of at most 120 characters (`thresholds.lineLength`); string literal text and URLs do not
  count.
- At most 6 source files, and 6 test files, directly in one folder (`thresholds.folderFiles`).

## Function limits and near-duplicates

The engine reads each function of the production sources (free functions, methods of `impl` and
`trait` blocks, nested functions; code under `#[cfg(test)]` and `#[test]` functions are left out)
and the preset applies the limits of the other presets: more than 50 lines, 15 statements, control
nesting deeper than 2, more than 3 parameters (`self` does not count, like the Java and Go receiver) and cyclomatic complexity above 15 (every branch, loop, `&&`, `||`, match arm past the first and guard)
(`structure/function-lines-limit`, `function-statements-limit`, `function-control-nesting-limit`,
`function-parameters-limit`, `function-complexity-limit`), with the same exceptions. Near-duplicate
functions are found with the shared proofs (`structure/near-duplicate`), exact copies included, since
no other Rust check reports those. Both need the engine: with
`NITPICKER_ENGINE=off` or no engine binary for the platform, the run says so in a notice and does
not check them.

`near-duplicate` compares a called name, constant or type by the item it stands for, not by its
spelling. The same helper under two paths is no difference, and helpers of the same name in two
modules are two, unless their definitions are equal. The same holds for `self.x()` and `Self::x` when
the type declares `x` in an `impl` block without a trait in the same module. A name from a glob import
or a macro is compared by its spelling, and so is a method of a trait. These pairs are not reported:

- Functions that use one name for different items, or whose signatures do. Equal lines around such a
  use are still reported when they are long enough on their own.
- Queries on two tables, or on two columns of one table, of a `table!` schema module. For a
  schema the engine cannot read, one of the two functions has to name the `table` of the module.
- `From`, `TryFrom` and `Into` methods that convert different types. Two conversions from one type
  into types of the project are still compared.
- Functions that only hand their arguments on to another function, or only copy or convert the
  fields of one value.
- Functions in `examples/` and in `build.rs`, which cannot share code with the crate, and in
  generated files (files carrying a generator marker or a known generator header from
  `shared/conventions/generated/generator-marker.mts`, or lying in a `src/generated/` folder).

## Conditions

The same proofs as for the other languages read each production function:

- `structure/decided-condition`: a condition that the guards above it already decide, always true or
  always false.
- `structure/shorter-condition`: a condition with an equivalent form that has fewer operands.

A value is carried from one read to the next only when it cannot change. A name is left out when the
function binds it more than once (shadowing), declares it `mut`, writes or borrows it `mut`, or
gives it a raw pointer, `Cell`, atomic or lock type. Every function and method call is opaque, so two
equal calls can return two values, and so are macros, `if let` patterns and ranges. Match arms and
`for` ranges add no facts yet. These rules need the engine too.

Clippy's `nonminimal_bool`, `overly_complex_bool_expr`, `redundant_comparisons` and `ifs_same_cond`,
which the preset turns on, report some of the same lines. What these rules add is what the guards
earlier in a function already decide.

`structure/duplicate-branch` does not run on Rust: clippy's `if_same_then_else` and
`match_same_arms` cover equal arms.

`structure/mutable-state-escape` does not apply to Rust: a caller can change the private state of an
owner only through a `&mut` or an interior-mutability type that the signature shows.

## Tests and coverage

The `rust-tests` analyzer runs the tests once, under coverage:
`cargo llvm-cov nextest --no-report --no-fail-fast` when cargo-nextest is installed, else
`cargo llvm-cov test --no-report --no-fail-fast` (with `--workspace` at the root of a workspace), then
`cargo llvm-cov report --json`. Builds go to the test build folder of the workspace, without
incremental compilation data, so the clippy build is not invalidated. With `--quick` this analyzer
does not run.

- **Failing tests.** One `tests/tests-failed` tool error lists each failing test with the file,
  line and message of its panic. The other findings still come from the tests that ran.
- **No tests.** A run in which no test ran is `tests/no-tests-ran`, unless the crate has no function
  to test.
- **Test time.** With cargo-nextest, each passing test has a time, and a test over
  `thresholds.unitTestSeconds` (5 s), or `thresholds.integrationTestSeconds` (30 s) for a test
  under `tests/`, is `test-runtime/slow-test` at its function. `cargo test` gives no time per test
  on a stable toolchain, so without nextest there is no test-time check.
- **Coverage.** Branch coverage needs a nightly toolchain today (`-Z coverage-options=branch`).
  On a nightly toolchain the preset passes `--branch` and reports each condition that never went
  one of its two ways. On a stable toolchain it uses the code regions instead: a line of a function
  the tests run with code no test reaches, and a function no test runs (one finding at its first
  line). Both are `coverage/changed-branch-coverage`, below 95% like the other presets.
- **CRAP.** Each function's cyclomatic complexity (one, plus each `if`, `while`, `for`, each `&&`
  and `||`, and each `match` arm after the first; `?` is not counted) and its coverage (the share
  of its code regions the tests ran, and of its branch outcomes when measured) give its CRAP score;
  `crap/crap-score-limit` at 9 or more, or `thresholds.crapLimit`.

Test code (`#[cfg(test)]` modules, `#[test]` functions, `tests/` and `benches/`) and generated files
are not measured.
A test build that does not compile adds nothing here: the `rust` analyzer reports the compile
error.

## Mutation testing

The `mutation` analyzer runs after `rust-tests`, on head only: `cargo mutants --in-diff` with the
diff from the merge base, so only the lines the change added or edited are mutated (every line
when there is no base). cargo-mutants copies the project and runs the tests against each mutant.
The dependencies it built stay in the cache folder for the next run, except where two copies build at
once, each in its own folder. That happens with `CARGO_MUTANTS_JOBS`, and by itself at 100 or more
mutants on four cores (two for one crate without dependencies). The two copies also run the tests at
once, so tests that share a port, a file or a database can fail for that reason and count a mutant as
caught. `CARGO_MUTANTS_JOBS=1` keeps one job, without the kept dependencies.
A mutant no test catches is `mutation/mutant-survived`, a mutant whose tests time out is
`mutation/mutant-timeout` (a note, not a failure), and when the tests already fail without a mutant one
`mutation/mutation-skipped` note says so. cargo-mutants does not tell an uncovered mutant from a
missed one, so both are `mutant-survived`. `"disable": ["mutation"]` turns it off.

## Dependency checks

The `rust-dependencies` analyzer runs cargo-deny and cargo-machete on each snapshot.

**cargo-deny** (`cargo deny --format json check`) covers what cargo-audit checks and more, so the
preset runs only this one. A project's own `deny.toml` (or `.deny.toml`, `.cargo/deny.toml`) wins,
and then every check of it runs, licenses included. Without one, the preset's default runs the
`advisories`, `bans` and `sources` checks and fails on:

- a RustSec advisory (vulnerability, unsound, unmaintained) or a yanked version;
- a crate from a git repository or a registry other than crates.io;
- two versions of one crate in the tree.

It does not check licenses: the preset does not pick a license policy for other people's projects.
A finding is `cargo-deny/<code>` (`cargo-deny/vulnerability`, `cargo-deny/duplicate`,
`cargo-deny/source-not-allowed`...), on the `Cargo.toml` line that declares the crate, or on its
`Cargo.lock` entry when it comes in through another crate (on the project as a whole for a workspace
member, whose `Cargo.lock` is above it). Advisory data comes from the RustSec
database (CC0), which cargo-deny fetches.

An advisory published after the base was checked would otherwise look new on head. So in a head
run, an advisory or a yank on a crate version the base's `Cargo.lock` already had is kept for the
record ("Already locked in the base...") but does not fail the change; it is fixed on its own.

**cargo-machete** reads the sources and builds nothing. Each dependency it finds no use of is
`dependencies/unused-dependency` on its `Cargo.toml` line. A dependency used in a way the source
does not show (a proc-macro dependency named in generated code, say) goes under
`[package.metadata.cargo-machete] ignored = ["name"]` in that `Cargo.toml`.

## Rules of its own

The nitpicker engine reads the production sources with tree-sitter-rust and checks the rules below
(`rust-rules/<rule>`). Test code (`#[cfg(test)]` modules, `#[test]` functions, files under `tests/`
and `benches/`, and `test.rs`, `tests.rs`, `*_test.rs` files) and generated files are left out. The exceptions are
`no-moving-image-in-tests`, `no-shared-temp-path-in-tests`, `no-test-without-assertion`,
`no-sleep-before-assertion-in-tests` and
`no-inherited-git-environment-in-tests`, which read test code only. Some are the Rust forms of rules the
TypeScript and Java presets have, some come from bugs fixed in nitpicker's own engine, and some
report code the language has a simpler form for.

`let_underscore_must_use` stays for the calls `no-silent-error-drop` does not know: at a place that
rule reports, or where it sees that nothing is lost, the lint's finding is left out.

| Rule                                    | Reports                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | Allowed form                                                                                    |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `no-work-before-early-exit`             | In a loop body or a per-element callback, an expensive call (file read, parse, lookup, `collect`) stored in a `let` right before an `if` that leaves the element without reading it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | Make the cheap test first                                                                       |
| `no-repeated-keyed-scan`                | Inside a loop over one collection, `ys.iter().find(\|y\| y.key == x.key)` (also `position`, `any`, `all`, `filter`) over another, also in a project function or method the loop calls with a key of the element; constants and literal lists are left out, and so is a callback of an `Option` or `Result`, which runs once at most                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | A `HashMap` built from the key once, before the loop                                            |
| `no-filtered-positional-pairing`        | A list filtered by `filter(..).collect()` or `retain` that is zipped with, read with the same index as, or read at a `position` of a list that was not filtered. Also reported: a list that a `for` over the other one fills, when a pass can `continue` without adding an entry or pushes it in only one branch of an `if` or `match`. Not reported: a filter inside a `map` closure, which changes one entry, and lists whose lengths were compared first, by an `if a.len() != b.len()` that leaves, an `if a.len() == b.len()` around the pairing or an `assert_eq!`, with neither list bound again or resized since. Also not reported: skipped entries that are each pushed to a list of errors or turn a flag, when the pairing only runs with that list empty or the flag unturned. Known limit: it is still reported when the lists line up for a reason elsewhere, as when the filter drops only entries the other list never had                                                                                                                                                                                                                                                                                            | Pair the lists before filtering                                                                 |
| `no-replacing-collection-merge`         | `extend` of a map whose values are collections (`HashMap<K, Vec<V>>`), or an unguarded `insert` of the values of another map in a loop over its entries, also in a loop that fills a map made before it and keeps it from pass to pass. Not reported: entries made from keys that passed `filter(\|k\| !into.contains_key(k))` in the same function, over the `let`s and loops between. A key changed after the test (`map(\|k\| k.to_lowercase())`) does not pass; a call that gets a tested list next to an untested one does. Known limit: other maps whose keys can never collide are still reported, since the code does not show it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `into.entry(key).or_default().extend(values)`                                                   |
| `no-shrinking-worklist-join`            | A `while let Some(n) = work.pop()` loop that queues a successor when its stored state changed, where the store replaces that state, or a `join` runs while the transfer removes facts from a copy of the state                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Join each contribution with the stored state, or recompute a node's input from all predecessors |
| `no-unchecked-byte-slice`               | `&s[a..b]` on a string where an end is passed in, stored in a field, found in a different string, or moved by arithmetic (`i - 1`, `i + 2` after finding a one-byte character). Allowed, as long as nothing changes the names in between: a step no longer than an ASCII match (`find`, `memchr`, `char_indices` filtered to ASCII, `position` over the bytes), an index where ASCII bytes were just compared (`if`, `match`, `matches!`, `get(..) == Some(..)`, or a check that leaves otherwise), a place found in `s[from..]` with `from` added to it, all of these through `Option` methods, both branches of an `if` and names given to them, the length of a prefix or suffix that was just tested, one byte off the end after a test of the last character (in a function of the file too), a syntax node's byte offset less its column, an end that a private function only gets from callers that pass a safe one (in a file without modules in other files), and bytes that are not text (`Vec<u8>`, `&[u8]`, `as_bytes()`)                                                                                                                                                                                                  | `s.get(a..b)`, `char_indices` or `floor_char_boundary`                                          |
| `no-skipped-pool-settings`              | Parallel work (`par_iter`, `rayon::join`) outside `pool.install(..)` of a pool built with `stack_size` or `num_threads`, or before `build_global()` with those settings                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | Run the work inside `pool.install(..)`; build the global pool first                             |
| `no-ignored-global-init`                | The result of `build_global`, `set_logger`, `set_boxed_logger`, `set_global_default` or `try_init` dropped by `let _ =`, `.ok()`, a default or `drop`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Handle or report the error                                                                      |
| `no-vec-front-shift-in-loop`            | `v.remove(0)` or `v.insert(0, x)` inside a loop on a vector declared outside it (a work list drained from the front, leading items stripped); `VecDeque`, `SmallVec` and maps are left out, and so are a shift after which every path leaves the loop and one on a list that the same pass replaces                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | A `VecDeque` (`pop_front`), `drain(..k)` once, or push then `reverse()`                         |
| `no-allocating-sort-key`                | Report-only: listed, never fails the run. `sort_by_key` or `sort_unstable_by_key` with a closure that builds a new string, path or list (`to_lowercase()`, `to_string()`, `format!`, a clone of a field that the file declares as `String`, `PathBuf` or `Vec`), for both sides of every comparison. Left alone: a clone of a type that cannot be seen, a closure with a call not known to be free of effects, tests                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `sort_by_cached_key`, or `sort_by` on borrowed fields (`a.name.cmp(&b.name)`)                   |
| `no-hash-order-output`                  | Items of a `HashMap` or `HashSet` returned as a `String`, joined, written or asserted in hash order; sorted, counted and re-collected items pass, and so does a returned list, which the caller may sort                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `no-moving-image-in-tests`              | The tag `latest` on a testcontainers image that a registry publishes: a module image (`Postgres::default().with_tag("latest")`), or a listed name (`redis`, `postgres`, `minio/minio`) given to `GenericImage::new` or `with_name`. The last name and tag of a chain count. Left out: any other name, since the project may build it, an image passed to a function together with other values, and a file that calls `with_tag` or `with_name` on a variable                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `GenericImage::new("redis", "7.4")`, or the tag the module image pins                           |
| `no-shared-temp-path-in-tests`          | Two tests of a file that use and remove one temp path, named from literals, the process id and arguments both pass; a counter in the name, a lock or `#[serial]` passes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `no-http-client-without-timeout`        | A `reqwest` async client, `ureq` agent, `reqwest::get`, `ureq` request function or connecting `tonic` endpoint with no time limit on it, its request or its future; `reqwest::blocking`, builders given away, and limits set on requests in another file are not seen                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `.timeout(..)`, or `.connect_timeout(..)` with `.read_timeout(..)`                              |
| `no-unchecked-response-json`            | A `reqwest` answer decoded with `.json()` before its status is checked (`client.get(url).send().await?.json::<User>()`, or through a binding with no other use), as a type of the workspace with no field that can say an error, a list, a map whose values are not text, optional or a `Value`, or a `serde_json::Value` read by keys that name no error. Left out: a type the rule cannot read, an enum, a decode error that is dropped or matched on, and a client whose type the file does not show in a crate that also depends on `reqwest-middleware` or another client with `send()` (such as `gloo-net`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `.error_for_status()?` before `.json()`, or a check of `.status()`                              |
| `no-test-without-assertion`             | A test with no assertion, `?`, `unwrap`, index, `#[should_panic]`, `Result` return, checking helper (same file, named for a check, or of a helper module) or unknown macro, that does not await a handle it holds                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | Assert on the result or the effect                                                              |
| `no-sleep-before-assertion-in-tests`    | A fixed sleep in the body of a test with an assertion after it, also through a function of the file that only sleeps; loops, closures, `async` blocks, sleeps not awaited in place, and tests that read `elapsed()` or pause tokio time are left out, and so are waits that cannot be too short: before an assertion that nothing has happened (`!path.exists()`, `try_recv().is_err()`, `seen.is_empty()` on a list that the test made empty) and between the test's own file writes with nothing started beside it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Join, a channel, polling with a deadline, or paused time                                        |
| `no-inherited-git-environment-in-tests` | Test code that runs a writing `git` command through `Command` in a folder other than the package's own, with the parent environment, so under a git hook `GIT_DIR` sends the write to the hook's repository; helpers are followed in the file, and one never called there counts next to temporary folders; left out: `init --bare <folder>`, tests that name `GIT_DIR` (or its like, or `"GIT_"`) or have a `scrub_git_env()` or similar, and commands that are cleared, lose computed names or go to code of other files                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `env_remove` for every `GIT_` variable                                                          |
| `no-shadowed-untagged-variant`          | A variant of a `#[serde(untagged)]` enum whose every object also reads as an earlier struct variant that ignores unknown keys (same keys after `rename`, same type text, required where the earlier one requires them), or that follows a catch-all (`serde_json::Value`, `toml::Value`, `IgnoredAny`); variants wrapping a type written in another file are left out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | The more specific variant first, a catch-all last                                               |
| `no-unreadable-skipped-field`           | A field with `skip_serializing_if` and no `default` (field or container) in a type deriving both `Serialize` and `Deserialize`, whose type fails to read when missing: not an `Option`, or read through `with`; `from`, `try_from` and types written in another file are left out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `#[serde(default, skip_serializing_if = "..")]`                                                 |
| `no-boolean-flag-parameter`             | Not run by the preset yet (#5061). A `bool` parameter of a free `pub` or `pub(crate)` function that only decides `if`, `while` and `match` (with `!`, `&&`, `\|\|`), when no call computes it and calls outside test code write both `true` and `false`. Calls are matched by name, so it stays silent when the name is shared, imported from another module or used any other way (a value, a macro, a variable). Left alone: methods, setters and factories, exported or attribute-bound signatures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | one function for each behaviour, or an enum                                                     |
| `no-bypassed-collaborator`              | A struct given a `Clock`, `WallClock`, `UtcClock`, `Generator<DateTime<..>>` or `reqwest::Client` field whose method reads the system clock, or calls `Client::new()` or `reqwest::get`. Left alone: clock reads in a type that times something, `governor` and `quanta` clocks, a client no constructor takes, `Option` fields, builders, renewing the field, test code                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `no-handwritten-derive`                 | A hand-written `Clone`, `Copy`, `PartialEq` or `Hash` impl of a struct without generics that equals the derived one. Left alone: any other body, order or extra method; generics, packed or macro-rewritten structs; a field type with its own `clone` or `hash` in the file; `Clone` of a `Copy` type (clippy answers it); `Hash` or `Copy` unless the file shows `PartialEq` or `Clone` derived or equal to derived                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `#[derive(..)]` on the struct                                                                   |
| `no-io-in-loop`                         | Not run by the preset yet (#5142). A query (sqlx, diesel, tokio-postgres, sea-orm) or Redis `get` once per item of a loop, iterator closure or stream, also through a project function or method, when one statement could do it for all items: a lookup by key, a one-row insert, a delete by key, or a SQL update by key that sets the same values. Left out: lists not known to be data, SQLite, set-up code, row locks, loops that await other work or build on the last pass, and requests ([all limits](internals/engine/rust.md#query-per-item-rust-enginesrcrustrulesper_item))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | one statement for all items (`= any($1)`, `eq_any`, `is_in`, `unnest`, `VALUES` rows, `mget`)   |
| `no-regex-compiled-per-call`            | A literal `Regex`, `RegexSet` or `Selector` compiled in a function or method a loop or iterator closure calls, in any file of the run, or written in an iterator closure; lazy statics, caches, set-up functions and functions returning it are left out; inside a loop it is clippy's `regex_creation_in_loops`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | a `static` `LazyLock`                                                                           |
| `no-uncommitted-transaction`            | A transaction of sqlx, tokio-postgres, postgres or rusqlite that writes, where `commit` is never called or a `return Ok` leaves before the first one. Left alone: read-only transactions, `rollback`, a transaction returned or handed on, closure APIs, exits that ask what a statement returned or whether this is a dry run, test code                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `tx.commit()` before the success exit                                                           |
| `no-ignored-failure-in-transaction`     | Report-only: listed, never fails the run (#6001). A statement in a transaction of sqlx, tokio-postgres, postgres, SeaORM, Diesel or diesel-async whose failure is dropped (`let _ =`, `.ok()`, `unwrap_or..`, `if let Ok`) or only logged, when the commit can still be reached and other writes are lost with it; also in a helper that is lent the transaction, in any file of the run. Only for PostgreSQL and the [checked versions](internals/shared/analysis.md#library-behaviours-sharedlibrary-behaviours). Left alone: a failure that is passed on, told to the caller or ends the transaction, statements in a savepoint, a transaction that loses no other write, a transaction kept in a struct, more than one database in the features, test code                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | `?`, or a savepoint (`tx.begin()`) around a statement that may fail                             |
| `failed-read-as-empty`                  | Report-only: listed, never fails the run (#6001). An awaited call named like a read (`get_`, `find_`, `list_`, `load_`, ...) or a query of sqlx, tokio-postgres, postgres, rusqlite, Diesel or SeaORM whose failure becomes an empty answer (`unwrap_or..`, `.ok()`, `is_ok`, `if let Ok`, an `Err` arm), also through up to two helpers in any file of the run, when that skips a removal and the function goes on as if it had run, makes something a second time, or writes the empty value back over the stored one. A log line alone does not count as handling it. Left alone: a failure that is passed on, told to the caller or asked for its kind; `ON CONFLICT`, an upsert, or a unique key in the SQL or the SeaORM migrations of the project that refuses the second row; a write in the PostgreSQL transaction that the failed read cancelled; limits, caches, schema versions, clean-ups of expired things, things that exist once by name, files, locks and parsing, functions that return nothing, test code ([how it works](internals/engine/rust.md#failed-reads-that-look-like-nothing-found-rust-enginesrcrustrulesfailuresas_empty))                                                                              | `?`, or a result that tells "none" from "could not load"                                        |
| `not-found-never-returned`              | Report-only: listed, never fails the run (#6202). The error of a sqlx `execute` that is checked for `sqlx::Error::RowNotFound`, inline or by a function of the project that is handed it and something else (`.map_err(\|e\| map_row_not_found(e, ..))`). `execute` succeeds with no changed rows when no row matches, so that answer is never given. Silent where the function reads `rows_affected`, in test code, and on sqlx outside 0.5 to 0.9                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `no-formatted-sql-query`                | A value put between the quotes of an SQL string with `format!`, `+` or `push_str`, in a query of sqlx, tokio-postgres, postgres, deadpool-postgres, rusqlite or diesel. Left alone: numbers, constants, literal lists, generated ids, table and column names, catalog queries, JSON paths, a value checked or with its quotes doubled before, or named as escaped, a value whose type is not known to be text, test code. One value per statement is reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | a bound parameter, or doubled quotes where the statement takes none                             |
| `no-axum-path-syntax-mismatch`          | A literal path of `route`, `route_service`, `nest` or `nest_service` on an axum `Router` with `/:id` or `/*rest` under axum 0.8 and later, or `/{id}` or `/{*rest}` under axum 0.7 and earlier. Left alone: a version the manifest does not give, two axum versions in one package, a file that calls `without_v07_checks`, a router that comes from a field or a function, a wildcard in `nest`, which no version takes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | the form of the axum version in `Cargo.toml`                                                    |
| `no-unbounded-input-allocation`         | `with_capacity`, `vec![x; n]`, `resize` or `reserve` sized by a 32 or 64 bit number decoded from input in the same function. Passes when the number, or one computed from it, is first compared (not with 0), given to `min`, `clamp`, `contains`, `filter`, an assertion, a `helper(n)?;` statement or a function named like a check (check, valid, limit, bound, verify, ensure, guard), or narrowed to 8 or 16 bits                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | a limit checked before the allocation                                                           |
| `no-unused-public-item`                 | Report-only: listed, never fails the run. A `pub` function, type, trait, constant or static in the library of a package with `publish = false`, whose name nothing else in the git repository writes: code, tests, doc examples, build scripts, templates, guides and other languages all count as a use, in any writing style outside Rust (`getUser` for `get_user`); a line that is only a comment and nitpicker's own reports do not. Left alone: published packages, items with an attribute or derive a macro may act on, `extern` functions, names a macro such as `paste!` may build, three or more constants of one type in a module, generated files, vendored code, `allow(dead_code)` on the item, its file, a module around it or in `[lints]`, and a repository with a submodule that is not checked out. An item only another repository uses needs an exception                                                                                                                                                                                                                                                                                                                                                        | the item deleted                                                                                |
| `no-dangling-raw-pointer`               | Not run by the preset yet (#3992). `as_ptr` or `as_mut_ptr` of a `Vec`, `String`, `VecDeque` or `BytesMut` read or written after a growing call, a reassignment or `drop`. Left alone: moves, `truncate` and `clear`, room reserved before the pointer                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | the pointer taken after the last change                                                         |
| `no-lock-taken-twice`                   | A `Mutex` or `RwLock` field of `self` (std, parking_lot, tokio) locked again while a guard of it that a `let` or `if let` holds is alive: in the same function, or in a method called on `self`, through any number of such calls. Left alone: a read under a read, a guard dropped, moved or handed on before, closures and spawned tasks, `try_lock`, `ReentrantMutex`, a field whose type is not known, a method declared twice, a statement under `#[cfg]`, test code, and a second lock that may depend on what the caller passes (a `bool`, `Option`, enum or literal argument) or on a field that caller and method both test                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | drop the guard first, or pass the locked value down                                             |
| `no-opposite-lock-order`                | Two methods of one type, or two runs of one method, that take the same two `Mutex` or `RwLock` fields of `self` (std, parking_lot, tokio) in opposite orders: the second lock while the guard of the first, held by a `let` or `if let`, is alive, in the method itself or through calls on `self`. Reported once per method, on the side that fewer methods use. Left alone: a method that takes `&mut self` or `self`, or a private one that only such methods call; a lock that both sides only read; a third lock that both hold around the two, also when every caller of a private method holds it; methods named `init`, `init_...` or `initialize...` and GStreamer `start` and `stop`; methods under different `#[cfg]`; files that name `web_sys::`, `js_sys::` or `wasm_bindgen::`; and what `no-lock-taken-twice` leaves alone. Not seen: orders across two types, and two methods that run one after the other by design                                                                                                                                                                                                                                                                                                  | one order for the two locks everywhere, or the first guard dropped before the second lock       |
| `no-blocking-call-in-async`             | `std::thread::sleep`, or `output`, `status`, `wait` or `wait_with_output` of a `std::process::Command`, directly in async code of a package that uses Tokio. Left alone: `#[tokio::main]` and `block_on` bodies, tests, functions that print to the terminal, a child that is killed or polled, folders named like `bin`, `cli`, `cmd`, `commands` (unless the package uses Tauri), `examples` or `xtask`. Not seen: calls inside a sync helper or closure, and a `Command` taken as a parameter or from a field                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `tokio::time::sleep`, `tokio::process::Command`, `spawn_blocking`                               |
| `no-unflushed-async-writer`             | A `tokio::fs::File`, or a Tokio `BufWriter` or `BufStream`, written and then dropped with no `flush`, `shutdown`, `sync_all`, `sync_data`, `into_std` or `tokio::io::copy` after the last write. Left alone: writers passed on, returned, read or moved with `seek`, endless loops, tests. A `flush` on only some paths counts                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | `flush().await?` after the last write                                                           |
| `no-cancel-unsafe-select-in-loop`       | A `tokio::select!` in a loop where one branch calls `read_exact`, `read_to_end`, `read_to_string`, `read_line`, `write_all` or a multi-byte read such as `read_u16`, or an async helper that does, on a stream that outlives the turn. Left alone: every other branch leaves the loop or gives the `select!` a constant such as `None`, and `read_to_end` into a buffer that is kept                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | the future pinned outside the loop, a reading task with a channel, or `read_buf`                |
| `no-silent-error-drop`                  | Report-only: listed, never fails the run. The error of `fs::write`, `rename`, `copy` or `hard_link`, of writing to a `File` (also through a `BufWriter`), of a `Command`, or of a project function returning a `Result`, dropped by `let _ =`, `.ok();`, a default, `drop`, an empty failure branch, `.or_else(\|_\| Ok(()))` or a task nobody keeps. Left alone: an error that is logged or passed on, an `Err` arm naming the expected error, channel sends, terminal output, removing a file, creating a folder, `Drop`, a panic hook, a branch that returns another error, a step after the failure that led there was logged as an error or a warning, a project function that only sends, or only removes files or folders, or logs or stores (in a list named for failures) the failure on every path that returns an error, a function that only sets a value once, a function that only writes to the writer it gets when that is the terminal, a chat reply (a project function named `reply`, `reply_*`, `say`, `send_reply`, `send_msg` or `send_message`, with a room, a chat, a channel id or a channel of a chat library in its parameters or type), library calls, tests and fuzz code (`fuzz_targets/`, `fuzzing.rs`) | `?`, or log it                                                                                  |
| `no-unbuffered-file-io`                 | Report-only: listed, never fails the run. A `std::fs::File` or `tokio::fs::File` (also from `OpenOptions`, `fs_err`, `tempfile`, a parameter or a field of `self`) written in a loop with `write!`, `writeln!`, `write_all` of small text or bytes or `byteorder`, read in a loop into an array of up to 512 bytes, or given to `serde_json`, `bincode`, `ciborium` or `rmp_serde`, also through a project function. One finding per file. Left alone: a buffer or compressor in between, blocks of unknown size, a few fixed items, loops that wait, a flush or sync after every record, a write that a `return` or `break` follows, a single number or empty value given to a serializer, seeks, reads from a `&mut File` parameter, files under `/sys`, `/proc` and `/dev`, tests                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `BufWriter` with a `flush()` after the last write, or `BufReader`                               |
| `no-http-client-per-call`               | Report-only: listed, never fails the run. A `reqwest` or `ureq` client, or `reqwest::get` and the `ureq` shortcuts, built and used on every pass of a loop, in an iterator or stream closure, in an axum or actix handler, in a `&self` method, or in a project function one of these calls. Left alone: a client that is stored, returned to code that keeps it or kept in a `LazyLock` or `OnceLock`, constructors, `main`, command types, methods that take `self`, settings from a parameter or the item, cookie stores, a few fixed items, loops that stop at the first success or wait for one answer, methods whose only callers are start-up, sign-in or download code, a struct that is given a client (`no-bypassed-collaborator`) and tests                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Build the client once and use that one                                                          |

The rules run when the engine binary is there (the published package carries it for the common
platforms). Without it, or with `NITPICKER_ENGINE=off`, they are skipped without a notice. A file
the engine cannot read fails the step. Findings of `no-unused-public-item`,
`no-ignored-failure-in-transaction`, `failed-read-as-empty`, `not-found-never-returned`, `no-silent-error-drop`, `no-unbuffered-file-io` and `no-http-client-per-call` are
report-only; those of the other rules fail the run.

## Exceptions

An exception names a finding as it is printed, with a reason:

```json
{
  "preset": "rust",
  "exceptions": [
    {
      "rule": "clippy/print_stdout",
      "paths": ["src/report.rs"],
      "reason": "the report module is the CLI's output writer"
    }
  ]
}
```

`clippy/<lint>` and `rustc/<lint>` take the lint name as clippy and rustc print it, with
underscores; `cargo-deny/<code>` takes cargo-deny's code. The shared rules (`file-lines-limit`, `line-length-limit`, `folder-files-limit` and
the rest) are named on their own. An `#[allow(...)]` in the code works too, and must carry a
`reason`. `rustfmt/format` and `build/compile-error` take no exception: format the file or fix
the build.

## Config keys

The preset reads `thresholds` (`fileLines`, `testFileLines`, `lineLength`, `folderFiles`,
`crapLimit`, `unitTestSeconds`, `integrationTestSeconds`), `exclude`, `exceptions`,
`legacyInventory`, `disable` and `analyzerTimeoutMinutes`. It has no
`tools` entries and no `rust` settings yet. Of `layout` it takes only `sharedRoots` and
`featureRoots`, for the [feature boundary rules](#feature-boundaries). Its other keys, `react` and
`i18n` are errors with `"preset": "rust"`.

## Known limits

- The shared guard and design rules do not run for Rust yet (#3383).
- A workspace member outside the workspace folder (`members = ["../shared"]`) is not a project, and a
  folder that is both a member and a package with TypeScript or JavaScript sources runs as the
  latter. List such a folder in `projects` with `"preset": "rust"`.

- cargo-nextest makes an empty `target/nextest/` folder in the project, even though the build goes
  to nitpicker's own folder.
- The test console check (output a passing test prints) does not run for Rust yet.
- A test's time is found at its function by the last part of its name; two test functions of the
  same name in different files are told apart only by the first one found.

- Test regions inside a file are found by their rustfmt layout: a test module or function whose
  closing brace is not at the indentation of its opening line, or that is written on one line, is
  counted as production code.
- A print in a module of a binary other than its root file is reported; only the root files of
  binaries, examples and build scripts may print.
- clippy and rustc findings have no entries in the rule reference yet; their labels come from a table by
  clippy group (`clippy::correctness` is `bug`, `clippy::perf` is `performance`, and so on).
- `no-skipped-pool-settings` reads a pool's settings from one builder chain
  (`ThreadPoolBuilder::new().stack_size(..).build()`); settings set on a builder in other statements
  are not seen.
- `no-unchecked-byte-slice` knows a field holds text by its name in any struct of the file.
