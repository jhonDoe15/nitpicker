# Rust preset

Status: the preset base (ticket #3375): the build, the format check, clippy with the preset's lint
set, the compiler's own warnings and the file limits. Tests, coverage, mutation testing, dependency
checks and nitpicker's own Rust rules come in the later slices of the Rust plan (#3384), listed
under [Remaining slices](#remaining-slices).

The Rust preset gates a Cargo package or workspace with the same differential gate as the other
presets: run the tools on the merge base and on head, turn each report into findings, and fail only
on new enforceable findings.

Rust already settles a lot: rustfmt fixes the layout, the compiler rejects most unsafe sharing and
unhandled cases, and clippy ships with the toolchain. What is left open is which of several
equivalent forms to write, how failures are handled (`unwrap()`, `expect()`, `let _ =`), and what
debugging leftovers reach the main branch. The preset turns on the clippy lints that settle those
choices instead of writing rules of its own.

## Selection

`"preset": "rust"` in `nitpicker.config.json`. Like `go`, `java` and `python` it is never picked
silently: a project without a `preset` whose source roots hold no TypeScript or JavaScript but that
has a `Cargo.toml` stops with a config error naming the preset to set.

The project root is a folder with a `Cargo.toml`: one package, or a workspace. At the root of a
workspace the preset checks every member (`--workspace`); in a member's folder it checks that
package only.

The project provides the toolchain: `cargo`, `cargo clippy` and `cargo fmt` must work in the
project folder, so a `rust-toolchain.toml` picks the version as it does for your own builds. The
preset installs nothing. A missing `cargo` or a missing component is a tool error that names the
command to run, such as `rustup component add clippy`.

## How it works

For each snapshot (the merge base and head) the analyzer runs:

1. `cargo metadata --no-deps` to find the workspace root and its packages.
2. `cargo fmt --check` (with `--all` at a workspace root), which follows the project's own
   `rustfmt.toml` or `.rustfmt.toml`.
3. One build: `cargo clippy --all-targets --keep-going --message-format=json` with the preset's
   lint flags after `--`. Its compile errors, rustc warnings and clippy lints all come from this one
   run, so the code is checked once, not once for `cargo check` and again for clippy.
4. The file limits over every `.rs` file under the project root, except `target/`.

Builds go to a `nitpicker` folder inside the one that `CARGO_TARGET_DIR` names when the project sets
it, and otherwise to one folder per project under `~/.cache/nitpicker/cargo-target/`, so nothing is
written into the project. The merge base and head each get their own subfolder, reused from run to
run: Cargo decides freshness by file times, and a shared folder could replay the other snapshot's
diagnostics for workspace members.

## What runs

| Check              | Tool                      | Finding                        |
| ------------------ | ------------------------- | ------------------------------ |
| Format             | rustfmt (`cargo fmt`)     | `rustfmt/format`               |
| Build              | the clippy build (rustc)  | `build/compile-error`          |
| Compiler warnings  | rustc, through the build  | `rustc/<lint>`                 |
| Lints              | clippy, through the build | `clippy/<lint>`                |
| File lines         | nitpicker                 | `structure/file-lines-limit`   |
| Line length        | nitpicker                 | `structure/line-length-limit`  |
| Files in a folder  | nitpicker                 | `structure/folder-files-limit` |
| Repository hygiene | nitpicker (every preset)  | `repository-hygiene/<rule>`    |

## Format check

`cargo fmt --check` lists the files rustfmt would change; each one is a `rustfmt/format` finding.
The project's `rustfmt.toml` always applies: the preset has no formatter settings of its own. A
file that does not parse is left to the build, which reports it as a compile error.

`nitpicker --fix` formats the changed `.rs` files with `rustfmt`, from each file's folder so the
project's `rustfmt.toml` is found, and with the edition of the package the file belongs to.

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

| Lint                                  | Why it is off                                                                                        |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `doc_markdown`                        | Only asks for backticks around words in doc comments; it is about how docs render, not code          |
| `doc_comment_double_space_linebreaks` | Only restates how a doc comment line break is written, which rustfmt and the doc renderer own        |
| `unnecessary_trailing_comma`          | A trailing comma is layout, and rustfmt owns layout                                                  |
| `large_digit_groups`                  | Only restates how a number literal is grouped with underscores                                       |
| `unreadable_literal`                  | Only restates how a number literal is grouped with underscores                                       |
| `too_many_lines`                      | Function size is nitpicker's own function-lines-limit, so clippy's longer limit would only repeat it |

### Restriction lints turned on

Clippy's restriction group is off by default because each lint forbids something that is sometimes
fine. The preset turns on the ones that pick one way of doing a thing:

| Lint                              | Why it is on                                                                                        | Where                |
| --------------------------------- | --------------------------------------------------------------------------------------------------- | -------------------- |
| `let_underscore_must_use`         | `let _ = value_that_must_be_used();` drops a result silently; handle it or say why with `.ok()`     | everywhere           |
| `unwrap_used`                     | `unwrap()` panics without saying why; return the error, or use `expect` only where a test may panic | outside tests        |
| `expect_used`                     | Production code returns errors instead of panicking; tests may panic, so tests are left alone       | outside tests        |
| `dbg_macro`                       | `dbg!` is a debugging aid that should not be committed                                              | everywhere           |
| `todo`                            | `todo!()` is unfinished code that panics when it runs                                               | everywhere           |
| `print_stdout`                    | Printing belongs to a binary's entry point; library code returns values or logs through the caller  | outside entry points |
| `print_stderr`                    | Printing belongs to a binary's entry point; library code returns errors or logs through the caller  | outside entry points |
| `mem_forget`                      | `mem::forget` leaks; use `ManuallyDrop` when skipping a destructor is the point                     | everywhere           |
| `allow_attributes_without_reason` | An `#[allow]` must carry `reason = "..."` so the next reader knows why the lint is wrong here       | everywhere           |

"Tests" are files under `tests/` and `benches/`, files named `test.rs` or `tests.rs` or ending in
`_test.rs` or `_tests.rs`, modules under `#[cfg(test)]` or `#[cfg(all(test, ...))]`, and functions
under `#[test]`, `#[<path>::test(...)]` or `#[rstest]` (found by their rustfmt layout). "Entry points" are
the root file of a binary, an example and a build script (`src/main.rs`, `src/bin/*.rs`,
`examples/*.rs`, `build.rs`); their other modules are held to the rule like library code.

### Compiler warnings

The warnings rustc gives by default (`unused_variables`, `dead_code`, `unused_must_use` and the
rest) come from the same build and are `rustc/<lint>` findings. The preset adds no rustc lints of
its own.

## File limits

The shared limits, with Rust's test layout:

- At most 300 production lines in a file (`thresholds.fileLines`). Lines of `#[cfg(test)]` modules
  and `#[test]` functions do not count toward it; a file with inline tests is also held to 500
  lines in total (`thresholds.testFileLines`).
- At most 500 lines in a test file under `tests/` or `benches/` (`thresholds.testFileLines`).
- Lines of at most 120 characters (`thresholds.lineLength`); string literal text and URLs do not
  count.
- At most 6 source files, and 6 test files, directly in one folder (`thresholds.folderFiles`).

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
underscores. The shared rules (`file-lines-limit`, `line-length-limit`, `folder-files-limit` and
the rest) are named on their own. An `#[allow(...)]` in the code works too, and must carry a
`reason`. `rustfmt/format` and `build/compile-error` take no exception: format the file or fix
the build.

## Config keys

The preset reads `thresholds` (`fileLines`, `testFileLines`, `lineLength`, `folderFiles`),
`exclude`, `exceptions`, `legacyInventory`, `disable` and `analyzerTimeoutMinutes`. It has no
`tools` entries and no `rust` settings yet. The TypeScript layout keys (`layout`, `react`, `i18n`)
are an error with `"preset": "rust"`.

## Remaining slices

Each is a ticket of the Rust plan (#3384):

- Tests, coverage, CRAP and mutation testing (cargo-nextest, cargo-llvm-cov, cargo-mutants): #3376.
- Dependency checks (cargo-deny, cargo-machete): #3377.
- Rust on nitpicker's own engine (function and type limits, duplicates, custom rules with
  `language: rust`): #3378.
- nitpicker's own Rust rules: #3379, #3380 and #3381.
- The shared guard and design rules for Rust: #3383.

## Known limits

- A Cargo workspace is one project. Listing its members as separate `projects` of a monorepo
  config works only when each member folder is named on its own; a `Cargo.toml` `[workspace]` is
  not expanded into members the way a pnpm or uv workspace is.
- Test regions inside a file are found by their rustfmt layout: a test module or function whose
  closing brace is not at the indentation of its opening line, or that is written on one line, is
  counted as production code.
- A print in a module of a binary other than its root file is reported; only the root files of
  binaries, examples and build scripts may print.
- Rust findings have no entries in the rule reference yet; their labels come from a table by
  clippy group (`clippy::correctness` is `bug`, `clippy::perf` is `performance`, and so on).
