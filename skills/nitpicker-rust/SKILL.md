---
name: nitpicker-rust
description: Use before writing or changing Rust code in a project that runs nitpicker with the rust preset, so the code follows nitpicker's one allowed style and passes `npx nitpicker` on the first run.
---

# nitpicker for Rust

Written for nitpicker 0.1.0-rc.5. If `npx nitpicker --version` prints another version, reinstall
this skill with the command `npx nitpicker init` prints.

nitpicker allows one way to write each construct. Write it that way from the start; the gate is a
backstop. It fails only on findings your change adds, so leave code the task doesn't need alone.

If your change edits a function, type, file or module that existed before it, read
[editing-existing-code.md](editing-existing-code.md) before you edit.

## Check one file or folder

To look at one file or folder, for example before you change it, pass its path: `npx nitpicker --all
src/orders` lists every finding in it, and `npx nitpicker src/orders/order.rs` gates only your
change to that file. Paths are read from the current folder. The analysis still covers the whole
project, so it takes as long as a full run; finish with the plain run below.

## Finish with the gate

While you iterate, run `npx nitpicker --quick`: it skips the tests and the checks built on them;
read the printed skipped list for what it left out. `--analyzer <name>` runs one analyzer only,
which is faster still. A run narrowed with `--quick` or `--analyzer` is never a pass: finish with
the full run below, without them. To focus on one kind of finding, add `--label <label>`
(repeatable; `performance`, `bug`, `simplification`, `maintainability` and more,
`npx nitpicker --help` lists them): it runs only the checks that can report it and lists only those
findings. A focused run is never a pass either: the summary says `Only findings labeled ...`; finish
without `--label`.

1. Run the project's tests first (`cargo nextest run --workspace` when cargo-nextest is installed,
   else `cargo test --workspace`): the gate runs them too, under coverage, and a failing test fails
   the gate.
2. When the change is complete, run `npx nitpicker --fix` as a background command you wait on,
   without a pipe: you need its exit code. Wait for it: do not start a second run or kill it. It
   first formats the changed `.rs` files with rustfmt and the project's `rustfmt.toml`, and lists
   the rewritten ones under "Fixed files:". Then it runs `cargo fmt --check`, one `cargo clippy`
   build with the preset's lint set, its own file limits, the tests under `cargo llvm-cov`,
   `cargo deny check` and `cargo machete` on the merge base and on head, and `cargo mutants` on the
   lines you changed, with the toolchain on the `PATH`. It takes minutes and prints a progress line
   for each slow analyzer. To look at the fixes first, run `npx nitpicker --fix --dry-run`: it
   changes no file and writes `fix.patch` and `fixes.json` to the output folder.
3. Act on the exit code:
   - 0: done, unless you narrowed the run with `--analyzer`, `--quick` or `--label`: the summary
     then says `Ran only: ...`, `Only findings labeled ...` or names the skipped checks, and you run
     the gate again without them before you finish.
   - 1: fix the failing tests the summary leads with, every new finding (printed as
     `<tool>/<rule> <path>:<line>`) and any tool error listed below them. Re-read the files `--fix`
     changed before editing them. Then rerun.
   - 2: no new findings, but a tool failed. Fix the cause it names (usually `cargo metadata` failing
     on a broken `Cargo.toml`, clippy or rustfmt missing (`rustup component add clippy rustfmt`), or
     a cargo tool missing, whose install command the message names, such as
     `cargo install cargo-llvm-cov --locked`) and rerun. Exit 2 is never a pass. If it says another
     run is in progress, wait for that run; never kill it. When the message links to
     [troubleshooting](https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md),
     the fix is there.

   The summary lists findings by file and function. If it leaves some out, print the rest of a file
   with `npx nitpicker show --path <file>`. If the console output is cut off, read
   `reports/quality/diff/report.txt`, then `new-findings.json` and `tool-errors.json` in the same
   folder.

   A note such as `Note: 1 existing lint finding in edited code (not failing, no more than before)`
   or a "Touched, still over limit" list names held findings in code you edited. It never fails the
   run: leave that code alone.

4. Never suppress: no `#[allow(...)]` added to get past a finding (one that is right needs
   `reason = "..."` and a human's yes), `#![allow]` on a crate or module, `#[cfg(test)]` around
   production code, config `exclude`/`exceptions`, legacy entries, or weakened tests (`#[ignore]`
   added to get past a failure). If a finding seems wrong, stop and ask.
5. Code that is right despite a rule: in the full report, a finding message may end with the
   `exceptions` entry that would accept it
   (`If this is intended, add {...} to "exceptions" in nitpicker.config.json.`). That entry is for a
   human reviewer. Never add one, and never fill in its `reason`, to get past the gate: stop and ask
   a human, and quote the finding with its entry.

Before you change code other crates use, or fix a bug, read
[beyond-the-gate.md](beyond-the-gate.md).

To learn why a rule is on and what form it allows before you write or change code, run
`npx nitpicker explain <tool/rule>` with the name a finding prints, or read the
[rule reference](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md).
`npx nitpicker rules` lists the rules of this project's preset.

## Write it this way

- The gate runs clippy with `clippy::all` and `clippy::pedantic` (minus a few it turns off, such as
  `must_use_candidate`) on the command line, over the project's own `[lints]` table. Write code that
  is clean under both.
- Outside tests, no `.unwrap()` or `.expect(...)`: return a `Result` and use `?`, or handle the
  `None`/`Err` case. Inside `#[cfg(test)]` modules, `#[test]` functions and `tests/` they are fine.
- No `println!`, `eprintln!` or `print!` outside the root file of a binary, an example or
  `build.rs`: return the text, or write to a `Write` the caller passes in.
- In a library crate, write `pub` only on what code outside the crate can reach; everything else is
  `pub(crate)` or `pub(super)` (rustc's `unreachable_pub`).
- No `dbg!`, `todo!`, `std::mem::forget`, and no `let _ = f();` on a `#[must_use]` value.
- An `#[allow(...)]` needs `reason = "..."`, and only a human may add one.
- Files: at most 300 production lines (tests in the same file count separately, 500 in total), 120
  characters a line, 6 `.rs` files directly in a folder. Split a long file into a module folder.
- A folder under `features/` is one feature: use it only through its root module or a module
  directly under it, never make two features use each other, and keep `shared/` free of features.
- A condition that an earlier guard already decides, or that has a shorter form, is reported
  (`structure/decided-condition`, `structure/shorter-condition`). Fix the condition.
- `structure/shallow-module` (report-only) names a module whose `pub` items mostly hand their
  arguments on to another layer. Do not add such a forwarding module.
- `structure/repeated-policy-decision` (report-only) names variants of one enum that two files treat as one case.
  Give the enum one function that answers it.
- `structure/repeated-condition` names one `&&` or `||` condition on a type of the project that two
  files write. Give the type one method that answers it, or call the method the message names.
- `structure/caller-protocol` (report-only) names three or more changing or consuming calls in a row on one value that three
  callers repeat. Give the type one method that runs them.
- `structure/repeated-format` (report-only) names a regex written in two files. Define it once.
- `rust-rules/no-unused-public-item` (report-only) names a `pub` item of an unpublished library that nothing else in the
  repository writes. Delete it, unless another repository uses it.
- `structure/second-library` (report-only) names a second crate for one job, such as `ureq` beside
  `reqwest`. Use the one the crate already uses.
- A compile error is a finding (`build/compile-error`): the gate never passes a crate that does not
  build.
- Name the version of a test container, `GenericImage::new("redis", "7.4")`, never `latest`
  (`rust-rules/no-moving-image-in-tests`).
- Check the status of a `reqwest` answer before you decode it: `.send().await?.error_for_status()?.json().await?`
  (`rust-rules/no-unchecked-response-json`).
- Bind values in SQL (`$1`, `?1`), never put them between quotes with `format!`. Where a statement takes no
  parameters (`CREATE ROLE ... PASSWORD`), double the quotes: `value.replace('\'', "''")` (`rust-rules/no-formatted-sql-query`).
- Write axum paths for the version in `Cargo.toml`: `/{id}` and `/{*rest}` from 0.8 on, `/:id` and `/*rest` before
  (`rust-rules/no-axum-path-syntax-mismatch`).
- A test that runs git in a temporary repository removes git's variables first: `env_remove("GIT_DIR")`,
  `GIT_INDEX_FILE`, `GIT_WORK_TREE` and the others of `git rev-parse --local-env-vars`. Under a git
  hook they point git at your own repository (`rust-rules/no-inherited-git-environment-in-tests`).
- Test what you change: a function no test runs, or a line of it no test reaches, is a
  `coverage/changed-branch-coverage` finding, and a mutant of a changed line that no test catches
  (a body replaced by a default value, an operator swapped) is `mutation/mutant-survived`. Assert on
  the values your code returns, not only that it runs.
- Dependencies: a new crate with a RustSec advisory, a yanked version, a git source, or a second
  version of a crate already in the tree fails (`cargo-deny/<code>`), and so does a dependency no
  code uses (`dependencies/unused-dependency`). Add only crates the code uses, from crates.io.
