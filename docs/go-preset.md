# Go preset

Status: slices GO1 (ticket #414), GO5 (ticket #418) and GO7 (ticket #433) implemented, the first
four parts of slice GO2 (#415): staticcheck, errcheck, modernize, the extra `golang.org/x/tools`
passes, gosec, revive and the first catalog linters, and slice GO3 (#416): nitpicker's own rules
for errors, concurrency, package state, design and I/O. The remaining slices are listed under
[Remaining slices](#remaining-slices).

The Go preset gates a Go module (`go.mod` at the project root) with the same differential gate as
the other presets: run the tools on the merge base and on head, turn each report into findings,
and fail only on new enforceable findings.

Go already settles more than most languages: gofmt fixes the layout, the compiler rejects unused
imports and variables, and `go vet` ships with the toolchain. A condition must be a `bool`, so
`if count {` cannot hide a zero; the TypeScript and Python presets report that slip as
`nitpicker/strict-boolean-expressions` and `number-truthiness`, and the same for an optional string
or boolean (`nitpicker/no-presence-truthiness`, `presence-truthiness`), which Go cannot write. What is left open is how a function
is shaped, how errors are handled, which of several equivalent forms to write, how tests are
written, and the mistakes `go vet` does not look for. The preset is smaller than the others, and
its later slices add the linters and one-way rules for that remaining room.

## Selection

`"preset": "go"` in `nitpicker.config.json`. Like `java` and `python` it is never picked
silently: a project without a `preset` whose source roots hold no TypeScript or JavaScript but
that has a `go.mod` stops with a config error naming the preset to set.

The project provides Go on the `PATH` (`go version` must work). Its `GOTOOLCHAIN`, `GOFLAGS`,
`GOPROXY` and other Go settings apply. `GOFLAGS` is read with `go env GOFLAGS`, so a value set with
`go env -w` counts too, and nitpicker adds only `-buildvcs=false` to it, because a snapshot is not
always a git checkout. A missing toolchain is a `go/go-missing` tool error (exit 2), not a crash.

The pinned gofumpt and goimports need Go 1.26 or later to build, and the lint program Go 1.27
(see [How it works](#how-it-works)). An older `go` with the default `GOTOOLCHAIN=auto` downloads
that toolchain for the build; with `GOTOOLCHAIN=local` the build fails as a
`go/go-tool-install-failed` tool error (`go/go-lint-build-failed` for the lint program). A project
that pins the formatter with a `tool` directive runs its own version instead.

`npx nitpicker init` in a module writes that config. With `--ci github` it also writes a workflow
that sets up Go from `go.mod` (`actions/setup-go`, which takes the `toolchain` line over the `go`
line) and then sets `GOTOOLCHAIN=auto`, since `actions/setup-go` leaves it at `local` and the
build of the lint program could not fetch a newer Go.

## How it works

```
node core/cli.mjs go-analyzer --project-root <snapshot>   (per snapshot)
  -> go version                                   toolchain check
  -> inspect <module root> inspect.json           structure metrics (languages/go/inspect)
  -> <formatter> -l <files>                        format check, one per formatter
  -> go vet -json ./...                            compile errors and vet diagnostics
  -> lint ./...                                    staticcheck, errcheck, modernize, gosec, revive, catalog
                                                   linters, go-rules (languages/go/lint)
  -> go test -vet=off -json -race -covermode=atomic -coverpkg=./... -coverprofile=coverage.out ./...
  -> jscpd --format go (plain, then over renamed sources)  duplicates
  -> go mod tidy -diff                             unused and unlisted requirements
  -> deadcode -json ./...                          unreachable functions (modules with a main package)
  -> readGoFindings -> applyFindingPolicy -> compareFindings(base, head)

node core/cli.mjs go-analyzer --part mutation --project-root <snapshot>   (head only, after go)
  -> inspect mutants <module root> targets.json mutants.json      mutants of the changed lines
  -> go test -json -covermode=atomic -coverpkg=./... ./...         baseline, coverage, timings
  -> go test -json -failfast -overlay=<mutant> <test packages>     once per mutant
```

The analyzer runs as a `nitpicker` subcommand, the way the repository-hygiene analyzer does,
instead of a separate runner script (`languages/go/adapters/go-runner.mts`). The consumer project
is not edited and nothing is added to its `go.mod`.

**Tools.** The pinned versions live in one map (`languages/go/adapters/execution/go-tools.mts`):
gofumpt v0.12.0, and goimports and deadcode from golang.org/x/tools v0.52.0 (BSD-3-Clause). Each is built once per version
into the nitpicker cache folder (`$XDG_CACHE_HOME/nitpicker`, else `~/.cache/nitpicker`) with
`go install <module>@<version>`, from a neutral working folder with `GOWORK=off`, so a vendored or
workspace project does not change how they build. A `tool` directive in the project's `go.mod` for
the same module runs `go tool <module>` instead, so the project's pin wins. gofmt comes with the
toolchain (`$(go env GOROOT)/bin/gofmt`) and runs without `-s`, as `go fmt` does.

**Metrics program.** `languages/go/inspect` is a small Go program on the standard library only
(`go/parser`, `go/ast`), built the same way into the cache under a hash of its sources. It lists the
module's files and measures every function, function literal and type. It also lists each file's
top-level declarations and the names it uses, which the duplicates, coupling and dead-code checks
read (see [Facts](#facts)). golangci-lint is not used:
it is GPL-3.0 licensed, so the preset runs the permissively licensed tools it bundles directly
(slice GO2).

**Lint program.** `languages/go/lint` is a second Go program that loads the module's packages once
(`golang.org/x/tools/go/packages`, test files included) and runs every linter in
[Linters](#linters) over them. Its module pins staticcheck 2026.2.2 (`honnef.co/go/tools` v0.8.2,
MIT), errcheck v1.30.0 (MIT), gosec v2.30.0 (Apache-2.0, with its MIT-licensed `zxcvbn-go`) and
`golang.org/x/tools` v0.52.0 (BSD-3-Clause) in its `go.sum`, and
it needs Go 1.27 to build: with an older `go` and the default `GOTOOLCHAIN=auto` the build downloads
Go 1.27, and with `GOTOOLCHAIN=local` it fails as a `go/go-lint-build-failed` tool error. When the
project's own toolchain (`go env GOVERSION`) is newer than Go 1.27, the program is built with that
toolchain, so its type checker reads every language feature the project may use. It is built once
per source hash and toolchain into the nitpicker cache.

## What runs

| Check                  | Tool                       | Finding                                                                                                  |
| ---------------------- | -------------------------- | -------------------------------------------------------------------------------------------------------- |
| Format                 | gofmt, gofumpt, goimports  | `<formatter>/format`, one per file                                                                       |
| Compile errors         | `go vet`                   | `build/compile-error` at the position the compiler names                                                 |
| Vet                    | `go vet` (all analyzers)   | `vet/<analyzer>`, for example `vet/printf`                                                               |
| More vet passes        | lint program               | `vet/<analyzer>`, for example `vet/nilness`                                                              |
| staticcheck            | lint program               | `staticcheck/<check>`, for example `staticcheck/SA4006`                                                  |
| Unchecked errors       | lint program (errcheck)    | `errcheck/unchecked`                                                                                     |
| Modern forms           | lint program (modernize)   | `modernize/<analyzer>`, for example `modernize/rangeint`                                                 |
| Security               | lint program (gosec)       | `gosec/<rule>`, for example `gosec/G404`                                                                 |
| Own one-way rules      | lint program (go-rules)    | `go-rules/<rule>`, for example `go-rules/panic-for-failure`                                              |
| Failing tests          | `go test -json`            | `tests/tests-failed` tool error quoting each failure                                                     |
| Data races             | `go test -race`            | `race/data-race`, one per pair of conflicting functions                                                  |
| No tests ran           | `go test -json`            | `tests/no-tests-ran`                                                                                     |
| Slow tests             | `go test -json`            | `test-runtime/slow-test`                                                                                 |
| Branch coverage        | coverage profile           | `coverage/changed-branch-coverage`                                                                       |
| CRAP                   | coverage profile           | `crap/crap-score-limit`, `crap/crap-coverage-unknown`                                                    |
| Mutation testing       | metrics program, `go test` | `mutation/mutant-survived`, `mutation/mutant-nocoverage`, `mutation/mutant-timeout`                      |
| Function limits        | metrics program            | `structure/function-*-limit`                                                                             |
| Type limits            | metrics program            | `structure/class-methods-limit`, `class-fields-limit`                                                    |
| File and folder limits | metrics program            | `file-lines-limit`, `line-length-limit`, `folder-files-limit`, `folder-depth-limit`                      |
| Duplicates             | jscpd, renamed-clone pass  | `duplicates/duplicate-clone`                                                                             |
| Package coupling       | metrics program            | `coupling/stability-direction`                                                                           |
| Feature layout         | metrics program            | `facts/shared-used-by-one-feature`, `feature-internal-import`, `shared-imports-feature`, `feature-cycle` |
| Domain boundaries      | metrics program            | `coupling/domain-imports-adapter`, `domain-imports-io`, `-client`, `-logger`, `-random`                  |
| Test-only code         | metrics program            | `facts/test-only-export`                                                                                 |
| Conditions and copies  | tree-sitter Go trees, Z3   | `facts/decided-condition`, `facts/duplicate-branch`, `facts/near-duplicate`                              |
| Tests without product  | metrics program            | `test-runtime/no-production-runtime`                                                                     |
| Unset optional inputs  | lint program (go-rules)    | `structure/unused-option`                                                                                |
| Entry-point bypass     | metrics program            | `entry-points/public-alternative-bypass`                                                                 |
| Unreachable code       | `deadcode`                 | `deadcode/unreachable-func`                                                                              |
| Module requirements    | `go mod tidy -diff`        | `dependencies/unused-dependency`, `dependencies/unlisted-dependency`                                     |
| Repository hygiene     | shared                     | committed secrets, binaries, build output, large files                                                   |

## Format check: following the project

gofmt, gofumpt and goimports are all common, and none is wrong, so the preset runs the one the
project uses and never flags the choice. The first signal found decides:

1. `"go": { "formatters": ["gofumpt", "goimports"] }` in `nitpicker.config.json`.
2. `tool` directives in `go.mod` for `mvdan.cc/gofumpt` or `golang.org/x/tools/cmd/goimports`.
3. The `formatters.enable` list (golangci-lint v2) or `linters.enable` list (v1) of a
   `.golangci.yml`, `.golangci.yaml`, `.golangci.toml` or `.golangci.json`. Reading that file is
   not running golangci-lint. A file that does not parse is a `go/golangci-config-invalid` tool
   error.
4. Nothing: gofmt, which every Go project already follows.

gofmt is dropped when a stricter formatter is chosen, since gofumpt and goimports both apply
gofmt's layout. Each file a formatter would change is one `<formatter>/format` finding whose
message names the formatter, where the choice came from, and the command that fixes it.
The choice is read from the head checkout for both snapshots, so a change that adopts gofumpt is
checked against a merge base formatted with gofumpt too, and only the files the change touches
can fail. `go.mod` and the golangci-lint files are inputs of the format check, so editing them
re-runs it.
Generated files (`// Code generated ... DO NOT EDIT.`) are not checked.

`nitpicker --fix` formats the changed `.go` files with the same formatters and options, through
standard input from the project root (goimports gets the file as `-srcdir`), goimports before
gofumpt when both are chosen, and writes the formatter's LF line endings, as the check expects. Like
the other presets' fixers it skips generated files, excluded paths and a file the formatters would
also change on the merge base, so it never reformats code the change did not touch; a file that does
not parse is named in the fix notes, and a formatter that fails is a `go-format-fix` tool error. The
finding's message names `--fix` and the formatter command, for a file `--fix` skips.

Formatter options are read from the golangci-lint file only when the project opts in with
`"tools": { "goimports": { "precedence": ["project"] } }` (or `gofumpt`), as in the other presets:
goimports' `local-prefixes` becomes `-local`, and gofumpt's `extra-rules` and `module-path` become
`-extra` and `-modpath`. The opted-in file then counts as policy, so an edit of it is a policy
change a person accepts.

## Build and vet

`go vet -json ./...` compiles every package, test files included, and runs every default vet
analyzer. Its JSON diagnostics become `vet/<analyzer>` findings; a compile error becomes a
`build/compile-error` finding on its file, whose message says to fix it before anything else. A
finding's identity is the message (without line numbers) plus the trimmed source line, numbered
per occurrence, so moving code does not make it new. When vet exits with an error and reports
nothing it can parse (a module that cannot load, a missing dependency), the snapshot is a
`go/go-vet-failed` tool error quoting the output.

`go.buildTags` (for example `["integration"]`) is passed as `-tags` to vet and the tests, so files
behind those tags are built and checked.

## Tests

`go test` runs with `-json` over every package. `-vet=off` keeps it from failing a build on a vet
finding (vet already ran), and `-coverpkg=./...` makes each package's coverage include what other
packages' tests exercise; the coverage profile is what the coverage and CRAP checks read. Go does not cache a
run that writes a coverage profile, so every test runs and its time is measured.

- A failing test makes the snapshot a `tests/tests-failed` tool error (exit 1) that lists up to 50
  failing tests with the `file_test.go:line` and message they printed (and testify's expected and
  actual values), as in the other presets. Only the deepest
  failing subtest is listed, and a package that failed to build is not, because its compile error
  is already a finding.
- A module where no test ran gets `tests/no-tests-ran`, unless a build failure stopped them.
- **Data races.** The tests run under the race detector (`-race`, with `-covermode=atomic`, which
  `-race` needs). Each race report becomes one `race/data-race` finding on the file of its first
  access. The message names both conflicting accesses (read or write, the function and its
  `file:line`, the first frame of each stack inside the module) and the test that found it. The
  finding is keyed by the two functions (closures without their `func1`, `func2` numbers),
  whichever access the detector printed first, so a race the merge base already had is not new,
  and the same race found by several tests is one finding. A side whose stack the detector could
  not restore, or that has no frame inside the module, is still named as well as the report allows.
  A data race is never intended, so the finding has no exception route.
- **Tests that fail only under `-race`.** The race detector fails every test that ran during a
  race, parallel tests included, and slows tests 2 to 20 times. So when a package printed a race
  report, timed out, hit the detector's goroutine limit or was killed, its failing tests run once
  more without `-race` (`-run` with their names, `-count=1`). The ones that pass are left out of
  `tests/tests-failed`: a race report is already a finding. A failure with no race report in its
  package (a timeout under the slowdown) adds a descriptive `race/race-not-checked` finding naming
  the tests. A test that fails without `-race` too stays a failing test, with the race report taken
  out of its quoted output.
- **Without the race detector.** `-race` needs cgo (`CGO_ENABLED=1` and a C compiler on the
  `PATH`) and a platform the detector supports. When `go test -race` reports that it cannot run
  (cgo off, an unsupported platform, a race runtime that does not build, ThreadSanitizer refusing
  the machine's memory layout) or does not finish within the tool time limit, the tests run again
  without it, and a descriptive `race/race-not-checked` finding says why. Every
  `race/race-not-checked` finding of head is listed under "Notices (not failing)" on every run, so a
  report never claims races were checked when they were not. Whether cgo is on is part of the
  analyzer version, so a cached merge base result from a machine with cgo is not compared with a
  head run without it.
- **Slow tests** use the shared `slow-test` limits: a new or changed top-level test over the unit
  budget (5 s) fails, and an integration test gets the integration budget (30 s). A test counts as
  integration when it lives under an `integration`, `integration_tests`, `e2e` or `end_to_end`
  folder, its file ends in `_integration_test.go` or `_e2e_test.go`, the file has an `integration`
  or `e2e` build constraint, or the test skips under `testing.Short()`. That last marker is read
  from the syntax tree: the test's first statement (after any `t.Parallel()` or `t.Helper()`) is
  `if testing.Short() { t.Skip(...) }` (the condition may be `testing.Short() || ...`; the block
  may log with `t.Log` or `t.Logf` and then call `t.Skip`, `t.Skipf`, `t.SkipNow` or `return`), or
  the whole body sits in `if !testing.Short() { ... }` with no `else` or an `else` that only skips.
  Reading `testing.Short()` anywhere else, such as to log or into `_`, or running anything else
  before the skip does not count, because that code still runs under `go test -short`. A test over
  its budget is run again alone (`-run '^Name$' -count=1`) and the fastest time counts, so a busy
  machine does not fail it. The rerun is without `-race`, so the race detector's slowdown never
  counts towards the budget. A test is "changed" when its function's text differs from the merge
  base.
- **Test output** (`test-runtime/test-console-output`): a line a test prints that the base run did
  not print fails, on the test's file, compared as text with numbers and paths normalized (see
  `testConsole.allow` to accept a third-party message). `go test` writes a test's stdout and
  stderr into one stream, so the level decides what counts, in place of the stream: a line at
  `WARN` or `ERROR` level or above (`level=WARN`, `"level":"error"`, a `WARN` or `ERROR` word, a
  klog `W` or `E` line), and a standard `log` line (`2026/11/10 10:00:00 ...`, which writes to
  stderr) unless it carries a lower level (`INFO`, `[INFO]`, `info:`). A plain `fmt.Println` does
  not count, as stdout does not in the other presets. `t.Log` and `t.Error` lines, `=== RUN` and `--- PASS` lines and
  race reports (the race detector has its own finding) never count. Output outside any test
  (`TestMain`, `init`) is reported on the package folder.

## Branch coverage and CRAP

`go test -coverprofile` records statement blocks and how often each ran (`-covermode=atomic`, so
counts stay exact when tests run in parallel and under `-race`), not branches. The metrics program
lists every branch point of each function with `go/ast`, and the profile's blocks stand in for its
outcomes:

| Branch point          | Outcomes                                                              |
| --------------------- | --------------------------------------------------------------------- |
| `if`                  | the if body, and the else branch or, without one, the condition false |
| `switch`, type switch | each case, and "no case matching" when there is no `default`          |
| `select`              | each case                                                             |
| `for`, `range`        | the loop body                                                         |

An outcome with a block of its own (a body, an else branch, a case) is taken when its block ran; an
empty body counts too. An outcome without one (the condition false, no case matching) is taken when
the branch point was evaluated more often than its arms were entered: the count of the block holding
the `if` or `switch` keyword minus the counts of its arms. A case reached by `fallthrough` also
counts the runs that fell into it, so the runs that reached a `fallthrough` statement are taken off
first. A loop's exit is not an outcome: it is taken whenever the loop ends. `&&` and `||` are not
split into outcomes; the profile records no blocks inside a condition.

- **`changed-branch-coverage`** fails a branch point with less than 95% of its outcomes taken, and
  names the ones not taken (`Not taken: the if body (line 4)`). It is keyed by its function and the
  source line read without what gofmt changes, so only a branch point the change wrote or edited is
  new. Its exception names the function, as in the other presets.
- **`crap-score-limit`** scores each function and function literal as
  `complexity² × (1 − coverage)³ + complexity`. The complexity is the metrics program's cyclomatic
  complexity, and the coverage is the function's statement coverage: the statements of the blocks
  that ran, its literals left out, as in the Python preset. A function over the limit (9, or
  `thresholds.crapLimit`) fails; an edited legacy function fails only when its score rose.
- **`crap-coverage-unknown`** fails a new or changed function when no test wrote a profile at all.
- Some files are not scored:
  - a file the profile does not list, such as one a build constraint leaves out (`_windows.go` on
    Linux);
  - the files of a package that did not build, because the build error is already a finding;
  - the files of a package whose test binary crashed (a panic, a timeout, `os.Exit`). Such a binary
    writes no profile, and the failing test is already a finding.

## Mutation testing

Mutation testing is the `mutation` analyzer, which runs after the `go` analyzer on the head
snapshot; `"disable": ["mutation"]` turns it off, as in the Python preset. No Go mutation tool fits:
go-mutesting is unmaintained and rewrites files in place, and gremlins mutates the whole module with
a fixed operator set. So the metrics program writes the mutants (`inspect mutants`) and each one
runs through `go test -overlay`, which compiles the mutated copy of the file without touching the
checkout.

**Operators**, named after Stryker's where the mutation is the same, so the messages read alike in every preset:

| Operator                | Mutation                                                                    |
| ----------------------- | --------------------------------------------------------------------------- |
| `ArithmeticOperator`    | `+` and `-`, `*` and `/`, `%` to `*`                                        |
| `EqualityOperator`      | `==` and `!=`; `<` to `<=` and `>=`, and the other comparisons the same way |
| `LogicalOperator`       | `&&` and `\|\|`                                                             |
| `BitwiseOperator`       | `&` and `\|`, `^` and `&^` to `&`, `<<` and `>>`                            |
| `UnaryOperator`         | removes `-`, `!` or `^`                                                     |
| `UpdateOperator`        | `++` and `--`                                                               |
| `AssignmentOperator`    | `+=` and `-=`, `*=` and `/=`, and the other compound assignments            |
| `BooleanLiteral`        | `true` and `false`                                                          |
| `StringLiteral`         | a non-empty string to `""` (import paths and struct tags are left alone)    |
| `ConditionalExpression` | an `if` condition to `true` and to `false`, a `for` condition to `false`    |
| `RemovedCall`           | removes a call statement                                                    |
| `LoopControl`           | an unlabelled `break` and `continue` swapped                                |
| `SwitchCase`            | empties a case body                                                         |

**Scope.** As in the TypeScript preset, head mutates only the lines the change adds or edits in
non-test files, so every surviving mutant it reports is new; `--all` (or a run without a base)
mutates every file. When the change edits or deletes a `_test.go` file, the non-test files of that
folder are mutated whole (at most 10 files; a `tested-modules-capped` note names the rest, as in
the TypeScript preset; a rename that keeps the content does not count). A mutant there that
survives (or that no test runs) is run again against the base checkout's tests, and it fails only
if the base tests caught it: "This change weakened the
tests of `shop/rate.go`: the base tests caught this EqualityOperator mutant (`>` replaced with
`>=`), but it survives now." A head mutant is paired with its base twin by file, function,
operator, replacement, the trimmed line text and column, and its place among equal mutants of the
same function. Generated files, test files, files the build leaves out and `exclude` globs are not
mutated, and neither are type parameters, array lengths, struct tags or raw strings with a carriage
return (the parser drops it, so the mutant would not compile). A mutation that spans lines, such as
a removed multi-line call, is in scope when any of its lines changed.

**Each mutant** runs the tests of every package whose test binary imports its package
(`go list -test`), with `-failfast` and a timeout of five times their baseline time (30 s at
least):

- `mutant-survived` (enforceable): the tests pass with the mutant. The message shows the
  replacement.
- `mutant-nocoverage` (enforceable): no test package imports the package, or the coverage profile
  says the mutant's block never ran. Such a mutant is not run.
- `mutant-timeout` (descriptive): the tests ran past the timeout, which usually means the mutant
  made a loop endless. The run's whole output is read for Go's timeout panic, since with
  `t.Parallel` it can land on another test than the one that hung.
- A mutant that does not compile (an unused variable after a removed call, for example) is not a
  finding, only a count in the `mutation-summary` metrics; a killed one is the goal.

A mutant whose test packages fail on head is skipped, and a `mutation-skipped` note counts them and
names the failing packages; the failing tests are already a tool error of the `go` analyzer.
Findings are keyed by function, operator and replacement, so they survive line moves; their
exceptions name the function, as in the other presets.

## Structure limits

The metrics program measures each function and method:

- **Lines** span the `func` line to the closing brace; the doc comment does not count.
- **Statements** count every statement except blocks, labels (the labelled statement counts) and
  empty statements. The init and post parts of `if`, `for` and `switch` are not counted, so
  `if err := f(); err != nil` costs one statement.
- **Control nesting** counts `if`, `for`, `range`, `switch`, type switches and `select`. An
  `else if` stays at its chain's level, as in the other presets.
- **Parameters** count each name (`a, b int` is two); the receiver is not a parameter.
- A **function literal** is a unit of its own, named `Outer.func1`, `Outer.func2`, and is not part
  of its parent's statements or nesting.

The shared limits apply: 50 lines, 15 statements, nesting 2, 3 parameters, cyclomatic complexity 15
(`function-complexity-limit`). A legacy function over a
limit may be edited but must not get worse.

Types: methods are counted per named type across the package's non-test files, and fields per
struct (each name counts). `class-methods-limit` and `class-fields-limit` apply to structs and
other named types. Interfaces are not held to the methods limit, as Python's protocols are not;
their size is a lint question for slice GO2. Go has no inheritance (embedding is composition), so
`inheritance-depth-limit` does not apply and `thresholds.inheritanceDepth` is a config error.

## File limits

The shared file limits apply to `.go` files: 300 lines (500 for `_test.go`), 120 characters per line
(gofmt has no width; a tab counts as one character, like everywhere else), and 6 files and 6 test
files per package folder. A `doc.go` file does not count towards its folder.

Packages more than 4 levels below the module root fail `folder-depth-limit`, like Java and Python.
`internal` is an access marker, not a level, so `internal/shop/orders` is two levels deep.
`testdata` and `vendor` folders, folders starting with `.` or `_`, and folders with their own
`go.mod` (another module) are skipped, as the go tool skips them.

## Linters

The lint program runs these, each message followed by the allowed form where the tool's own
message does not already name it, and by its exception entry:

- **staticcheck**: every check in SA, S, ST and QF, and U1000 (unused code), including the ones
  staticcheck leaves off by default (SA9003 empty branches, ST1000 package comments, ST1003 names,
  ST1016 receiver names, ST1020 to ST1022 doc comments). The QF checks are the forms gopls offers as
  quick fixes (tagged switches, `strings.ReplaceAll`, `time.Time.Equal`, declaring a variable from
  its condition), so each one narrows a choice to one form. ST1013 has no allowed status codes:
  every status is written with its `http.Status...` constant, 200 and 404 included. ST1000 is a
  finding on the package folder, not on whichever file staticcheck picks, so adding a file does
  not make it new.
- **errcheck** with blank assignments (`_ = f()`) and type assertions (`x.(T)` without `, ok`)
  checked: every error is returned, handled or joined into a named error result
  (`defer func() { err = errors.Join(err, file.Close()) }()`).
- **modernize**: the suite `go fix` applies (`any`, `for range n`, `min`/`max`, `slices.Contains`,
  `maps.Copy`, `strings.Cut`, `t.Context()`, `WaitGroup.Go` and the rest). Each applies only
  where the file's Go version allows the new form; `go fix ./...` rewrites them.
- **More `golang.org/x/tools` passes** that `go vet` leaves out: deepequalerrors, gofixdirective,
  httpmux, inline (calls to functions marked `//go:fix inline`), nilness, reflectvaluecompare,
  scannererr and unusedwrite.
- **revive** (MIT), run as a library over the packages the program already loaded: every rule
  that narrows a choice to one form or catches a mistake the other tools miss. The configurable
  ones get one setting each:

  | Rule                              | Setting                                      | Why                                                                  |
  | --------------------------------- | -------------------------------------------- | -------------------------------------------------------------------- |
  | `enforce-map-style`               | `literal`: `map[K]V{}`                       | `make` stays for a sized map, `make(map[K]V, n)`, where it says more |
  | `enforce-slice-style`             | `literal`: `[]T{}`                           | the same form as maps; `var items []T` stays for a nil slice         |
  | `enforce-repeated-arg-type-style` | `short`: `first, second string`              | the form gofumpt's `-extra` mode writes                              |
  | `enforce-switch-style`            | `default` last, a switch may have none       | ST1015 allows first or last; one place is enough                     |
  | `filename-format`                 | `^[a-z0-9]+(_[a-z0-9]+)*\.go$`               | lower case with underscores, the form the go tool's own suffixes use |
  | `exported`                        | only the stutter check (`orders.OrdersList`) | ST1020 to ST1022 check doc comments; a doc comment is not required   |

  The rules on: bare-return, blank-imports, bool-literal-in-expr, call-to-gc, comment-spacings,
  confusing-results, context-as-argument, datarace, deep-exit, defer (deferred call chains too:
  `stop := start(); defer stop()`, not `defer start()()`), early-return, empty-block, empty-lines,
  the four `enforce-*` styles, exported (stutter only), epoch-naming, filename-format, flag-parameter,
  forbidden-call-in-wg-go, get-return, identical-branches, identical-ifelseif-branches,
  identical-switch-branches, identical-switch-conditions, if-return, import-alias-naming,
  import-shadowing, increment-decrement, indent-error-flow, inefficient-map-lookup,
  marshal-receiver, modifies-value-receiver, multiline-if-init, nested-structs,
  package-directory-mismatch, package-naming, range-val-address (Go before 1.22),
  redefines-builtin-id, redundant-import-alias, redundant-test-main-exit, struct-tag,
  superfluous-else, time-date, time-equal, unexported-naming, unexported-return,
  unnecessary-format, unnecessary-if, unnecessary-stmt, unreachable-code (only after `os.Exit`,
  `log.Fatal` and the like; `go vet` reports code after `return` and `panic`), unused-parameter,
  unused-receiver, use-fmt-print, useless-break, useless-fallthrough and var-declaration. revive's own confidence
  floor (0.8) applies, as its command line applies it. `package-naming` is a finding on the package
  folder, like ST1000, because revive reports it from whichever file it reads first. The rules
  that need types (epoch-naming, inefficient-map-lookup, time-equal, unexported-return and
  others) get them from the program's own package load, so third-party and sibling-package types
  are known. revive's command line type-checks each package on its own and loses every type in a
  package that imports anything outside the standard library. With gofumpt as the formatter,
  `comment-spacings` and `empty-lines` are dropped in a file gofumpt would rewrite, because its
  format finding covers the same lines.

- **Catalog linters**, permissively licensed `go/analysis` linters that golangci-lint also bundles,
  run directly, each under its own tool name (`bodyclose/bodyclose`):
  - resources: bodyclose (HTTP response bodies closed; `bodyclose/handled` reports a
    `//bodyclose:handled` directive, which would stop bodyclose checking the function's
    callers), sqlclosecheck (rows and statements closed in a deferred call), rowserrcheck
    (`rows.Err()` checked, for `database/sql` and sqlx), noctx (`http.NewRequestWithContext`,
    `exec.CommandContext`, `QueryContext` and the other context forms of calls that block);
  - errors: errorlint (`errors.Is` and `errors.As` instead of `==`, type assertions and type
    switches, and `%w` for errors in `fmt.Errorf`), nilerr (a branch that checked an error
    returns it), nilnil (no `return nil, nil` for a pointer, map, channel, func or interface; a
    sentinel error instead), errname (error types end in `Error`);
  - contexts: contextcheck (a function with a context passes it on instead of calling one that
    makes a new one; follows calls across the module's packages, not into dependencies),
    containedctx (no context in a struct field), fatcontext (no context derived from itself in a
    loop);
  - types and values: exhaustive (a switch on an enum without a `default` case lists every
    constant), recvcheck (a type's methods all have pointer or all have value receivers, apart
    from `String`, `Error`, `Format`, `Value` and the `Marshal...` methods, which take a value so
    that values and pointers both implement the interface),
    durationcheck (no duration times duration), makezero (no append to a slice made with a
    length), reassign (no assigning another package's `Err...` or `EOF` variables), unconvert (no
    conversion to the type a value already has), wastedassign (no value assigned and then
    assigned again unread);
  - tests: thelper (a test helper starts with `t.Helper()` and takes `t` first), tparallel (a test
    whose subtests call `t.Parallel()` calls it too), usetesting (`t.TempDir()`, `t.Setenv()`,
    `t.Chdir()` and `t.Context()` instead of `os.MkdirTemp`, `os.CreateTemp`, `os.Setenv`,
    `os.Chdir`, `context.Background()` and `context.TODO()`), testifylint (every
    check, printed under its own name such as `testifylint/bool-compare`: the specific
    assertion, `require` for errors, expected before actual, format strings that match their
    arguments, suite methods instead of the package functions);
  - other forms: asciicheck (ASCII identifiers), bidichk (no bidirectional control characters,
    which make code read differently from how it compiles), gocheckcompilerdirectives (every
    `//go:` directive is one the compiler knows), canonicalheader (`http.Header` keys in
    canonical form), musttag (a struct passed to an encoder or decoder has a
    tag on each field, so renaming a field does not change the encoded form; `json`, `xml`, `yaml`, `toml`, `mapstructure` and sqlx `db` calls), perfsprint (no
    `fmt.Sprintf` where `strconv`, `hex.EncodeToString`, `errors.New` or `+` does the same, printed
    under each check's name such as `perfsprint/integer-format`), usestdlibvars (the standard
    library's constants for HTTP methods and statuses, time layouts such as `time.RFC3339`, the
    month in `time.Date` and the RPC paths), sloglint (the `...Context` form when the
    function takes a context or request, typed attributes such as
    `slog.String("name", name)` instead of key-value pairs, `slog.DiscardHandler`), spancheck
    (`span.End()` on every path after `tracer.Start`).
- **go-critic**, run as one analyzer under the tool name `gocritic` and printed under each
  checker's name, such as `gocritic/appendAssign`. 80 of its 108 checkers run (the 67 Go
  checkers and the 41 rules it embeds through ruleguard); each of the others is in the table of
  checkers left out below. Bugs: appendAssign, argOrder, badCall, badCond, badLock, badRegexp,
  badSyncOnceFunc, codegenComment, deprecatedComment, dupArg, dupCase, dupOption, emptyDecl,
  evalOrder, exitAfterDefer, filepathJoin (`filepath.Join("/", path)`, which roots a path,
  passes), flagDeref, flagName, mapKey, nilValReturn, offBy1, rangeAppendAll, regexpPattern,
  returnAfterHttpError, sloppyLen, sortSlice, sqlQuery, syncMapLoadAndDelete, truncateCmp,
  uncheckedInlineErr, unnecessaryDefer, weakCond. Forms: appendCombine, assignOp,
  boolExprSimplify, captLocal (parameters), commentedOutCode, commentedOutImport, deferUnlambda,
  docStub, elseif, emptyFallthrough, emptyStringTest, equalFold, exposedSyncMutex, hexLiteral,
  httpNoBody, ifElseChain, indexAlloc, initClause, methodExprCall, newDeref, octalLiteral,
  preferDecodeRune, preferFilepathJoin, preferFprint, preferStringWriter, preferWriteByte,
  ptrToRefParam, redundantSprint, regexpMust, regexpSimplify, sloppyReassign,
  stringConcatSimplify, stringXbytes, stringsCompare, switchTrue,
  typeAssertChain, typeDefFirst, typeUnparen, underef, unlabelStmt, unlambda, unnecessaryBlock,
  unslice, valSwap, wrapperFunc, zeroByteRepeat. Each checker's Go version checks use the version
  of the file's module, so a module on an older Go is not asked for a newer form. The lint program
  fails with a `go/go-lint-failed` tool error when a go-critic upgrade adds a checker the preset
  has not decided on.

- **gosec**: every rule, the AST rules (G1xx to G6xx) and the SSA and taint analyzers (G113, G115,
  G118 to G124, G407, G408, G602, G701 to G710), except the six in the table below, on test
  files too. The file permission rules share one limit, set explicitly so a gosec upgrade cannot
  move it: G302, G306 and G307 accept 0o600 or a mode with fewer bits (gosec's own G307 default,
  0o666, never reports `os.Create`), and G301 accepts 0o750 or fewer bits for folders. G601
  (taking the address of a range variable) reports only in files whose Go version is below 1.22,
  where the variable is still shared between iterations, and gives way to revive's
  `range-val-address` on the same line; it adds the addresses passed to calls. Rules that can flag legitimate code
  (hardcoded credentials, `unsafe`, `template.HTML`, `math/rand`, weak hashes used as checksums,
  readable file modes, SQL identifiers, script-readable cookies, and the taint rules, which accept
  no validation) say in their message when an exception with a reason is the right answer.
  `#nosec` comments do nothing.

The linters skip generated files (`// Code generated ... DO NOT EDIT.`), as staticcheck does; a
package of only generated files needs no package comment. An analyzer that fails on a package that
builds is a `go/go-lint-failed` tool error, never a silent pass. `//lint:ignore`, `//nolint`,
`//revive:disable` and `#nosec` comments do nothing, including the ones nilerr and contextcheck read
themselves, exhaustive's `//exhaustive:ignore` and makezero's `// nozero`, and a
`//bodyclose:handled` directive is a finding of its own: the only way past a finding is an
`exceptions` entry a person accepts.

**Off, with the reason.** Each of these reports the same problem as a check that runs:

| Check                                                                                                                                                           | Reason                                                                                                                                                                                                                     |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| SA1014, SA1017, SA2000, SA2002, SA4018, SA4021, SA5009, SA5010, SA9006                                                                                          | `go vet` reports the same code (unmarshal, sigchanyzer, waitgroup, testinggoroutine, assign, appends, printf, ifaceassert, shift)                                                                                          |
| S1029                                                                                                                                                           | SA6003 reports the same loop                                                                                                                                                                                               |
| ST1023                                                                                                                                                          | QF1011 reports the same declaration                                                                                                                                                                                        |
| SA5005                                                                                                                                                          | never reports on current Go versions; `runtime.AddCleanup` replaces finalizers                                                                                                                                             |
| vet `sortslice`                                                                                                                                                 | SA1028 reports the same call                                                                                                                                                                                               |
| vet `sqlrowserr`                                                                                                                                                | rowserrcheck reports the same rows, and more (rows read without a loop, sqlx)                                                                                                                                              |
| vet `shadow`                                                                                                                                                    | flags the idiomatic `if err := f(); err != nil` inside a function with an outer `err`                                                                                                                                      |
| vet `fieldalignment`, `atomicalign`                                                                                                                             | memory layout, not one way to write code; SA1027 covers 32-bit atomics                                                                                                                                                     |
| modernize `appendclipped`, `bloop`, `fmtappendf`, `slicesdelete`                                                                                                | left out of the suite upstream (not nil-preserving, or less clear)                                                                                                                                                         |
| revive `atomic`, `range-val-in-closure`, `string-of-int`, `waitgroup-by-value`                                                                                  | `go vet` reports the same code (atomic, loopclosure, stringintconv, copylocks)                                                                                                                                             |
| revive `constant-logical-expr`, `identical-ifelseif-conditions`, `unconditional-recursion`, `context-keys-type`                                                 | SA4000, SA4014, SA5007 and SA1029 report the same code                                                                                                                                                                     |
| revive `dot-imports`, `duplicated-imports`, `error-naming`, `error-return`, `error-strings`, `package-comments`, `receiver-naming`, `time-naming`, `var-naming` | ST1001, ST1019, ST1012, ST1008, ST1005, ST1000, ST1006 and ST1016, ST1011, ST1003                                                                                                                                          |
| revive `errorf`, `range`                                                                                                                                        | S1028, S1005                                                                                                                                                                                                               |
| revive `unhandled-error`, `unchecked-type-assertion`                                                                                                            | errcheck, with blank assignments and type assertions checked                                                                                                                                                               |
| revive `redundant-build-tag`, `use-any`, `use-slices-sort`, `use-waitgroup-go`                                                                                  | modernize `plusbuild`, `any`, `slicessort`, `waitgroupgo`                                                                                                                                                                  |
| revive `use-errors-new`                                                                                                                                         | `unnecessary-format` reports the same call on every Go version                                                                                                                                                             |
| revive `use-slices-concat`                                                                                                                                      | not nil-preserving, the reason modernize leaves out `appendclipped`                                                                                                                                                        |
| revive `argument-limit`, `cognitive-complexity`, `cyclomatic`, `file-length-limit`, `function-length`, `line-length-limit`, `max-control-nesting`               | the shared limits measure parameters, statements, lines, nesting, file length and line length, and `function-complexity-limit` and CRAP cover complexity                                                                   |
| revive `function-result-limit`, `max-public-structs`                                                                                                            | a size limit no other preset has; `confusing-results` covers same-typed results                                                                                                                                            |
| revive `banned-characters`, `comments-density`, `file-header`, `imports-blocklist`, `string-format`                                                             | only useful with a project's own list or threshold                                                                                                                                                                         |
| revive `add-constant`                                                                                                                                           | flags every numeric literal, so it fires on most correct code                                                                                                                                                              |
| revive `confusing-naming`                                                                                                                                       | reports whichever of the two names it reads last, which changes between runs                                                                                                                                               |
| revive `modifies-parameter`, `optimize-operands-order`                                                                                                          | report only below revive's 0.8 confidence floor (they cannot tell a parameter from a shadowing variable, or a cheap operand from one with side effects)                                                                    |
| revive `unsecure-url-scheme`                                                                                                                                    | flags every `http://` string, XML namespaces and documentation links included; transport security belongs to the gosec slice (#976)                                                                                        |
| gosec G101                                                                                                                                                      | `hardcoded-secret` and `credential-shape` report hardcoded secrets with the definition every preset shares; G101 also flags names such as a `"X-Api-Token"` header constant                                                |
| gosec G104                                                                                                                                                      | errcheck reports every unchecked error, blank assignments included                                                                                                                                                         |
| gosec G116                                                                                                                                                      | bidichk reports the same characters at their position; G116 reports them on the first line of the file                                                                                                                     |
| gosec G107, G204, G304                                                                                                                                          | flag every non-constant URL, command or path; G704, G702 and G703 report the ones that come from request data, program arguments, the environment or stdin. Values from parameters or configuration are no longer reported |
| gosec G504                                                                                                                                                      | the `net/http/cgi` weakness it names was fixed in Go 1.6.3, so it only flags working code                                                                                                                                  |
| perfsprint `concat-loop`                                                                                                                                        | modernize `stringsbuilder` reports the same loop                                                                                                                                                                           |
| perfsprint `error-format`                                                                                                                                       | revive `unnecessary-format` reports the same `fmt.Errorf` call                                                                                                                                                             |
| perfsprint `fiximports`                                                                                                                                         | an edit to the import block that goes with the other fixes, not a finding                                                                                                                                                  |
| sloglint `no-mixed-args`                                                                                                                                        | attributes-only reports every key-value pair, mixed or not                                                                                                                                                                 |

**Catalog linters considered and left out**, with the reason:

| Linter                                                                                                                    | Reason                                                                                                                                                                             |
| ------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| err113                                                                                                                    | flags every `errors.New` inside a function, though a one-off error nobody compares is fine; its `==` check duplicates errorlint                                                    |
| wrapcheck                                                                                                                 | flags every error returned from another package unwrapped, the module's own included; it needs per-project ignore lists to be usable                                               |
| paralleltest                                                                                                              | requires `t.Parallel()` in every test, which `t.Setenv` and `t.Chdir` forbid and tests with shared fixtures cannot use; tparallel keeps a test and its subtests consistent instead |
| forcetypeassert                                                                                                           | errcheck `-assert` reports the same one-value type assertions                                                                                                                      |
| exhaustive maps and type switches                                                                                         | a lookup map keyed by an enum is often partial on purpose, and a type switch over an interface cannot know every implementation                                                    |
| nilnil `-detect-opposite`                                                                                                 | a value with a non-nil error is the `io.Reader` contract (`n, err`), not a second form                                                                                             |
| predeclared                                                                                                               | revive's `redefines-builtin-id` reports the same names                                                                                                                             |
| sloglint `kv-only`                                                                                                        | flags every `LogAttrs` call, which takes only attributes; attributes-only works with every call and keeps keys and values typed                                                    |
| sloglint other options                                                                                                    | the default logger, constant keys, message style and key case are choices each project makes, and no one form is Go's                                                              |
| spancheck `set-status`, `record-error`                                                                                    | a project that records errors in a helper cannot name it without config, so every such span would be a finding                                                                     |
| usestdlibvars `os-dev-null`, `syslog-priority`                                                                            | deprecated upstream                                                                                                                                                                |
| usestdlibvars `time-month`, `time-weekday`, `crypto-hash`, `sql-isolation-level`, `tls-signature-scheme`, `constant-kind` | they flag a bare word such as `"May"`, `"MD5"`, `"Ed25519"` or `"Int"` in any string, a type-name table or a JWT algorithm label included, where the constant is not meant         |
| sloglint `static-msg`                                                                                                     | flags a constant from another package (`msgs.Started`) and a logging wrapper that passes its message on, with no other form to write                                               |

**go-critic checkers left out**, with the reason:

| go-critic checker                            | Reason                                                                                                                                                                                     |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `builtinShadow`, `builtinShadowDecl`         | revive's `redefines-builtin-id` reports the same names                                                                                                                                     |
| `commentFormatting`                          | revive's `comment-spacings` reports the same comments, and it would count `//nolint` as a directive                                                                                        |
| `defaultCaseOrder`                           | revive's `enforce-switch-style` asks for the stricter form, `default` last                                                                                                                 |
| `deferInLoop`                                | revive's `defer` reports the same loops                                                                                                                                                    |
| `singleCaseSwitch`                           | revive's `unnecessary-stmt` reports every one-case `switch`, type switches included                                                                                                        |
| `todoCommentWithoutDetail`                   | `go-rules/todo-without-issue` reports every `TODO` without an issue reference, a bare `// TODO` included                                                                                   |
| `dupBranchBody`                              | revive's `identical-branches` reports the same if and else                                                                                                                                 |
| `importShadow`                               | revive's `import-shadowing` reports the same names                                                                                                                                         |
| `paramTypeCombine`                           | revive's `enforce-repeated-arg-type-style` (short) asks for the same `a, b int`                                                                                                            |
| `unnamedResult`                              | it asks for names on any two results, `(int, string)` included, which is a preference, not one form; revive's `confusing-results` reports the results of one type that a reader can mix up |
| `badSorting`                                 | SA4029 reports the same `x = sort.StringSlice(x)`                                                                                                                                          |
| `caseOrder`                                  | SA4020 reports the same unreachable case                                                                                                                                                   |
| `dupImport`                                  | ST1019 reports the same import                                                                                                                                                             |
| `dupSubExpr`                                 | SA4000 reports the same expression                                                                                                                                                         |
| `sloppyTypeAssert`                           | S1040 reports the same assertion                                                                                                                                                           |
| `typeSwitchVar`                              | S1034 reports the same type switch                                                                                                                                                         |
| `yodaStyleExpr`                              | ST1017 reports the same comparison                                                                                                                                                         |
| `dynamicFmtString`                           | `go vet` printf (modules on Go 1.24 and later) and SA1006 (earlier modules) report the same non-constant format string                                                                     |
| `externalErrorReassign`                      | reassign reports the same assignment to another package's error                                                                                                                            |
| `sprintfQuotedString`                        | `%q` writes Go escapes such as `\x00`, which are wrong in an HTTP header, SQL or a shell line, so `"%s"` has no single replacement                                                         |
| `sliceClear`                                 | its suggested form is a loop; `clear(s)` is Go's form, and modernize `rangeint` reports the loop                                                                                           |
| `timeExprSimplify`                           | its rewrites are wrong: `t.Unix() / 1000` is not `t.UnixMilli()`                                                                                                                           |
| `hugeParam`, `rangeValCopy`, `rangeExprCopy` | a byte threshold for copies, with no single form: whether a value or a pointer is right depends on the type, not on its size                                                               |
| `nestingReduce`                              | a body-length threshold, not one form; revive's `early-return` covers the if and else form                                                                                                 |
| `tooManyResultsChecker`                      | a result-count threshold, not one form                                                                                                                                                     |
| `ruleguard`                                  | runs a project's own ruleguard rule files, which the preset does not read                                                                                                                  |
| `whyNoLint`                                  | `//nolint` comments do nothing in this preset, so an explanation for one changes nothing                                                                                                   |

**go-critic checkers tagged experimental, opinionated or performance that run**, each with the
one form it asks for. The tagged bug finders (badLock, badRegexp, badSyncOnceFunc, dupOption,
evalOrder, filepathJoin, nilValReturn, rangeAppendAll, regexpPattern, returnAfterHttpError,
sortSlice, sqlQuery, syncMapLoadAndDelete, truncateCmp, uncheckedInlineErr, weakCond) run because
each reports a likely bug and names the fix.

| go-critic checker                                                        | One form                                                                                                           |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `appendCombine`, `zeroByteRepeat`                                        | one `append` call for consecutive appends; `make([]byte, n)` for zeroed bytes                                      |
| `indexAlloc`, `stringXbytes`, `preferDecodeRune`                         | no conversion the call does not need: `bytes.Index(data, ...)`, `copy(b, s)`, `utf8.DecodeRuneInString(s)`         |
| `preferFprint`, `preferStringWriter`, `preferWriteByte`                  | write to the writer directly: `fmt.Fprintf(w, ...)`, `w.WriteString(s)`, `w.WriteByte('\n')`                       |
| `equalFold`, `emptyStringTest`, `stringsCompare`, `stringConcatSimplify` | `strings.EqualFold(a, b)`, `s == ""`, `a < b`, `a + "/" + b`                                                       |
| `redundantSprint`, `preferFilepathJoin`                                  | `name.String()` or the string itself over `fmt.Sprint`; `filepath.Join(dir, file)` over `string(os.PathSeparator)` |
| `boolExprSimplify`                                                       | the simplest comparison: `a >= b` for `a > b \|\| a == b`                                                          |
| `commentedOutCode`, `commentedOutImport`                                 | dead code is deleted; version control keeps it (the Kotlin and Python presets ask the same)                        |
| `docStub`                                                                | a doc comment describes; a stub such as `// Name ...` only silences doc-comment checks                             |
| `deferUnlambda`                                                          | `defer f(0)` for a deferred literal that only calls `f` with constants                                             |
| `emptyDecl`                                                              | no empty `var ()` block                                                                                            |
| `emptyFallthrough`                                                       | `case a, b:` instead of a case that only falls through; in an untagged switch too, where revive does not look      |
| `exposedSyncMutex`                                                       | a mutex in an unexported field, so callers cannot lock the type                                                    |
| `httpNoBody`                                                             | `http.NoBody` for a request without a body                                                                         |
| `hexLiteral`, `octalLiteral`                                             | hex digits in one case, `0o644` for octal                                                                          |
| `initClause`                                                             | an if or switch init clause declares variables; other calls go before it                                           |
| `methodExprCall`                                                         | `value.Method()` rather than `Type.Method(value)`                                                                  |
| `ptrToRefParam`                                                          | a map, channel or interface is passed as is, not through a pointer                                                 |
| `regexpSimplify`                                                         | the shortest pattern: `\d` for `[0-9]`                                                                             |
| `sloppyReassign`                                                         | `if err := f(); err != nil { return err }` when the branch only returns the error                                  |
| `sortSlice`                                                              | the less function compares the slice it sorts, with `i` on the left: `xs[i] > xs[j]` for a descending sort         |
| `typeAssertChain`                                                        | a type switch for repeated type assertions                                                                         |
| `typeDefFirst`                                                           | a type's definition comes before its methods                                                                       |
| `typeUnparen`                                                            | no parentheses around a type                                                                                       |
| `unlabelStmt`, `unnecessaryBlock`                                        | no label or braces that change nothing                                                                             |
| `unnecessaryDefer`                                                       | a call right before a return is made directly                                                                      |

**Overlaps on one line.** When two checks report the same line, the more specific one stays:

| Kept                                                             | Dropped                                                                                   |
| ---------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| SA4011 (break in a switch in a loop)                             | S1023 (redundant break)                                                                   |
| S1037 (elaborate sleep)                                          | S1000 (single-case select)                                                                |
| SA4010 (append result unused)                                    | SA4006 (value never used)                                                                 |
| SA4031, SA5000                                                   | vet `nilness`                                                                             |
| SA5001, SA9001 (defer Close)                                     | errcheck                                                                                  |
| S1018 (sliding copy loop)                                        | modernize `rangeint`                                                                      |
| vet `gofixdirective`                                             | vet `inline` on the same directive                                                        |
| `go vet` printf                                                  | SA1006 (Go 1.24 and later modules)                                                        |
| gosec G506, G507 (weak hash import)                              | SA1019 (deprecated import)                                                                |
| vet `lostcancel`                                                 | gosec G118 (cancel not called)                                                            |
| gosec G109 (`strconv.Atoi` result)                               | gosec G115 (integer conversion)                                                           |
| revive `range-val-address`                                       | gosec G601 (range variable address)                                                       |
| gosec G118 (goroutine context)                                   | contextcheck                                                                              |
| S1002                                                            | revive `bool-literal-in-expr` at the same column                                          |
| SA5008, `go vet` structtag                                       | revive `struct-tag`                                                                       |
| SA5003, SA9001, SA9010                                           | revive `defer`                                                                            |
| SA5002, SA9003                                                   | revive `empty-block`                                                                      |
| ST1015                                                           | revive `enforce-switch-style`                                                             |
| SA4005                                                           | revive `modifies-value-receiver`                                                          |
| QF1009                                                           | revive `time-equal`                                                                       |
| S1039                                                            | revive `unnecessary-format`                                                               |
| S1023, SA4011                                                    | revive `unnecessary-stmt`, `useless-break`                                                |
| QF1011                                                           | revive `var-declaration` at the same column                                               |
| nilerr                                                           | nilnil on `return nil, nil`                                                               |
| sqlclosecheck (Close not deferred)                               | errcheck                                                                                  |
| ST1012 (sentinel error names)                                    | errname                                                                                   |
| SA1005 (`exec.Command` shell line)                               | noctx                                                                                     |
| SA4006, SA4010                                                   | wastedassign                                                                              |
| modernize `testingcontext`                                       | usetesting                                                                                |
| errorlint                                                        | testifylint `compares`                                                                    |
| thelper                                                          | testifylint `suite-thelper`                                                               |
| SA1006, QF1010, S1025, S1028, S1039, revive `unnecessary-format` | perfsprint `string-format`                                                                |
| QF1012 (`fmt.Fprintf` to a writer)                               | perfsprint `string-format`, `integer-format`, `error-format`, `bool-format`, `hex-format` |
| SA9009 (space in a directive)                                    | gocheckcompilerdirectives                                                                 |
| ST1013 (HTTP status constants)                                   | usestdlibvars                                                                             |
| ST1018 (format characters in text)                               | bidichk                                                                                   |
| contextcheck                                                     | `go-rules/context-outside-entry`                                                          |
| `go-rules/http-without-timeout`                                  | noctx                                                                                     |
| QF1004, S1003                                                    | gocritic `wrapperFunc`                                                                    |
| SA1018 (`strings.Replace` with n 0)                              | gocritic `badCall`                                                                        |
| SA2001, SA2003 (lock and unlock)                                 | gocritic `badLock`                                                                        |
| SA4013 (double negation)                                         | gocritic `boolExprSimplify`                                                               |
| SA4024 (`len` below 0)                                           | gocritic `sloppyLen`                                                                      |
| SA6005 (`strings.ToLower` compare)                               | gocritic `equalFold`                                                                      |
| SA9010 (deferred call not called)                                | gocritic `unnecessaryDefer`                                                               |
| S1025, S1039, perfsprint `string-format`                         | gocritic `redundantSprint`                                                                |
| QF1003 (tagged switch)                                           | gocritic `ifElseChain`                                                                    |
| QF1012 (`fmt.Fprintf` to a writer)                               | gocritic `preferFprint`                                                                   |
| revive `useless-fallthrough`                                     | gocritic `emptyFallthrough`                                                               |
| revive `identical-switch-conditions`                             | gocritic `dupCase`                                                                        |
| nilerr                                                           | gocritic `nilValReturn`                                                                   |
| gocritic `badRegexp`                                             | gocritic `regexpSimplify`                                                                 |
| gocritic `sqlQuery` (`Exec` for no rows)                         | sqlclosecheck, rowserrcheck                                                               |
| gocritic `regexpMust`                                            | errcheck on `regexp.Compile`                                                              |

Those two compare the column too, because one line can hold a second, different problem (`found ==
true || ready && false`). revive keeps the rules staticcheck lacks in the same areas:
`bool-literal-in-expr` also flags `found && true`, `empty-block` an empty `switch`, `useless-break`
a `break` that ends a `select` case, `modifies-value-receiver` a changed receiver that is read
again, and `defer` a deferred call chain.

**Project config.** `staticcheck.conf` files are read only when the project opts in with
`"tools": { "staticcheck": { "precedence": ["project"] } }`. Then each package's merged
configuration decides which checks report there (its `checks` list, as staticcheck reads it) and
its initialisms, dot-import and status-code lists apply. A file that does
not parse is a `go/go-lint-failed` tool error that names it. revive has no project file it finds
on its own (its command line reads a `-config` path or the user's home config), so nitpicker reads
none and the settings above are fixed.

**Fixtures.** `languages/go/lint/fixtures` holds, for every check that runs, a file with a line
that fails (marked `// want <check>`) and the allowed form, which must pass every check. The lint
program's Go test fails when a marked line is not reported, when any other line is, or when a
check has no fixture. `fixtures/legacy` (Go 1.14) and `fixtures/next` (Go 1.27) hold the checks
that apply only before or after a Go version. A revive rule must be either in the list that runs
or in the off list of the lint program's tests, so a revive upgrade that adds a rule fails until
someone decides it.

## Own rules

nitpicker's own analyzers run in the lint program as the `go-rules` tool, for the forms no linter
above settles. Each message names the allowed form and ends with its exception entry. They follow
the project's choices and never flag them: `testing` or testify assertions, the logger (`log/slog`,
zap, zerolog, logrus, go-kit log, klog, logr, hclog, charmbracelet log and apex log are
recognised by package), table-driven or separate tests, and the
`cmd/`, `internal/`, `pkg/` layout.

| Rule                                     | Reports                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Allowed form                                                                                                                                                                                                                                                                                                                                                                                               |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `panic-for-failure`                      | `panic` in a non-test file outside `main` (in package main), `init`, a `default` clause and functions named `Must` or `MustX` (also `must`, `mustX`); re-panicking a `recover()` value, wrapped or not, is allowed                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | return an error                                                                                                                                                                                                                                                                                                                                                                                            |
| `logged-and-returned`                    | in a non-test file, a logger call that takes a local error variable, followed in the same block by a `return` of that error (as is or wrapped) with no assignment to it, `return` or `break` in between                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | return it wrapped with `%w` and log it where it is handled, or log it and handle it                                                                                                                                                                                                                                                                                                                        |
| `unowned-goroutine`                      | a `go` statement (in test files too, where it is a goroutine the test leaves behind) whose function neither takes nor uses a `sync.WaitGroup`, errgroup, channel or `context.Context`, directly, through its receiver's fields or in the body of the function it calls                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | `wg.Go(...)`, an errgroup's `Go`, or a context the caller cancels or a channel the caller reads                                                                                                                                                                                                                                                                                                            |
| `context-outside-entry`                  | `context.Background()` or `context.TODO()` in a non-test file of a package other than `main`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | take `ctx context.Context` first and pass it on                                                                                                                                                                                                                                                                                                                                                            |
| `sleep-to-wait`                          | `time.Sleep` in a non-test function that started a goroutine (`go`, `wg.Go`, an errgroup's `Go`) on a path that reaches it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | wait on the WaitGroup, errgroup, channel or context                                                                                                                                                                                                                                                                                                                                                        |
| `cleanup-skipped`                        | in a non-test function named `Close`, `Shutdown`, `Stop`, `Dispose`, `Disconnect`, `Teardown`, `Cleanup`, `Destroy` or `Release`, an `if err := x.Close(); err != nil { return ... }` (or `err := x.Close()` followed by that `if`) whose block is followed by another release call (`Close`, `Shutdown`, `Stop`, `Disconnect`, `Terminate`, `Unsubscribe`, `Dispose`, `Destroy`, `Release`, `Quit` on a method that returns `error`) or a `x = nil` reset, so the first failure skips them                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | run every release and join the errors with `errors.Join`, or `defer` one close per resource. An exception fits only when a failed release should abort the remaining ones.                                                                                                                                                                                                                                 |
| `pending-not-closed`                     | a map whose values are channels, as a field of a struct declared in a non-test file that has a `Close`, `Shutdown`, `Stop`, `Dispose`, `Disconnect`, `Teardown`, `Cleanup`, `Destroy` or `Release` method, when no such method ranges over the field and closes or sends to each channel, or passes the field to a call (a helper; `clear`, `delete`, `len` and `cap` do not count)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | close or send an error to every channel in `Close`, then clear the map. An exception fits only when the channels are closed elsewhere before the owner closes The map must be named like `pending`, `inflight`, `waiters` or `replies`; helper methods that Close calls and local aliases are followed.                                                                                                    |
| `untrimmed-request-text`                 | a non-test function that reads request text (`r.URL.Query().Get`, `r.FormValue`, `r.PostFormValue`, gin `Query` and `PostForm`, echo `QueryParam`, fiber `Query`) into a variable assigned once, or directly, and passes it to a lookup: a `Find...By...`, `Search...`, `Lookup...` or `Get...By...` function, an ent `...Contains`, `...HasPrefix` or `...EQ` predicate, or the arguments after the SQL of a `database/sql`, sqlx, pgx or gorm call; reported once per variable. A key or finder field named like an identifier (`id`, `uuid`, `token`, `code`, `slug`, `status`, `type`) is skipped. Quiet when the read is wrapped in `strings.TrimSpace`, which is also how one handler helper that reads every query value cleans the text for the whole application                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `ticker-not-stopped`                     | a `time.NewTicker` in a non-test file, not returned or passed to a call, whose variable, struct field or composite-literal field never has `Stop` called on it anywhere in the package (also an unassigned `time.NewTicker(...).C`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | keep the ticker in a variable and `defer ticker.Stop()`, or call `Stop` on the field in `Close`. An exception fits only when the ticker lives as long as the process A ticker passed to a function that stops it, a `Stop` method value and an alias count as stopped.                                                                                                                                     |
| `once-keeps-error`                       | a `sync.Once.Do` in a non-test file whose function literal assigns an `error` to a struct field or a variable declared outside it, and a `sync.OnceValues` whose function returns an `error`: the first failure (a dial that times out) is kept for every later caller until the process restarts                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | guard the initialiser with a mutex and reset on failure, or retry through `singleflight`. An exception fits only when a startup failure should stay failed The identity form of the reset is not checked.                                                                                                                                                                                                  |
| `map-only-grows`                         | a map field of a struct that holds a `sync.Mutex` or `sync.RWMutex`, written with `m[key] = value` (a non-constant key) in a non-test method outside `New*`, `init*`, `register*`, `setup*` and `load*` functions, when no function of the package passes the field to a call (`delete`, `len`, `clear` or a helper) or assigns it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `delete` the entry when its request, session or run ends, bound the map (check `len` before the write) or use a cache with eviction. An exception fits only for a registry filled at startup `m[k]++` is a write; `len`, `json.Marshal` and `maps.Clone` are reads and only a `len` check in an `if` bounds the map; `load*` writers are startup only when called from constructors; aliases are followed. |
| `mutable-package-state`                  | a package-level variable declared in a non-test file that non-test code outside `init` changes: assigns (also as a `range` target), increments, writes through (`cache[key] = value`, `config.Mode = ...`), `delete`s, `clear`s or `copy`s into, takes the address of, or calls a method on when it is a `sync.Once` or `sync.WaitGroup`; reported once, at the declaration. A swap in a test, `init` assignments, atomic values, `sync.Map`, `sync.Pool` and a mutex do not count (the state a mutex guards is reported itself)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | keep the state in a value the caller creates and passes in; `sync.OnceValue` for a lazy value                                                                                                                                                                                                                                                                                                              |
| `init-side-effect`                       | each statement of a `func init()` in a non-test file that calls something for its effect, starts a goroutine (which `unowned-goroutine` may report too), defers or sends, inside branches and loops too; a call to a `Register...` or `MustRegister...` function (a driver or format registry) and assignments are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | a setup function that `main` or a constructor calls; initialize variables in their declaration                                                                                                                                                                                                                                                                                                             |
| `lone-interface`                         | an interface declared in a non-test file that a function of the package returns as its named type, with exactly one implementation among the package's non-test types (a generic type counts when it has the methods); implementations in other packages are not visible, and interfaces that are sealed (an unexported method, or a method on an unexported type of the package, as functional options are), constraints and interfaces with no methods are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | return the concrete type and declare the interface where it is consumed                                                                                                                                                                                                                                                                                                                                    |
| `any-in-exported-signature`              | in a non-test file, an exported function, or an exported method of an exported type, that returns `any` (generic functions too), or whose `any` parameter it asserts or type-switches to a concrete type; variadic `...any`, parameters passed on untouched or only checked for an interface, and methods whose type implements an interface (declared in the package's imports) that has the method are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | the concrete type, or a type parameter with a constraint                                                                                                                                                                                                                                                                                                                                                   |
| `generic-package-name`                   | a package named `helper`, `helpers`, `utility`, `commons`, `manager` or `managers`, reported on its folder (from the first hand-written non-test file); a package of only test or generated files is not reported. revive `package-naming` reports `util`, `utils`, `common`, `misc`, `interfaces` and `types`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | a package named for what it provides                                                                                                                                                                                                                                                                                                                                                                       |
| `get-prefixed-getter`                    | an exported method `GetX()` (not `GetOrX`) of an exported type, with no parameters and one result, whose type implements no interface (declared in the package's imports) that has the method                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `X()`                                                                                                                                                                                                                                                                                                                                                                                                      |
| `http-without-timeout`                   | in a non-test file, `http.Get`, `http.Post`, `http.Head`, `http.PostForm`, a use of `http.DefaultClient` (comparing it or assigning it or its `Timeout` is not a use), and an `http.Client` built as a literal, with `new` or as a zero `var` without a non-zero `Timeout`, unless the same function sets `Timeout` on the variable or field it was assigned to. A `Transport` with its own timeouts still leaves reading the body unbounded, so it does not count. Go's top-level `http.Get` cannot take a context, so there is no per-call form as in the TypeScript preset                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `&http.Client{Timeout: 10 * time.Second}`, built once and passed in                                                                                                                                                                                                                                                                                                                                        |
| `http-value-case`                        | in a non-test file, a value read by `Header.Get(name)` (`net/http` `Header` or `textproto.MIMEHeader`) of a header whose value is case-insensitive (`Content-Type`, `Accept*`, `Content-Encoding`, `Transfer-Encoding`, `Connection`, `Upgrade`, `Cache-Control`, `Authorization`, `Host`, `Origin`, `Forwarded`, `X-Forwarded-Proto` and the like), or the `Host` of a `url.URL` or `http.Request`, directly or through a local that is never assigned again (also behind `strings.TrimSpace`), compared with a string literal by `==`, `!=`, `strings.HasPrefix`, `HasSuffix`, `Contains`, `Index`, `slices.Contains` or a `switch`, or used as the key of a map; also `strings.HasPrefix(name, "__Host-")` or `"__Secure-"` without `strings.ToLower`, a `filepath.Ext` or `path.Ext` used as the key of a map named `mime` or `contentType` without `strings.ToLower`, and an index of a `Header` with a key that is not in canonical form (`r.Header["content-type"]` finds nothing). `strings.EqualFold`, `strings.ToLower` and `mime.ParseMediaType` on the way clear it. `Header.Get` canonicalises the name and is never reported, an HTTP method is case-sensitive and not part of the rule, and `url.Parse` lowercases `Scheme`, so a `Scheme` is reported only when the literal has capitals (`u.Scheme == "HTTPS"` never matches); `Hostname()` counts like `Host`                                                                                                                                                                   | `strings.EqualFold(r.Header.Get("Content-Type"), "application/json")`, or `mime.ParseMediaType`                                                                                                                                                                                                                                                                                                            |
| `hand-split-http-header`                 | in a non-test file, a structured header (`Accept*`, `Content-Type`, `Cache-Control`, `If-None-Match`, `If-Match`, `Cookie`, `Forwarded`, `Content-Disposition`) read with `Header.Get` and split by `strings.Split`, `SplitN` or `Cut` on `,` or `;`, directly or through a local that is never assigned again. A library that is itself the parser takes an exceptions entry                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `mime.ParseMediaType(value)`, `http.ParseCookie(value)`, or a negotiation package for `Accept`                                                                                                                                                                                                                                                                                                             |
| `pair-split-drops-rest`                  | in a non-test file, `strings.Split(text, ":")[1]` or `strings.Split(text, "=")[1]`, directly or through a local that is indexed with `[1]` and is not compared with a length of 2 (`len(parts) != 2`, `== 2`, `> 2`) or with 3 or more (`len(parts) < 3`) or sliced from the second element on: the second part is cut at the next separator, so a URL, a message with several colons or base64 padding loses its tail. Not reported: `strings.Cut`, `SplitN(text, sep, 2)`, other separators, constant receivers and receivers named like a clock (`time`, `clock`, `duration`, `hhmm`, `ratio`, `aspect`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `strings.Cut(text, ":")`, `SplitN(text, ":", 2)`, or reject other part counts                                                                                                                                                                                                                                                                                                                              |
| `delimited-lookup-key`                   | in a non-test file, a map index (read, write, `m[k]++`) or `delete` on a `map[string]...` whose key is built from two or more non-constant `string` operands and a punctuation delimiter: `a + ":" + b`, `fmt.Sprintf("%s:%s", a, b)` (`%s` and `%v` verbs; `%q` is not reported) or `strings.Join([]string{a, b}, ":")`, directly or through a local assigned once. Not reported: struct and array keys, numbers (`strconv.Itoa`) and parts from `net/url`, `encoding/hex`, `encoding/base64`, `crypto/sha256` and `hash/fnv`, id-like names (ending in `id`, `uuid`, `hash`, `index`, `count`, `len`, `size`), one text part, name-like parts (`pkgPath`, `symName`) joined with `.`, `@` or `#`, and composite literal keys                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | a struct key (`type key struct{ a, b string }`), `[2]string{a, b}`, or escape the parts first                                                                                                                                                                                                                                                                                                              |
| `host-port-colon-split`                  | in a non-test file, `strings.Split`, `SplitN`, `Cut` or `Index` with `":"` on a string named `host`, `hostname`, `authority`, `origin` or `*Host`, a `.Host` field (`r.Host`, `u.Host`) or a read of the `Host` or `X-Forwarded-Host` header (`r.Header.Get`). A function that calls `net.SplitHostPort`, `net.JoinHostPort`, `net.ParseIP`, `netip.ParseAddr` or `ParseAddrPort`, or has a string with `[` or `]`, is not reported, and neither are `LastIndex`, `address` and `addr` names                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `net.SplitHostPort(host)` (a missing port is an error to handle), `url.Hostname()` and `url.Port()`, or `netip.ParseAddrPort`                                                                                                                                                                                                                                                                              |
| `newline-only-line-split`                | in a non-test file, `strings.Split`, `SplitN`, `Cut`, `Index` or `LastIndex` (and the `bytes` versions) with `"\n"` on text read from a file: the result of `os.ReadFile`, `ioutil.ReadFile` or `io.ReadAll` of an `*os.File`, converted with `string(...)`, trimmed or lower-cased, directly or through a local assigned once. A function with a `\r` in a string or a `bufio.NewScanner` is not reported, and neither is text the program built or received as an argument                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `bufio.Scanner` (it drops `\r\n`), `strings.ReplaceAll(text, "\r\n", "\n")` first, or `strings.TrimSuffix(line, "\r")` per line                                                                                                                                                                                                                                                                            |
| `byte-cut-splits-rune`                   | in a non-test file, a string cut `text[:n]` or `text[0:n]` (not a `[]byte`, not a cut of 0 or 1 bytes) under a guard on the same text, only when the cut is joined to a `...` or `…` literal or the text is named like prose (`title`, `description`, `message`, `text`, `summary`, `label`, `body`, `content`), an enclosing `if len(text) > n` (also `>=`, `&&`, flipped) or an earlier `if len(text) <= n { return }`, when the cut end contains the compared bound (`max-3` counts): the cut counts bytes and can land inside a multi-byte character, so the result is invalid UTF-8. A function that converts to `[]rune`, or uses `unicode/utf8` or a grapheme package, is not reported, and neither are names such as hash, hex, base64, uuid, digest, slug, token and id, a cut that is compared with a literal, or a cut inside `fmt.Errorf` or `errors.New`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | cut on runes (`string([]rune(text)[:n])`), step back with `utf8.RuneStart`, or use a grapheme package                                                                                                                                                                                                                                                                                                      |
| `io-in-loop`                             | in a non-test file, a `database/sql` (`DB`, `Tx`, `Conn`), pgx (`Conn`, `Tx`, `Pool`, also pgxpool), sqlx (`DB`, `Tx`, `Conn`), gorm (`DB`) or `net/http` client call in a `range` over a slice or map, a `range len(x)`, or a `for` whose condition compares with `len(x)`, also inside a function literal run in the loop. Not reported: a call in a goroutine or a `Go(...)` task (errgroup, WaitGroup), a prepared `sql.Stmt` (the database/sql bulk form), ranges over an array, a composite literal or a package-level variable (fixed lists such as migrations), over a count or a channel, and a call the loop leaves after (`return` or `break` right after it, or `if err == nil { return ... }`: first success, failover). A local slice literal is still reported.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | one batch call (`WHERE id = ANY($1)`, `IN (...)`, `COPY`, `pgx.Batch`, a bulk endpoint), or the calls run concurrently under an errgroup with `SetLimit`                                                                                                                                                                                                                                                   |
| `query-per-parent-resolver`              | in a package that uses gqlgen, a method of a generated field-resolver type (a receiver type whose name ends in `Resolver`, other than the query, mutation and subscription resolvers) with a `context.Context` and a pointer to the parent as its first parameters, that makes a database or HTTP call (the same calls as `io-in-loop`) whose arguments come from the parent, when the parent type is returned as a slice somewhere (a field of a struct, a method result of the package or of the model package). Not reported: a parent that is never part of a list (a `currentUser` root field), a resolver that calls a dataloader (`Load`, `LoadMany`, `LoadAll`, `LoadThunk`) and a query that does not use the parent (a context or error variable built from the parent does not count; the arguments of earlier calls in the chain, as in gorm `Where(..., obj.ID).Find(&x)`, do). A `Load` call silences the rule only on a receiver typed or named like a loader. Not recognised: Relay connection types (`Edges` and `Node`, where the parent is never in a slice) and a parent that is not a pointer                                                                                                                                                                                                                                                                                                                                                                                                                                | a dataloader batched per request (`dataloaden`, `graph-gophers/dataloader`) or the data the parent already carries                                                                                                                                                                                                                                                                                         |
| `writes-without-transaction`             | in a non-test file, two writes on different tables in one function that opens no transaction (`Begin`, `BeginTx`, `BeginTxx`, `Beginx`, gorm `Transaction`) and takes no `Tx` as a parameter: `Exec`/`ExecContext` on `database/sql`, sqlx (also `NamedExec*`, `MustExec*`) and pgx (`Exec`, `CopyFrom`) handles, and gorm `Create`, `Save`, `Update*`, `Delete` and `Exec` on a `*gorm.DB` field of a struct or a package variable. The table comes from the statement text (`INSERT INTO`, `UPDATE`, `DELETE FROM`, a constant) or from the gorm model (`Model(&X{})`, `Table("x")`, the argument of `Create`). Reported once, at the second write. Not reported: writes to the same table, a table that cannot be read (a built query, a statement that starts with a comment or `WITH`), a schema prefix (`public.orders` is `orders`), writes in different branches of an `if` or `switch` or where the first one is followed by a `return` in its own block, and a gorm `*DB` that is a parameter or local variable (it may already be the transaction)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | one transaction for both writes (`db.BeginTx` and `tx.ExecContext`, gorm `db.Transaction`) or the caller's transaction passed in; one statement when it can do both                                                                                                                                                                                                                                        |
| `write-outside-transaction`              | in a non-test file, the same writes through the outer `*sql.DB`, `*sql.Conn`, sqlx or pgx pool handle inside a function that has an open `*sql.Tx`, sqlx `Tx` or `pgx.Tx` (a parameter, or a variable declared before the write in a scope that still contains it, so a callback's `tx` does not count after the callback), and a gorm write through a handle declared outside the callback of `Transaction` (`s.db.Create` instead of the callback's `tx`). A write after the top-level `tx.Commit()` or `tx.Rollback()` of the function and a write through a prepared statement are not reported; a `*gorm.DB` from `Begin()` is not tracked                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | the open transaction for the write; a write that must survive a rollback (an audit row) is the exception                                                                                                                                                                                                                                                                                                   |
| `failing-item-stops-job`                 | in a non-test file, in a scheduled or queue job (a function passed to robfig/cron `AddFunc`, gocron `NewTask` or `Do`, machinery `RegisterTask` or `RegisterTasks`, or any function or literal with a `*asynq.Task` parameter), a `range` over a slice or map whose body assigns the error of a database or HTTP call (the same calls as `io-in-loop`) and then returns, breaks (unlabeled, not out of a `switch`), `panic`s or calls `log.Fatal*` or `os.Exit` in `if err != nil`, so the first failing item ends the run. Not reported: a failure branch that `continue`s or only records the error (`errors.Join`, a slice of failures), a loop over a composite literal or a package-level variable, calls the rule cannot classify (an enqueue through a project helper), a function that no scheduler registers, robfig `AddJob`, `Schedule` and `FuncJob` registrations, and a loop held in a helper the job calls. The loop is reported once, at the `range`. A loop fixed per item still reports `io-in-loop` unless its calls are batched, enqueued or excepted                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | record the failure per item and `continue` (collect with `errors.Join` and return after the loop), enqueue one task per item, or batch the calls (see `io-in-loop`)                                                                                                                                                                                                                                        |
| `swallowed-error`                        | in a non-test function that does not return an `error`, an `if err != nil` (any error, not an `errors.Is` or `errors.As` check) whose body only logs (a logger call that does not exit, `fmt.Print`, or `fmt.Fprint` to `os.Stdout` or `os.Stderr`), `continue`s, assigns literals or returns nothing or literals (`return false`, `return 0`, `return ""`, `return nil`). A named constant (`return defaultPort`), any other call and a `return` in a function that returns an `error` (nilerr's case) are handling                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `repeated-string-literal`                | the third and later uses in a non-test file of a string literal of 5 or more characters with a letter or digit. Not counted: constant declarations, imports, struct tags, `case` values, map and struct keys, index keys (`m["key"]`), the value of a `type`, `kind`, `tag` or `variant` key, a comparison with a field of that name (`node.Kind == "refund"`), log attribute keys, the first argument of a translation call (`T`, `Translate`, `Localize`...), format templates (a `%` verb), MIME types, HTTP methods, encodings and time layouts                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `generic-name`                           | a type or a file (its name without `.go` and a `GOOS` or `GOARCH` suffix) in a non-test file whose last word is `util`, `utils`, `utility`, `utilities`, `helper`, `helpers`, `manager`, `managers`, `common`, `commons`, `misc` or `miscellaneous` (a trailing `Funcs`, `Methods`, `Base` and the like is dropped first, and version words are ignored). `ContextManager`, a manager of an `Authentication`, `Transaction`, `Cache`, `Entity`, `Session`, `Connection`, `Lock` or `Resource`, a type that embeds or is defined from a type with the same last word, and a file named like its package are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `todo-without-issue`                     | a `TODO`, `FIXME`, `XXX` or `HACK` at the start of a comment line, or followed by `:` or `(`, with no issue reference right after it (`TODO(#123)`, `TODO: PROJ-123`, a URL); test files too. go-critic `todoCommentWithoutDetail` gives way to it on the same line                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `forwarding-method-alias`                | a method in a non-test file whose only statement calls another method of the same type, on the same receiver, with all of its parameters in order, and returns the result unchanged, with the same signature; methods without parameters and methods an interface of the package or its imports asks for (`Write` forwarding to `write` for `io.Writer`) are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `hardcoded-secret`                       | in a non-test file, a string literal (also concatenated, converted to `[]byte` or a `cmp.Or` fallback) assigned to a secret name (`password`, `token`, `apiKey`, `signingKey`... the shared definition in `shared/naming/secret-words.mts`, mirrored in `rules/secrets/spec.go`) in a declaration, an assignment, a struct or map literal, `os.Setenv`, `flag.String`, a `SetDefault` call or a function that only returns it, when the text looks like a secret (letters and digits, or three kinds of characters) and is not a placeholder, a URL or a name. gosec `G101` is off in favour of it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `credential-shape`                       | a string literal in a non-test file shaped like a real credential: an AWS access key, a GitHub, Slack, Stripe or OpenAI token, a private-key block, or a password inside a URL or an `Authorization` value                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `secret-in-log`                          | in a non-test file, a logger call, `fmt.Print`, `fmt.Fprint` to `os.Stdout` or `os.Stderr`, `fmt.Errorf`, `errors.New` or `panic` that is given a secret-named string, byte slice, struct or map (a variable, a field, `os.Getenv("API_TOKEN")` or a log attribute such as `slog.String("token", value)`), also inside `fmt.Sprintf`, concatenation and composite literals. Constants and status names (`hasToken`, `isSecret`) are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `unindexed-foreign-key`                  | in a non-test file, a GORM model's (a struct with a `gorm` tag or an embedded `gorm.Model`, or with an `ID` or `primaryKey` field in a package that imports GORM) foreign-key field (a belongs-to key, or the key a has-one or has-many relation reads, found as GORM finds it: `foreignKey`, then `<Field>ID` or `<Model>ID`) that is not the first field of a `primaryKey`, has no `unique` and leads no `index` or `uniqueIndex` (lowest `priority` first; one with `where` or `expression` does not count); and an ent edge that holds a foreign key (a `Unique` edge whose other side is not, or a unique `edge.To` with no inverse) that no `index.Edges`, `index.Fields` on its `Field`, unique field first `field.ID` column, or first column of the unique index ent adds to a `Through` edge schema leads, or an `edge.To` without an inverse, whose key sits on a schema with no edge to index it by. Not reported: many-to-many, polymorphic and `constraint:-` relations, ent one-to-one edges, ent schemas whose edges, indexes or mixins cannot be read (a non-constant name, a mixin with its own edges or indexes, or one returned by a function), schemas `entsql` skips, modules whose migrations or sqlc schema files (under the module's folder) declare foreign keys (`foreign-key-index` checks those), MySQL-only modules, and modules whose non-test code (outside `testdata`) sets `DisableForeignKeyConstraintWhenMigrating` or `IgnoreRelationshipsWhenMigrating` to `true` or migrates with `WithForeignKeys(false)` | `gorm:"index"` on the key field; `index.Edges("owner")` in the ent schema's `Indexes()`                                                                                                                                                                                                                                                                                                                    |
| `test-without-assertion`                 | a `Test` function, or a testify suite method `TestX`, that never fails on its own: no `t.Error*`, `t.Fatal*`, `t.Fail*` or `t.Skip*` call, no testify `assert`/`require` call (or one of another `assert` or `require` package whose functions take a `TestingT`), no gomega `Expect` or `Eventually`, no call that is handed a `*testing.T` (a helper, `suite.Run`, a subtest function passed by name to `t.Run`) and, in a suite, no call to a method of the suite's own type. Subtests count toward their test                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `conditional-assertion-in-test`          | in a test, a subtest or a function of the same test file that a test calls: the first assertion inside an `if` whose body does not call `t.Error`, `t.Fatal` or `t.Fail` directly (`if resp != nil { if resp.Code != 200 { t.Error(...) } }`, `if resp != nil { assert.Equal(...) }`), when neither its condition (`if assert.NotNil(t, resp)`), its `else` nor a later statement asserts; the same for a `switch` or `select` clause, when a clause or a missing `default` leaves a path without an assertion; and the first assertion in a loop (also in a subtest or closure in the loop). `if got != want { t.Errorf(...) }` and a `switch` of such checks are assertions, not conditions. Loops that cannot run zero times are fine: a `for` with no condition or whose constant start passes its constant bound (`i := 0; i < 3`, `i := 3; i > 0`), a `range` over a positive constant, and a `range` over a non-empty literal table (a composite literal, or a variable set to one and never assigned again) whose assertions all run in `t.Run` subtests                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `skipped-test-without-reason`            | in a test file, `t.Skip()`, `t.SkipNow()` or a skip with an empty string, on a `*testing.T`, `B`, `F` or `testing.TB`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `switched-off-test`                      | a skip at the top level of a test or subtest (also inside `if true` or `if` on a boolean constant of the project), so the test always skips; a skip under a real condition (`if testing.Short()`) is fine. It replaces `skipped-test-without-reason` on the same line                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `sleep-in-test`                          | `time.Sleep` or a bare `<-time.After(d)` statement with a non-zero delay, directly in a test, a subtest or a function of the same test file that a test calls and hands a `*testing.T`; a sleep in a goroutine, a fake's method, a handler or another function literal, and anything inside a `testing/synctest` bubble, where time is virtual, is not reported. A `<-time.After` that is a `select` case is a timeout, not a sleep                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `copied-constant-in-test`                | in a test file, a string or number literal whose value equals a constant of a non-test file the test can see: a package-level constant of the package under test, or an exported constant of a package of the same module that the file imports. Not reported: constants of a group that uses `iota`, integers from -10 to 10, strings under 3 characters, the test file's own constant declarations, struct tags, import paths, `t.Run` names, format strings, and a literal whose comparison, call or table row also uses the constant (the pinning form)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | the constant, or an expression on it; to pin a contract value, `if Limit != 50 { t.Fatalf(...) }` or `assert.Equal(t, 50, Limit)`                                                                                                                                                                                                                                                                          |
| `max-value-overflow`                     | in a non-test file, a `+`, `*`, `+=` or `*=` on integers where an operand is `math.MaxInt`, `MaxInt32`, `MaxInt64` or another constant equal to its type's maximum, or a variable, field or parameter of the package that is set to one (an assignment, a keyed literal field, or an argument a call in the same package passes to a parameter), and the result is an index, slice bound, `make`, `min` or `max` argument or comparison operand, directly or through a local that is used that way; a conversion to a wider type, an earlier comparison of the operand against the maximum or a bound such as `len(text)-start` (a sign check does not count), and an earlier `min` clamp are not reported. Callers in other packages are not followed, and Go has no default parameter values                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | compare without adding (`width >= len(text)-start`), check the sentinel before the arithmetic, or clamp with `min`                                                                                                                                                                                                                                                                                         |
| `pattern-translation`                    | in a non-test file, a chain of two or more `strings.ReplaceAll`, `strings.Replace` or `strings.NewReplacer(...).Replace` steps on one value whose replacements are regex wildcards (`.*`, `[^/]*`, `.`) that reaches `regexp.Compile`, `MustCompile`, `MatchString` or `Match` (directly, through `+`, `fmt.Sprintf` or a variable used that way), or whose replacements are `%` and `_` (a SQL `LIKE` pattern), when no step escapes first: a root that is a call with `escape` or `quote` in its name (`regexp.QuoteMeta(glob)`), or a replacement such as `\%` or `\_`. Constant text, a single replace and a chain that never reaches a regexp are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `regexp.QuoteMeta(value)` first, then restore the wildcards from their quoted form (`\*` to `.*`); for `LIKE`, escape `%`, `_` and the escape character first and add an `ESCAPE` clause; or tokenise the pattern                                                                                                                                                                                          |
| `expanding-replacement`                  | in a non-test file, `ReplaceAllString` or `ReplaceAll` on a `*regexp.Regexp` whose replacement is not a constant (not a string constant and not a literal of constant bytes) and is not `strings.ReplaceAll(value, "$", "$$")` or a package-level variable initialised with a constant: `$1`, `${name}` and `$$` in the value are expanded. `ReplaceAllLiteralString` and `ReplaceAllStringFunc` are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | `ReplaceAllLiteralString` or `ReplaceAllLiteral`, or escape the dollars with `strings.ReplaceAll(value, "$", "$$")`                                                                                                                                                                                                                                                                                        |
| `unescaped-html-value`                   | in a non-test file, a string that holds an HTML tag and is built with `+` or `fmt.Sprintf`/`Fprintf` (`%s` or `%v`) from a value that is not a constant, a number or the result of a call with `escape`, `encode`, `sanitize`, `html` or `quote` in its name (or ending in `Text`, `ID` or `LineNumber`, or `url.URL.String()`). Not reported: `Fprintf` straight to an `http.ResponseWriter` (gosec G705 owns it) and an argument of a `Replace` call (`expanding-replacement` owns it)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `html.EscapeString(value)`, or `html/template`, which escapes by default                                                                                                                                                                                                                                                                                                                                   |
| `copy-pasted-tests`                      | in a test file, the third and later top-level `TestX` functions (and the third and later `t.Run("name", func(t *testing.T) {...})` statements of one block) whose bodies are the same once string, number, rune, `true`, `false` and `nil` literals (and a minus sign before a number) are ignored; the same receiver type counts for suite methods. A table-driven test (one `t.Run` per row in a loop) is the allowed form, and tests that differ in a call are not copies. Counterpart of `nitpicker/no-copy-pasted-tests`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `max-value-overflow`                     | in a non-test file, a `+`, `*`, `+=` or `*=` on integers where an operand is `math.MaxInt`, `MaxInt32`, `MaxInt64` or another constant equal to its type's maximum, or a variable, field or parameter of the package that is set to one (an assignment, a keyed literal field, or an argument a call in the same package passes to a parameter), and the result is an index, slice bound, `make`, `min` or `max` argument or comparison operand, directly or through a local that is used that way; a conversion to a wider type, an earlier comparison of the operand against the maximum or a bound such as `len(text)-start` (a sign check does not count), and an earlier `min` clamp are not reported. Callers in other packages are not followed, and Go has no default parameter values                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | compare without adding (`width >= len(text)-start`), check the sentinel before the arithmetic, or clamp with `min`                                                                                                                                                                                                                                                                                         |
| `unchecked-response-json`                | in a non-test file, `json.NewDecoder(resp.Body).Decode(...)` where `resp` is a `*http.Response` a function of the same body assigned (`http.Get`, `client.Do`), and nothing has used `resp` before it other than `resp.Body` (no `resp.StatusCode`, `resp.Status`, `resp.Header`, no function handed `resp`). A response parameter, a decoder over another reader and `io.ReadAll` then `json.Unmarshal` are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | check `resp.StatusCode` (or `resp.Status`) first and return an error with it                                                                                                                                                                                                                                                                                                                               |
| `nan-only-guard`                         | in a non-test file, `math.IsNaN(x)` on a local defined from `strconv.ParseFloat`, a float division by a non-constant, or a float product of two non-constants, when the function never calls `math.IsInf` or `math.Inf` and never compares `x` with `<`, `>`, `<=` or `>=`: `+Inf` and `-Inf` pass `IsNaN`. Reported on the `math.IsNaN` call                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `math.IsInf(x, 0)` next to `math.IsNaN(x)`, or a range check                                                                                                                                                                                                                                                                                                                                               |
| `negative-count`                         | in a non-test file, `strings.Repeat`, `bytes.Repeat`, `slices.Grow` or `make` of a slice (length or capacity) whose count is a signed subtraction of two non-constants, a sum that contains one, or a local assigned once from one, with no dominating guard: not reported inside either branch of an `if` (or after an `if` that returns) whose condition mentions both sides or the local, a `make` whose left side is `len(...)`, and `max(0, ...)` is not a subtraction. A right side that is a constant is not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `max(0, a-b)`, or `if pad := a - b; pad > 0 { ... }`                                                                                                                                                                                                                                                                                                                                                       |
| `index-bound-off-by-one`                 | in a non-test file, `i > len(x)` (or `len(x) < i`) as an `                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |                                                                                                                                                                                                                                                                                                                                                                                                            | `operand or the test of an`if`with no`else` whose body leaves (`return`, `break`, `continue`, `goto`, `panic`), when `x[i]`is read in a later operand or later in the same block, and`i <= len(x)`(or`len(x) >= i`) in an `&&`chain or`if`whose later operand or body reads`x[i]`: `i == len(x)`passes the check and the read panics. Not reported: slicing and insertion positions, another slice, a function that also checks`i >= len(x)`or`i < len(x)`, a reassigned `i`, and a body that does not leave | reject with `i >= len(x)`, accept with `i < len(x)` |
| `backoff-shift-overflow`                 | in a non-test file, `x * (1 << n)` (either order) where `n` is a plain name that nothing in the function bounds (a comparison with a limit, or `min(n, k)` with `k` at most 30) and either `n` or the function is named like a retry (`attempt`, `retry`, `tries`, `backoff`, `delay`, `wait`, `sleep`, `failure`): the shift wraps and the product overflows for a large attempt count, so the delay turns negative. Not reported: a shift of a constant, a bounded exponent and names that do not look like a retry                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | cap the exponent (`min(attempt, 20)`), compare it with a limit first, or stop growing at a maximum delay                                                                                                                                                                                                                                                                                                   |
| `wall-clock-elapsed`                     | in a non-test file, a local defined with `time.Now().Unix()` (also `UnixNano`, `UnixMilli`, `UnixMicro`) whose every use is subtracted from another `time.Now().Unix()` read (or from a local defined that way), when the difference is compared, recorded (`Observe`, `Record`, `Timing`) or passed on as a duration. Not reported: a timestamp that is stored, sent or compared with a stored value, and `time.Time` values (`time.Since` reads the monotonic clock)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | keep the `time.Time` and use `time.Since(start)`                                                                                                                                                                                                                                                                                                                                                           |
| `prefix-without-boundary`                | in a non-test file, `strings.HasPrefix(x, base)` where the argument is named like a directory (`dir`, `root`, `base`, `home`, `tmpdir`) or is built from a path-shaped text and does not end in a separator, a bare origin literal such as `"http://localhost"`, `strings.HasSuffix(host, domain)` where the argument is a host name with no leading dot. An equality test of the same two values in the condition, a character check after the prefix (`x[len(base)] == '/'`), an argument that ends in a separator or is assigned one in the function, a `strings.HasPrefix(domain, ".")` check in the function, a check inside a `filepath.WalkDir` callback on the walked root, and `strings.Contains(path, "node_modules")` are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | `x == base                                                                                                                                                                                                                                                                                                                                                                                                 |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | strings.HasPrefix(x, base+"/")`, `host == domain    |     | strings.HasSuffix(host, "."+domain)`, or `filepath.Rel` |
| `unanchored-affix-replace`               | in a non-test file, `strings.Replace(x, old, new, 1)` where `old` is a file suffix literal (`.git`, `.json`) and `new` is `""`, or `old` is a directory-named value or a part of a parsed `*url.URL` (`u.Port()`, `u.Host`). Not reported: `ReplaceAll`, a replace in a function that also calls `HasPrefix`, `HasSuffix`, `CutPrefix`, `CutSuffix`, `TrimPrefix`, `TrimSuffix`, `Contains` or `Index` with the same pattern                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `strings.TrimSuffix(name, ".git")`, `strings.TrimPrefix(path, root)`, or set the field on the parsed URL                                                                                                                                                                                                                                                                                                   |
| `case-mismatched-lookup`                 | in a non-test file, a map index or `slices.Contains`/`slices.Index` whose key is `strings.ToLower(x)` or `strings.ToUpper(x)` in a collection built from literals of another case or filled from a range over a parameter without normalizing, and a collection filled with the normalized key but read with the key as written. A collection of literals in the key's case and one filled with the normalized key are not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | normalize both sides where the collection is built, or compare with `strings.EqualFold`                                                                                                                                                                                                                                                                                                                    |
| `precondition-message-names-other-value` | in a non-test file, an `if x == nil`, `x == ""`, `len(x) == 0` or `x == 0` with no `else` whose body returns or panics with an `errors.New` or `fmt.Errorf` message that starts with the name of another variable in scope (`name must not be nil`). Not reported: a message that also names the checked value, a name that ends in the same word as the checked one, a checked variable assigned from the named one, and a first word that is not a variable in scope                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | check the value the message names, or change the message to name the value that is checked                                                                                                                                                                                                                                                                                                                 |
| `malformed-query-text`                   | in a non-test file, SQL text built from literal parts (`+`, `+=`) where a comparison operator or `LIKE`/`IN`/`BETWEEN` ends the text or is followed by `AND`, `OR`, `ORDER`, `GROUP` or `LIMIT` with no operand, an `INSERT` whose literal column and value lists differ in length, or two literal parts that join into one word (`ORDER` + `BY`). A fragment that a later statement extends is not reported                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | a bind placeholder after each operator, one value per column, and a leading space on each appended fragment                                                                                                                                                                                                                                                                                                |
| `unpaged-listing`                        | in a non-test file, an AWS SDK `ListObjects`, `ListObjectsV2` or `ListObjectVersions` call, or a go-redis `FTSearch` or `FTSearchWithArgs` call without `Limit`, when the function never reads a page marker (`NextContinuationToken`, `IsTruncated`, `Marker`, a paginator, a `LimitOffset`) and the input sets no `MaxKeys`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `s3.NewListObjectsV2Paginator`, a loop on `NextContinuationToken`, or `FTSearchOptions{LimitOffset: n, Limit: m}` in a loop; an existence check passes `MaxKeys: 1`                                                                                                                                                                                                                                        |
| `nil-branch-fall-through`                | in a non-test file, an `if x == nil` (also `nil == x`, a field `s.f == nil`) with no `else` and no init, in a block, whose body does something (a call, an assignment to another variable, `++`, a send) and does not leave (no `return`, `break`, `continue`, `goto`, `panic`, `os.Exit`, `log.Fatal*`/`log.Panic*`, `runtime.Goexit`, and no assignment to the value), when a later statement of the same block reads a field of the value, calls a method on it or dereferences it (`*x`) before it is compared with `nil` or assigned again. A package-level variable or a receiver field whose branch calls a function other than a print, log or write call is not reported, since the call may set it. Uses in function literals and in later blocks, and nil-safe pointer methods, are not told apart                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `return` (or `else`) in the nil branch, or assign a replacement                                                                                                                                                                                                                                                                                                                                            |
| `self-recursion`                         | in a non-test file, a function or method that calls itself, or two or more functions or methods of one package that call each other (`IsEven` and `IsOdd`); a function passed to a `slices`, `sort` or `maps` helper counts as called. Not reported: a call inside a function literal handed to `time.AfterFunc`, a call through an interface or a function value, and test files. A cycle is reported once, on the call of the function declared first                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | loop over attempt numbers for a retry or poll, loop over a worklist (`for i := 0; i < len(pending); i++ { pending = append(pending, children...) }`) for a tree walk, a loop that appends or `slices` and `maps` helpers for flat data. An exception fits only when the recursion is bounded and deliberate                                                                                                |
| `uninjectable-delay`                     | in a non-test file, `time.Sleep(d)` or `time.After(d)` where `d` is built from a package constant of 500 ms or more, inside an exported function, or a method of an exported type, that takes no parameter that can carry the delay (a `time.Duration`, an options struct, or a name such as `delay`, `interval`, `opts`, `ctx`) and whose receiver has no such field; a test of it waits the delay out. Accept the delay as a parameter, or a field or option that defaults to the constant.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `mutating-method-in-domain`              | in a non-test file of a package whose import path has a `domain` segment (and no `adapter`, `adapters`, `infrastructure` or `infra` segment, the scope of the `domain-imports-*` rules), a function that changes a slice or map parameter: `append(p, ...)`, `sort.Ints`, `sort.Strings`, `sort.Float64s`, `sort.Slice`, `sort.SliceStable`, `sort.Sort`, `sort.Stable`, `slices.Sort`, `slices.SortFunc`, `slices.SortStableFunc` or `slices.Reverse` on `p` (also through a conversion such as `sort.IntSlice(p)`), `p[k] = v` or `p[k]++` on a map, `delete(p, k)` and `clear(p)`. The first change of each parameter is reported. Not reported: a parameter assigned (other than by `p = append(p, ...)`) before the change, so `p = slices.Clone(p)` first is the allowed form, a slice or map made and filled in the same function, receivers, and slice element writes `p[i] = v`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | build a new value: `append(slices.Clone(p), x)`, `slices.Concat(p, more)`, `slices.Sorted(slices.Values(p))`, `maps.Clone(p)` changed before it is returned                                                                                                                                                                                                                                                |

`unindexed-foreign-key` is the Go counterpart of the TypeScript `nitpicker/no-unindexed-foreign-key`,
the Python `unindexed-foreign-key` and the Java and Kotlin `JpaUnindexedForeignKey`: only MySQL
indexes a foreign-key column by itself. sqlc projects declare their tables in SQL, which the
`foreign-key-index` repository check reads.

The rules above run in every project: the Go preset does not measure whether a project opens transactions or uses a scheduler, so nothing is gated on it. The check-then-write form of #791 (a read that decides a write to the same table without a lock or atomic statement) is not built, because Go has no recognizer for a read that decides a write and a guess would flag ordinary code.

Not covered in the Go preset, because Go has no measurement of a project's own conventions today and the
shapes are not precise without one: queries and in-memory loops that skip the project's soft-delete or
visibility filter, and routes without the project's auth requirement, both of which follow the majority form
of the project; retries after an optimistic-lock conflict that resend a stale object, since Go has no
standard conflict exception or retry idiom to recognise (ORMs return plain errors, and each project wraps
its own retry); and async methods that block the caller or wait on their async twin, a Java and Kotlin
future shape that Go does not have.

Left to linters, so not rebuilt here (gosec comes with GO2's next part, #976): `%w` and
`errors.Is`/`errors.As` (errorlint, SA1032, `deepequalerrors`), contexts in structs and contexts as the first parameter
(containedctx, revive `context-as-argument`), `defer` in a loop (revive `defer`, SA9001), naked
returns (revive `bare-return`), mixed receivers (recvcheck) and string-built SQL (gosec). Of the
guards every preset shares (GO6, #419), unused parameters (revive `unused-parameter`), boolean flag
parameters (revive `flag-parameter`; Go has no keyword-only parameters, so the allowed form is two
functions or a named type), commented-out code (go-critic `commentedOutCode`, #1003), discarded
errors (errcheck with `blank`), empty error checks (revive `empty-block`) and `return nil` after an
error check (nilerr) are left to the linters too, and so are temporary files a test leaves behind
(usetesting asks for `t.TempDir()`).

**Fixtures.** `languages/go/lint/fixtures/go-rules` holds a failing and an allowed form for each
rule, checked like the linters' fixtures. A linter fixture whose code an own rule also reports
carries both rules on its `// want` line. `fixtures/stubs` holds minimal stand-ins for zap, zerolog,
errgroup, pgx, GORM and ent, so the fixtures build without downloads.

Go has no map collector that fails on a nil value (the Java `Collectors.toMap` null check), so no rule covers it.

## Facts

The metrics program writes, per `.go` file, its top-level functions, types, constants and variables
(methods are not listed) and the names the file uses: names defined in another file of the same
package, `alias.Name` selectors into packages of the same module (an import of the module path or a
path below it), dot imports, and names a file defines and uses itself. From these the adapter builds
the shared facts (`shared/rules/facts/`, see "Facts schema" in [internals](internals.md)), so the
fact rules the other presets run reach Go with the same definitions. Names are resolved without type
information: a local variable that shadows a package-level name is seen as local, and a struct key
in a composite literal (`Item{Name: name}`) counts as a use of a package-level `Name` if there is
one, which can only hide a finding.

**Published packages.** A package's exported API counts as used, and tests count as its callers,
when other modules can import it: the module path can be fetched (its first element has a dot, such
as `github.com/...` or `example.com/...`), the package is not `main`, and no element of its import
path is `internal`. A module named `shop` or code under `internal/` is judged in full.

**`test-only-export`.** An exported top-level name of a package that is not published, which only
`_test.go` files use, fails. Go compiles a package's files together and has no file-level import, so
a whole file is never judged, only its declarations. A function marked `//export` (cgo) or
`//go:linkname` is an entry point. Unexported test-only code is left to `deadcode`.

**Copies across packages.** The packages of a module count as one package, as Python's modules do:
outside build-constrained files, two files cannot define one top-level name in the same Go package,
so a copy sits in another package. `duplicate-definition` fails a used top-level function with the
same name and the same code in two files (one too small for the duplicate scan below), and asks to
keep one in a package and import it. `sibling-copy-edit` fails a function of 20 tokens or more that
a change edits away from its unedited copy in another package (at least 80% the same tokens before
and after): edit both, or move them into one. Types and constants are not compared, since packages
often declare their own small type or constant of one name. Files with a build constraint
(`//go:build`, `_linux.go`) are left out: they are platform variants of one function, not copies.
`exported-name-collision` does not apply: Go code names another package's export through the
package (`billing.Total`), so two exports with one name never meet unqualified, and a file that dot
imports two packages exporting one name does not compile.

**Condition logic and copies from syntax trees.** `decided-condition`, `duplicate-branch` and
`near-duplicate`, with `shorter-condition`, `result-slip` and `integer-slip`, read the syntax trees of the non-test, non-generated `.go` files, which the metrics
program does not give: they come from web-tree-sitter with the tree-sitter-go grammar (MIT,
WebAssembly, kept compressed in `core/tooling/tree-sitter/grammar/` next to the Java
and Kotlin ones), in the same node shapes as the Java and Kotlin trees, so every fact the shared
engine learns applies to Go unchanged (see [internals](internals.md#near-duplicate-engine-sharednear-duplicates)).
Findings are `facts/decided-condition`, `facts/duplicate-branch`, `facts/near-duplicate`,
`facts/shorter-condition`, `facts/result-slip` and `facts/integer-slip`, and take an exception as printed.

- `decided-condition` learns from `if` and `else`, guard clauses that return, break or continue,
  an `if init; cond` (the variables of the init statement are new ones: `if err := f(); err != nil
{ return err }` tells nothing about an outer `err`), `if err != nil` (a fact about `err` only),
  a `switch` (a tag switch gives each case its label and `default` the other labels, a switch
  without a tag its cases in order), the left side of `&&` and `||`, a name just set with `:=`, `var`
  or `=` (until it is written again), the test of a `for` loop, and `len` and `cap` (whole
  numbers, never negative). `int`, `int8` to `int64`, `uint`, `uint8` to `uint64`, `uintptr`,
  `byte` and `rune` are integers (`x > 3 && x < 4` cannot hold) decided as fixed-width
  bit-vectors: `int` is 64 bits, Go does not promote narrow types, unsigned arithmetic wraps and
  compares as unsigned, and an untyped constant takes the type of the operand next to it
  (`var n int8 = 127; n+1 > n` is always false); shifts and `&^` stay opaque. Other numbers, a named
  integer type (`type Count int`) included, are reals that may be NaN. A name
  that is declared in an inner scope again is a different variable. A name whose address is taken
  (`&x`), that a closure captures, or that a method is called on (`c.Inc()` may take its address)
  is forgotten at every call and every write through a pointer or a field; a channel send or
  receive counts as a call. A function with a `goto`, and a function the grammar cannot parse, is
  not read.
- `shorter-condition` reads the same trees: an `&&`/`||` condition with at most 6 operands, none
  with an effect or able to panic, that a truth table or the solver proves equal to a shorter one
  (`n > 3 && n > 5` is `n > 5`), and the guard merges of `duplicate-branch` below, as report-only
  findings.
- `result-slip` reads an index search of `strings`, `bytes` or `slices` (`Index`, `IndexByte`,
  `IndexRune`, `IndexAny`, `IndexFunc` and the `Last` forms) tested with `> 0`, `>= 1`, `<= 0` or
  `< 1`, which misses a match at position 0; nothing is reported when the function reads the first
  element (`s[0]`) or tests the same search `== 0`. `strings.Compare`, `bytes.Compare` and
  `cmp.Compare` return exactly -1, 0 or 1, so a sign-only check has no Go form.
- `integer-slip` reads a difference of integers compared with 0 by order (`a-b > 0`, which wraps
  for `int64` and for any unsigned type; `a-b == 0` is always the same as `a == b`) and a remainder
  tested against a positive value (`x%2 == 1` misses a negative `x`), for parameters never
  reassigned and with the guards before it known; sizes from `len` and `cap` are bounded. Each
  integer is read at its declared width (`int` is 64 bits), a local has no known range and is
  skipped, and `math.Abs` is a float function, so it has no slip.
- `duplicate-branch` compares the cases of a `select`, and reads the `if` chains and `switch`es for
  shared leading or trailing statements and guard merges. A case that ends in `fallthrough`, the
  case it falls into, and the cases of a type switch are not compared, and nothing is moved out of
  a `select` or a `switch` with a `break`.
  Arms or cases with the same whole body are left to revive: `identical-branches` (the two-arm
  `if`/`else`; go-critic's `dupBranchBody` is left out for it), `identical-ifelseif-branches` (an
  `else if` chain) and `identical-switch-branches` (the cases of a `switch`, with or without a tag).
- `near-duplicate` reads each function and method (the receiver is its first parameter). Copies
  that differ only in a number type (`int`, `int64`, `float32`, `float64`, `uint8`, `any`, a type
  parameter) are a type-specialized family and are left out, as are files with a build constraint.
  Package-level names resolve to `<package folder>#<name>`, imports to their path, so two packages
  that call their own `helper` are two different calls.

Where these overlap a tool that already runs, the tool keeps the single-expression form and this
rule the rest: go-critic `badCond` (`x < 10 && x > 20`) and staticcheck SA4000 and SA4014 (the same
operands, or the same condition twice in an `else if` chain) report a pair inside one expression
that the engine would also decide; revive `identical-branches`, `identical-ifelseif-branches` and
`identical-switch-branches` the arms and cases with the same body; revive
`constant-logical-expr` and `identical-ifelseif-conditions` the same as SA4000 and SA4014. A
finding both report fails twice, and one exception for each lifts it.

**`doc-comment-content`.** A doc comment on a top-level function, method, type, constant or
variable, or on a struct field or interface method, fails when it only restates its name
(`// Close closes.`) or its prose runs past 10 lines. The Go scan does not report whether a
declaration is a type, so the larger 20-line budget the shared rule gives type declarations does
not apply. The text is read with `go/doc/comment`:
directives (`//go:generate`, `//export`, `//nolint:...`) are not part of it, list items and
headings count as prose, and an indented code block or a `Deprecated:` paragraph is not counted
and says more, so a comment with one is never reported as restating its name. `_test.go` and
generated files are not read, and neither is the package comment. The exception takes it as
printed, `facts/doc-comment-content`.

**`no-production-runtime`.** A `_test.go` file that runs no production code fails: neither it nor
a test helper it reaches through the imports and same-package names above uses a non-test file of
the module. The judge is the same one the other presets use (`shared/rules/test-runtime/`), so a
test that only checks the standard library, a stub or another test helper is reported, and a test
under an `e2e` or `contract` folder is left out. Every Go import links
the package, so `type-only-production-dependency` does not apply.

**`public-alternative-bypass`.** Go has no index file, but an exported type alias of a subpackage's
type is a re-export: `type Order = orders.Order` in package `shop` makes `shop.Order` the public
name. A file outside `shop` and its subpackages that imports `shop/orders` for `Order` goes around
it, and fails with the import path to use instead. Package `main` is the composition root and may
import any package. Packages under `internal/` are already closed to outside importers by the
compiler, so only aliases add an entry point.

**`unused-option`.** Go has no default parameter values; its optional inputs are the exported fields
of an options struct (a struct whose name ends in `Options` or `Opts`; a field with a struct tag is
data, not an option) that an exported function or
method takes, and the functional options of a package (exported `With...` functions that return the
element type of an exported function's variadic parameter). An option no code of the module sets
fails: no composite literal names the field (an unkeyed literal sets every field), no assignment or
`++`/`--` writes it, no code takes its address (`flag.IntVar(&options.Port, ...)`), and no code
calls the `With...` function. Taking the address of a whole options value (`json.Unmarshal(data,
&options)`) sets every field. Tests count as setters only for a published
package, as for `test-only-export`. The lint program reads this with type information, so a field
set through an alias or a variable of the options type counts.

## Design rules

The shared deep-module design rules (listed in [`spec/checks.md`](../spec/checks.md)) read two more
lists of the Go facts, `types` and `callables`, that the metrics program writes under `design` in
`inspect.json` (`languages/go/inspect/design/`). A `.go` file is a module, a package is not. Test
files, generated files and files with a build constraint (`//go:build`, `_linux.go`) are not read,
and neither are files that do not parse.

The program types what it can prove without the compiler: package-level names, imports of the
module's own packages, parameter and receiver types, struct fields, and local variables whose every
assignment agrees on one type (`x := New()`, `var x T`, `x := y.Field`, `for _, x := range xs`). A
call on a value it cannot type, a function value, a dot import, a type alias or a generic type
argument is left out rather than guessed, so the rules see less, never more.

- A struct is a `class` (it has methods) or `data` (it has none); a named type with constants of its
  type (`type Status int` with `const (Open Status = iota; ...)`) is an `enum` with those `cases`; an
  interface is an `interface` with bodyless methods; every file with a top-level function is a
  `module` that owns them, and its package-level variables are its fields.
- Exported means a capitalised name, and a method also needs a capitalised type. A field is private
  when its name is lower case, and mutable when its type is a slice, a map or a pointer.
- A method's owner is its receiver type, wherever in the package the method is declared. Methods
  promoted through an embedded struct or interface of the project resolve to the embedded type, and
  an embedded type is a supertype.

**`mutable-state-escape`.** A caller in another file that changes the value an exported method
returned fails when that value is a private slice, map or pointer field of the receiver
(`return c.items`). A change is an element or field assignment (`lines[0] = x`, `cfg.Timeout = 3`,
also `++` and `+=`), `delete`, `clear` or `copy` on it, and `sort.*`, `slices.Sort*`,
`slices.Reverse`, `maps.DeleteFunc` or `maps.Copy` called on it, made directly on the call or on a
local that holds the result and is never reassigned. `append` is not a change: it copies unless
the capacity is left over, which the rule cannot see. A method of the same type is the owner even
in another file of the package, so it may change the value. Return a copy (`slices.Clone`) or add
the operation to the owner.

**`context-threading`.** Report-only. A function whose parameter is a struct or interface of the
project with 5 or more fields (or methods) and that passes it whole through 2 or more functions, one
in another file, which together read at most a third of those fields. A use is `ctx.Field` or
`ctx.Method()` (it reads `Field` or `Method`), or the value (`ctx`, `&ctx` or `*ctx`) as an argument
of a function or method the program resolved. Any other use makes the evidence incomplete and the
chain is not reported: returning or storing the value, a composite literal, a closure that captures
it, an unresolved callee, a variadic or spread argument. A comparison with `nil` is not a use.

**`caller-protocol`.** Report-only. The same 3 or more method calls, in the same order, on one value
of a struct or interface of the project, repeated by 3 or more functions in 2 or more files. The
value is a parameter or local (`s`), a field of the receiver (`this.session`, which is `r.session`)
or the receiver itself (`this`); a call on the result of another call has no value to group by and
is left out. Methods promoted from an embedded type are steps of the embedding value, and a call
through an interface value is a step of the interface.

**`protocol-contract`.** Fails a call that breaks a lifecycle listed in `protocols` (see
[Design signals](usage.md#design-signals)): an `open` method of the type without a `close` method
on every exit, or a listed step before `open`. A deferred close call counts as closing on every
exit, and so does a `defer func() { ... }()` whose body makes the close call, also inside an `if`
(`if c, err := Open(); err == nil { defer c.Close() }`), a loop or a function literal. A close call
that is not deferred does not count (a `return` before it skips it). A `return` of the value (also
as the first result of `(T, error)`), or a value held in or stored into a field of the receiver
(`s.conn = c`), hands the lifecycle over and is not reported. Two calls in different
arms of one `if`, `switch` or `select` never run in one execution, so a step on one arm is not
before an `open` on the other. A contract on an interface also covers the structs of the project
that implement it, and on a struct also the structs that embed it: a struct implements an interface
when its method set (embedded types included) has every method name with the same number of
parameters and results; the methods it implements are entries, like `String` and `Error`.

**`forwarding-chain`.** Report-only. Two or more hops in a row, each in another file, whose whole
body is `return f(a, b)` (or the bare call `f(a, b)` when there is no result) with every parameter
passed in order and nothing else, and that have the same parameter types and result as the function
they call. The call may be a package function (`store.Load(id, limit)`) or a method on a value the
program can type (`s.backend.Fetch(id, limit)`). A hop with a variadic parameter or a spread
argument, a call with another argument (a constant, an expression, a field), a result that is
converted or wrapped, and an unexported hop into an unexported function are not forwarding. Call
the last function directly, or let a hop own something.

**`disjoint-consumer-groups`.** Report-only. A struct (or a file with top-level functions, its module)
whose exported methods, used from other files, split into 2 or more groups of 2 or more that no
caller file uses together and that share no field or helper. The fields a method uses are the
fields of its receiver it selects (`r.rows`); for a top-level function they are the package-level
variables of its own file. A function used as a value counts as a use like a call: passed as an
argument, stored, returned, a method value (`l.Add`), held in a package-level table the caller reads
(`var routes = map[string]func(){"audit": ledger.Audit}`, one level deep), and what a file's
package-level variable initializers and `init` functions call or use count for that file.

**`data-clump`.** Report-only. The same 3 or more parameters (name and type) in 3 or more exported
functions or methods of 2 or more files. A type is written without spaces (`func(int)bool`,
`[]*Item`, `context.Context`), and a struct or interface of the project is its id, so two packages'
`Item` types stay apart. Blank (`_`) and variadic parameters, a method's receiver, entries and
functions of a package other modules can import are left out, and so are numeric parameters with
coordinate names (`x, y, z float64`).

**`repeated-policy-decision`.** Report-only. Two decisions in different files over the same enum or
field that group its constants the same way, with an arm covering 2 or more constants (and, for an
enum, fewer than all of them). A decision is a `switch` on a value, a tagless `switch` whose
cases are `||` chains of `x == C`, or an `if` / `else if` chain of such tests (a lone
`if x == A || x == B` too), all comparing one subject with constants: the constants of an enum
type of the project (`case pay.Card, pay.Paypal:`), or literals and named constants for a field of a
struct of the project (`o.Status == "open"`, subject `Order.Status`). A subject that has an enum
type is the enum, whether it is a variable or a field. A decision with any other arm (a variable,
a call, `!=`, `&&`) is not listed, nor is a `switch` on a type. `default` and the last `else` are
`otherwise`.

**`foreign-state-decision`.** Report-only. Two functions in other files than a struct with methods
that branch on the same 2 or more of its fields. A field is decided when it is selected on a
parameter or local of the struct type (or on a field of the receiver) inside the condition of an
`if` or `for`, the tag of a `switch`, or a case expression of a tagless `switch`; reading it in a
body does not count. Methods of the struct, structs without methods and fields reached through a
call result or a second selector are not judged.

Unexported names count as private even though the other files of the package can reach them, and
callers in the same file as the owner are not judged, as in the other languages.

## Duplicates

jscpd's `go` format runs over the module's non-test, non-generated files, and the renamed-clone pass
runs it again over a copy with names, strings, runes and numbers normalized, as in the other
presets: a clone of at least 100 tokens fails even when every name was changed. Import blocks,
composite literals that hold only data, and code that only repeats Go boilerplate (struct fields,
`if err != nil {`, `return nil, err`, constructors that assign fields, getters) do not count.
`_test.go` files never count. Folders the go tool skips (`testdata`, `vendor`, names that start
with `.` or `_`, nested modules) are always skipped, and `duplicates.skippedFolders` (default
`testdata` and `vendor`) names more. A
project's `.jscpd.json` applies with `"tools": { "jscpd": { "precedence": ["project"] } }`.

## Coupling and features

`stability-direction` runs on the package graph: one unit per package folder, an edge for each
import of another package of the module by a non-test file. Every file counts whatever its build
constraints, because a dependency in `poll_windows.go` is still a dependency of the package. A
package that depends on a less stable package fails, on its `doc.go` (else its first file that is not generated), and the
message suggests an interface the stable package owns.

`layout.featureRoots` and `layout.sharedRoots` (defaults `**/features` and `**/shared`) feed
`shared-used-by-one-feature`: a file under a shared root that only one feature uses, directly or
through other shared code, fails. A blank import (`import _ ".../shared/drivers"`) counts as a use
of every file of the package. The same layout feeds the feature boundary rules every preset runs
(see [Stability direction](usage.md#stability-direction) and the
[checks table](../spec/checks.md#custom-rules)): `feature-internal-import` (a file outside a feature
uses a package below the feature's top package; the public face of `features/billing` is the package
directly in that folder), `shared-imports-feature` (a file under a shared root uses a feature) and
`feature-cycle` (a use between two features that closes a cycle of features). The compiler already
enforces `internal/` visibility and rejects package import cycles, so the preset has no rule for
either; a cycle of features is still possible, since a feature holds several packages.

A file in a package folder with a `domain` segment (and no `adapter`, `adapters`, `infrastructure`
or `infra` segment) keeps to the domain rules every preset runs (see
[Domain boundaries](java-preset/domain-boundaries.md)): it imports no adapter package of the module
(`domain-imports-adapter`), no `os`, `os/exec`, `net`, `syscall` or `plugin` (`domain-imports-io`),
no database, HTTP, RPC, messaging or cloud client such as `database/sql`, `net/http`, pgx, GORM,
go-redis, Kafka, gRPC or the AWS SDK (`domain-imports-client`), no logger such as `log`, `log/slog`,
zap, logrus or zerolog (`domain-imports-logger`) and no random source such as `math/rand` or
`crypto/rand` (`domain-imports-random`). An id library (`google/uuid`, `gofrs/uuid`, ulid, xid,
ksuid) counts only when the file calls a generator such as `uuid.New` or `ulid.Make`; `uuid.Parse`,
the `uuid.UUID` type and the name-based `uuid.NewSHA1` are values. Value types and sentinel errors
of the I/O and client packages (`net.IP`, `net.ParseIP`, `sql.NullString`, `sql.ErrNoRows`,
`http.StatusOK`, `os.ErrNotExist`) do not count either. Go has no framework container, so
`domain-imports-framework-context` does not apply, and `domain-reaches-io` (I/O reached through a
helper outside the domain) is not run for Go yet. Tests and generated files are left out.

## Dead code

`deadcode` (golang.org/x/tools) runs when the module has a `main` package, with `go.buildTags`. Each
function no `main` package of the module reaches is a `deadcode/unreachable-func` finding; calls from
tests do not count. It is dropped when:

- the function is exported and its package is published (another module may call it);
- `test-only-export` already reports it;
- it is marked `//export` (cgo) or `//go:linkname`;
- staticcheck already reports it as U1000 (unused code);
- its file has build constraints (`//go:build`, or a `_linux.go`-style name), or a file with build
  constraints uses it: `deadcode` sees one platform and set of tags, and that code may be live on
  another.

A module without a `main` package is a library: its exported API is its entry point and `deadcode`
does not run. A folder's package is named after its files without build constraints, so a
`//go:build ignore` generator in `package main` does not turn a library folder into a `main` package. A method only a constrained file calls can still be reported; add an exception for it.
`deadcode` runs only when the code compiles.

## Module requirements

`go mod tidy -diff` (Go 1.23 or later) compares `go.mod` with what the module's packages import. A
`require` it would remove is `dependencies/unused-dependency` on its `go.mod` line, and a direct
`require` it would add is `dependencies/unlisted-dependency`; both name `go mod tidy` as the fix.
A change of only the `// indirect` marker, of the `go` line or of `go.sum` is not a finding.
`unresolved-import` does not apply to Go: the compiler rejects an import no package provides, which
is a `build/compile-error`. When `go mod tidy` fails without printing a diff (for example when it
cannot reach the module proxy, or Go is older than 1.23), the snapshot is a `go/go-mod-tidy-failed`
tool error and, as with any step that fails, holds no other findings.

## Exceptions

The top-level `exceptions` take a finding as it is printed, `<tool>/<rule>` (`vet/printf`,
`deadcode/unreachable-func`), as in the Java preset, plus the shared rules (the function, type, file
and folder limits, `slow-test`, `duplicate-clone`, `stability-direction`, the fact rules,
`unused-dependency`, `unlisted-dependency`, `no-production-runtime`, `unused-option`, the repository checks, and `changed-branch-coverage`,
`crap-score-limit`, `crap-coverage-unknown`, `mutant-survived` and `mutant-nocoverage` with the
`function` they name). Every vet, staticcheck, errcheck, modernize, gosec, revive, deadcode, catalog linter,
go-rules, limit, coverage, CRAP, mutation and slow-test message ends with its exception entry, for
example `{"rule":"vet/printf","paths":["shop/label.go"],"reason":"..."}`. Format findings,
compile errors and `no-tests-ran` have no exception route: run the formatter, fix the build, or
add a test.

## Config keys

| Key                                                      | Meaning                                                      |
| -------------------------------------------------------- | ------------------------------------------------------------ |
| `go.formatters`                                          | `gofmt`, `gofumpt` and/or `goimports`; pins the format check |
| `go.buildTags`                                           | build tags passed as `-tags` to vet and the tests            |
| `tools.gofumpt.precedence`, `tools.goimports.precedence` | read the formatter's options from the golangci-lint config   |
| `tools.staticcheck.precedence`                           | read the project's `staticcheck.conf` files                  |
| `tools.jscpd.precedence`                                 | read the project's `.jscpd.json` for the duplicate scan      |
| `layout.featureRoots`, `layout.sharedRoots`              | the feature layout the feature rules read                    |
| `testConsole.allow`                                      | test output messages `test-console-output` accepts           |
| `protocols`                                              | the lifecycles `protocol-contract` checks                    |
| `duplicates.skippedFolders`                              | folder names the duplicate scan skips                        |
| `thresholds`, `exclude`, `exceptions`, `legacyInventory` | shared with every preset                                     |

`react` and `i18n` (TypeScript only) and the other `layout` keys (Go packages follow the module, so
there are no source roots to set) are config errors with `"preset": "go"`, each naming its reason.

## Tests of the preset

- Unit tests next to the adapters (`languages/go/adapters/**.test.mjs`), the metrics program's
  own Go tests (`languages/go/inspect/inspect_test.go`, `languages/go/inspect/mutants/`) and the
  lint program's fixture tests (`languages/go/lint/lint_test.go`).
- End-to-end suites in `languages/go/adapters/e2e/`, run with `npm run test:go` (they need Go on the
  `PATH` and skip without `NITPICKER_GO_E2E=1`). They build throwaway git repositories and run
  the real CLI on them: a clean change, gofmt, vet, a compile error, a nested function next to an
  untouched legacy one, exceptions, failing and slow tests, build tags, gofumpt from a golangci-lint
  file, a change that adopts gofumpt, a missing toolchain, the linters' findings and messages, a
  `staticcheck.conf` that is ignored until the project opts in; on an application module, a
  renamed copy, an exported function only tests call, an unexported function only tests call, and
  an unused function reported once; a branch outcome no test takes, a tested change next to an
  untested legacy function, a branch exception, an untested branchy function's CRAP score, a
  surviving mutant on a changed line, a change whose tests kill every mutant, a test change that
  lets a mutant the base caught survive, and mutants skipped because their tests fail; and a new
  data race, a race the merge base already had, and cgo turned off. CI runs them in the `go-e2e`
  workflow.

## Remaining slices

| #   | Slice                                           | Scope                                                                                                                                                                                                                                                             |
| --- | ----------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| GO1 | Base (#414)                                     | This document: done.                                                                                                                                                                                                                                              |
| GO2 | Linters (#415)                                  | Parts 1 to 4 done: staticcheck, errcheck, modernize, the extra `golang.org/x/tools` passes, gosec, revive and the first catalog linters (see [Linters](#linters)). Next: the rest of the permissively licensed `go/analysis` linters (#977), in the same program. |
| GO3 | One-way rules (#416)                            | Done: errors, concurrency, package state, design, HTTP timeouts and I/O in loops (see [Own rules](#own-rules)).                                                                                                                                                   |
| GO4 | Coverage, CRAP and mutation (#417)              | Done (this document).                                                                                                                                                                                                                                             |
| GO5 | Duplicates, coupling, dead code, modules (#418) | Done: see [Facts](#facts) through [Module requirements](#module-requirements).                                                                                                                                                                                    |
| GO6 | Shared guards and test honesty (#419)           | Done: `duplicate-definition`, `sibling-copy-edit` and `doc-comment-content` (see [Facts](#facts)), `test-console-output` (see [Tests](#tests)), the source guards and the test-honesty rules (see [Own rules](#own-rules)).                                       |
| GO7 | Race detector (#433)                            | This document: done.                                                                                                                                                                                                                                              |

## Known limits

- One module per run: the module at the project root. A nested module (its own `go.mod`) and a
  `go.work` workspace's other modules are not analyzed.
- Generated files are listed but not measured, format-checked, linted or duplicate-scanned; they
  still compile and vet, and the names they use count as uses.
- Mutants run one after another, each a `go test` of its test packages, so mutation testing costs
  roughly one test run of those packages per mutant on the changed lines. Go's build cache keeps the
  unchanged packages compiled.
- A weakened test is found only in its own folder: a test that tests another package through its
  API (a black-box test in another folder) does not get that package mutated whole.
- A branch point under a `//line` directive that moves it to another line or file is not measured,
  because its profile blocks name the directive's position.
- Branch and CRAP findings are keyed by their file and function. Moving a function to another file,
  or turning it into a method, makes its legacy findings new.
- The tools are built from the Go module proxy on first use, so the first run needs network access
  (or a `GOPROXY` the project sets) and takes longer. The lint program needs Go 1.27, so a project
  on an older toolchain downloads it once with `GOTOOLCHAIN=auto`.
- gosec's SQL rules G201 and G202 match a query built in an assignment or an expression statement,
  not one built inside a `return` statement; G701 still reports request input that reaches the query.
- The linters type-check for the host's `GOOS` and `GOARCH`, so unconvert can report a conversion
  that is needed on another platform (a `syscall.Stat_t` field that is `int64` on linux/amd64 but
  not on 32-bit targets); such a file takes an `exceptions` entry.
- tparallel asks a test whose subtests call `t.Parallel()` to call it too, which a test that
  uses `t.Setenv` or `t.Chdir` cannot do; such a test makes its subtests serial or takes an
  `exceptions` entry.
- The linters run on the whole module for both snapshots; a finding is new when its message and
  line text are new, as for vet.
- The race detector finds only the races the tests exercise, on the interleavings that happen in
  that run. A race the merge base has but its run did not hit shows as new on head. A base whose
  tests failed treats head's races outside the changed lines as unknown on the base, as it does
  coverage and slow tests.
- A race is keyed by its functions and reported on the file of its first access, so moving one of
  the racing functions to another file or package makes the race new.
- No rule yet for an environment variable tested only for being set
  (`v, ok := os.LookupEnv("X"); if ok {`), which counts an empty value as set; the other presets
  report it (`nitpicker/no-undefined-only-env-check`, `env-none-only-check`,
  `pmd/SpringNullOnlyConfigCheck`). It belongs to the one-way rules of GO3 (#416);
  `os.Getenv("X") != ""` is the allowed form.

## Troubleshooting

- [Troubleshooting](go-preset/troubleshooting.md)
