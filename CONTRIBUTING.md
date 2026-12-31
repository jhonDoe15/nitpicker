# Contributing

Thank you for wanting to help! You don't need to write code: if nitpicker complained about code that is
correct, telling us is one of the most useful things you can do. If you do want to change something, open an
issue first, so we can agree on the idea before you spend time on it.

## Report a problem

[Open an issue](https://github.com/jhonDoe15/nitpicker/issues/new) with:

- the shortest piece of code that shows the problem, without anything private from your work;
- the message nitpicker printed, or the one you expected;
- your nitpicker version and the language.

A mistake that nitpicker missed is worth reporting too.

## Make your first change

You need [Node.js](https://nodejs.org) 22.19 or newer, and Git.

1. Fork the repository, and untick "Copy the `main` branch only" when GitHub asks. Clone your fork, and start a
   branch from `integration`, which holds the newest work.
2. Install what the project needs, and check that a small test passes:

   ```sh
   npm ci
   npx vitest run --config vitest.config.mts scripts/docs-examples
   ```

3. Make your change, and run the tests that belong to it in the same way. For documentation, put `docs` at the
   end of the command instead of `scripts/docs-examples`. For code, build the engine first, as
   [Running the checks](#running-the-checks) shows, because many tests need it.
4. Commit with your [GitHub noreply address](https://github.com/settings/emails), so your own address stays
   private.
5. Open a pull request, and change its base branch from `main` to `integration`. Name the issue it fixes, such
   as `Fixes #123`, and say how you checked it.

Fixing a sentence in the documentation is a good way to start, and needs nothing more than this. If you
want to add, loosen or remove a rule, read [how we choose the rules](docs/mindset.md) first.

The rest of this page is for looking things up. You don't have to read it all before you start.

## Repository layout

One npm package (`nitpicker`) serves every language; the package root is the repository root.

- `core/`: the engine (base/head comparison, fingerprinting, scheduling, reports, the CLI) and the
  tool helpers every language shares (`core/tooling/`: jscpd, the git base diff, the runner
  arguments, the tree-sitter grammars and the runner-language kit in `runner-language/`, which
  hands the config to a language's runner analyzers).
- `shared/`: language-neutral policy and custom rules (`rules/`), the table of oldest supported versions (`support/`), the finding policy that applies
  `exclude`, exceptions and the legacy inventory (`findings/`) and the report readers every
  language shares (`ingest/`: SARIF, format checks, lizard CRAP, structure reports). It imports
  neither `core/` nor `languages/`.
- `languages/typescript/`: the ESLint/strict preset (`preset/`) and the TypeScript analyzers
  (`adapters/`).
- `languages/javascript/`: what the JavaScript preset changes in the TypeScript pipeline (JSDoc
  rules, ESLint dialect, preset constants) and its `js-clean` fixture.
- `languages/java/`: the Gradle init script and `StructureMetrics.java` (`gradle/`), the Java
  analyzer (`adapters/`) and the report ingesters (`ingest/`). The Kotlin preset is the same code
  with Kotlin tools added (`kotlin-*.mjs`).
- `languages/python/`: the nitpicker-owned ruff config (`ruff/`), the Python analyzer (`adapters/`),
  the coverage.py report ingester (`ingest/`) and the `ast`-based structure and complexity script
  (`metrics/`); it reuses the generic ingesters in `shared/ingest/` and
  `shared/function-reports/`.
- `languages/go/`: the Go analyzer (`adapters/`) and the `go/ast` metrics program (`inspect/`, a Go
  module on the standard library only).
- `languages/rust/`: the Rust preset, whose checks run on the engine, and its lint catalogs.
- `core/languages/`: the only way `core/` and `shared/` reach `languages/`. Each language exports a
  cheap `descriptor.mts` (validation, conventions, labels and the settings core reads), a lazy
  `entry.mts` (analyzers, fixer, notices, recipes) that `language-table.mts` loads with `import()`
  only when a project of its presets runs, and a `reference-source.mts` for the reference
  generator. `core/languages/typescript-runtime.mts` holds the TypeScript services core still
  calls for every preset. `core/languages/language-imports.test.mts` enforces the boundary.
- A language folder imports its own folder, `shared/` and `core/`, never another language folder:
  code two languages use moves to `shared/` or `core/tooling/`. The TypeScript and JavaScript
  folders may import each other, because the JavaScript preset is a dialect of the TypeScript one.
  The `no-cross-language-imports` rules in `.dependency-cruiser.json` fail the self-gate on any
  other such import outside test files.
- `engine/`: nitpicker's own analysis engine, a Rust program with its own
  [README](engine/README.md) and its own conventions. The npm package ships one binary per platform.
- `spec/`, `docs/`, `evals/` and `scripts/`: the language-neutral contract, documentation,
  agent evaluations, [rule proofs](evals/rule-proof/README.md) and maintenance scripts. Not shipped.

Source files carry no comments; formats and protocols that names cannot express are in
[docs/internals.md](docs/internals.md).

Test helpers go in one of two folders next to the tests that use them. `__tests__/` holds helpers
that register Vitest hooks, such as `useJavaPresetProject()`, which builds a fixture project in
`beforeAll` and removes it in `afterAll`. The lint rules treat the folder as test code, and the named timeout
projects in `nitpicker.config.json` include the Java and Kotlin ones, so their hooks get the same
limits as the tests. `test-support/` holds what the tests import without hooks: expected findings,
fixture file contents, and helpers that run a build or summarize a report. Neither folder ships in
the npm package.

## TypeScript sources

Node.js strips the types itself, so a checkout runs `.mts` files with no build step, and `npm pack`
emits a `.mjs` file beside each shipped `.mts` (`scripts/typescript/emit.mjs`) so the package stays
plain JavaScript.

- Import a module by its real name (`./a.mts`); `npm run typecheck` checks every `.mts` file against
  `tsconfig.json`, the flags of the strict preset.
- Use only syntax that Node.js can strip: no enums, namespaces or parameter properties.
- Code that opens a module by path (a worker, a spawned runner, a config file handed to a tool, a
  file list that is hashed) keeps the packaged `.mjs` name and resolves it with
  `checkoutModulePath` or `checkoutModuleUrl` from `shared/paths/checkout-module.mts`, which pick
  the `.mts` source in a checkout when Node.js strips types and the emitted `.mjs` otherwise.
- `npm pack` and the container build run on Node.js 22.14, which cannot strip types: they emit the
  `.mjs` files first (`node scripts/typescript/emit.mjs`, cleaned with `--clean`). Their own
  scripts, `scripts/typescript/emit.mjs` and `scripts/reference/gen-rules.mjs` with the
  `scripts/reference/` modules it imports, `shared/entry/when-invoked.mjs` and
  `shared/lists/items.mjs`, stay JavaScript.
- `npm pack` also copies nitpicker's own TypeScript compilers into `compilers/`
  (`scripts/typescript/ship-compilers.mjs`). See "Shipped compilers" in
  [docs/internals/presets/typescript.md](docs/internals/presets/typescript.md).

## Adding a language

A **language** is a folder under `languages/` with one pipeline. A **preset** is what a user names in the config, and
one language can serve several: `javascript` is a preset of `typescript`, `kotlin` of `java`. The steps below add a
language; a new preset of an existing language needs the preset, its per-preset tables, its skill and its tests.
`languages/rust/` is the smallest complete example. The engine part is in
[engine/README.md](engine/README.md#adding-a-language-to-the-engine).

### 1. Name the preset

Add the preset to `shared/languages/presets.mts`: `PRESET_IDS`, `LanguageId` and `PRESET_DESCRIPTORS` (title, the
file pattern, and the presets whose files it checks). `npm run typecheck` then fails on the
tables typed by preset or language: the descriptor and reference-source registries, the markers in
`core/projects/plan/preset-languages.mts`, `PRESET_TOOLS` in `shared/exceptions/rule-tools.mts`,
`shared/rules/slow-tests/slow-test-fixes.mts` and the CI selector (`scripts/ci/selector/areas.mts` and the tests that
build its per-language objects). Other lists of presets and file extensions are not type-checked, such as
`THRESHOLD_PRESETS` in `shared/config.mts` and the file patterns in `shared/hygiene/`, so search the code for how
`rust` and `.rs` are named.

### 2. Plug the language into core

`core/` and `shared/` reach a language only through `core/languages/`. The types are in
`core/languages/language-entry.mts`.

| File in `languages/<language>/`                 | Exports                          | Register it in                                   |
| ----------------------------------------------- | -------------------------------- | ------------------------------------------------ |
| `descriptor.mts`, loaded with core              | `descriptor: LanguageDescriptor` | `core/languages/descriptors.mts`                 |
| `entry.mts`, loaded when its preset runs        | `entry: LanguageEntry`           | `LOADERS` in `core/languages/language-table.mts` |
| `reference-source.mts`, loaded by the generator | `reference: ReferenceSource`     | `core/languages/reference-sources.mts`           |

The descriptor holds static data and cheap functions. `spanCommands` (the engine command, or the reader, that lists the
functions of the language's files) is required. The other fields are optional: `validate` (checks of the config),
`conventions`, `labels` (of findings from the language's own tools), `isTouchedRule`, `isBroadRule`, `lintTools`,
`fixers` and `layoutRoots`. Existing descriptors also carry named data, such as `settings.exceptionRules`, that core
reads as `DESCRIPTORS.<language>`; #4827 tracks replacing that with hooks, so don't add more of it.

The entry holds the code. `analyzers`, `configureAnalyzer` and `fix` are required. `notices`, `conventions`,
`commands`, `recipes`, `describeProject`, `headFacts` and `doctor` are for languages that need them. A command also needs its
preset in `core/command/checks/check-names.mts`. `nitpicker init` does not find `describeProject` by itself:
`core/init/detection/detect-project.mts` names the languages it describes.

Keep the descriptor light: what it imports loads on every run. Add the language to `LAZY_LANGUAGE` in
`core/languages/test-support/language-closure.mts`, so that a test fails when core starts to import the rest of it
eagerly. `LOADERS` is a partial table and that pattern is a list, so neither the type check nor a test notices when
you leave the language out.

A language folder never imports another language folder. Move code that two languages need to `shared/` or
`core/tooling/`.

### 3. Run the analyzers

A language that runs its checks in its own subprocess uses the runner kit in `core/tooling/runner-language/`, as Go,
Python and Rust do:

- `analyzers/runner-analyzer.mts`: the `RunnerLanguageAnalyzer` shape, the timeouts and `mutationRun` for a mutation
  analyzer that runs after the tests.
- `analyzers/language-files.mts`: `configurationHash` (over the language folder and everything the runner imports),
  `probeVersion` and `PACKAGE_ENTRY`.
- `configured-analyzer.mts`: `configuredRunnerAnalyzer` passes the config to the runner as arguments and hash inputs.
  Call it from `configureAnalyzer`.
- `runner/runner-parts.mts`: tool-error rows, temporary report folders and the runner's own options.
- `precedence-tools.mts`: add the project tools the language can follow to `STYLE_TOOLS`.

The runner reads its arguments with `core/tooling/runner-arguments.mts` and applies `exclude`, exceptions and the
legacy inventory with `applyFindingPolicy` from `shared/findings/finding-policy.mts`. A tool that is missing or fails
is a tool error of its own part, so the other parts still report. Static checks belong on the engine.

### 4. Extend the tables the compiler does not check

- **Shared rules.** Say for each rule whether the preset enforces it: `enforcedBy` in `shared/policy.mts` and the
  columns in `shared/project-rules/`. Add the preset to `OWN_COLUMN_LANGUAGES` in
  `shared/project-rules/fact-rules.mts` first: a preset that is not listed there copies the TypeScript column, and so
  claims rules it does not run. Add its folder to `LANGUAGE_SOURCES` in
  `shared/test-support/rules/rule-emitters.mts`, where `enforced-by.test.mts` looks for the adapters that emit each
  claimed rule.
- **Configuration.**
  - `core/configuration/project-checks/project-markers.mts`: the files that show a project of the language.
  - `toolSettingKeysOf` in `core/configuration/tool-settings.mts`: which `"tools"` entries the preset takes. A preset
    it does not name takes TypeScript's.
  - Exceptions: a restriction in `core/configuration/schema/exception-schema.mts`, mapped in `RULE_RESTRICTIONS` of
    `config-schema.mts`. It reads `settings.exceptionRules` and `settings.lintTools` of the descriptor, so follow
    that until #4827.
  - Precedence: a precedence or an exemption reason for every tool, in
    `core/configuration/precedence/test-support/precedence-exempt-tools.mts`. List the preset's outside tools in `EXTERNAL_TOOLS`
    of `precedence-coverage.test.mts`, and name every exempt tool in `docs/usage.md`.
  - Then run `npm run gen:schema`.
- **Reports.** New formatter, type and lint tool names go into
  `core/diff/reporting/format/rule-groups/finding-areas.mts`.
- **Labels.** Every rule needs labels. Findings of outside tools get them from the descriptor's `labels`. Reference
  entries get them from `core/reference/labels/tables/<language>/*.json` or
  `core/reference/labels/upstream-labels.mts`.
- **Reference.** The rule entries come from `reference-source.mts`. Add the preset to `REFERENCE_PRESETS` in
  `shared/reference/entry.mts`, a page to `shared/reference/pages.mts`, and, for rules that other languages have too,
  the page key to `shared/reference/counterparts.mts` and the rule to `shared/reference/groups/`.
- **Agents and docs.** Add the preset to `SLOTS` in `core/skills/fix-loop-slots.mts`, write
  `skills/nitpicker-<preset>/SKILL.md` with its generated block, run `npm run gen:checks`, and write
  `docs/<preset>-preset.md`.

### 5. Test it and wire CI

Unit tests sit next to the code. End-to-end tests are `*.e2e.test.mts` files gated by `NITPICKER_<LANGUAGE>_E2E`,
with:

- a `test:<language>` script in `package.json`;
- the language in `SUITES` (`scripts/test-shards/e2e-gates.mts`) and in the list of
  `scripts/test-shards/duration-profile.mts`, and a `scripts/test-shards/<language>-e2e.json` timing file;
- a `.github/workflows/<language>-e2e.yml` workflow, listed in `SUITE_SHARDS` of `scripts/ci/affected-jobs.test.mts`;
- a `languageGates` entry in `scripts/ci/test-areas.json`, so that only that suite follows the lazy import of the
  entry.

### What fails when something is missing

| Missing                                                                                                       | What fails                                       |
| ------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| Descriptor, reference source, `preset-languages.mts` markers, preset tools, slow-test fix, CI selector column | `npm run typecheck`                              |
| `OWN_COLUMN_LANGUAGES` or `LANGUAGE_SOURCES` entry                                                            | `shared/test-support/rules/enforced-by.test.mts` |
| Fix-loop slot or skill                                                                                        | `core/skills/` tests                             |
| Precedence or exemption reason for a listed tool                                                              | `core/configuration/precedence/` tests           |
| Stale `spec/config.schema.json`                                                                               | `core/configuration/schema/` tests               |
| Stale generated block                                                                                         | `npm run gen:checks -- --check` and its test     |
| Labels for a reference entry                                                                                  | `npm run gen:rules`                              |
| An import of another language folder                                                                          | the self-gate's `no-cross-language-imports`      |
| A `languages/` import in `core/` or `shared/` outside `core/languages/`                                       | `core/languages/language-imports.test.mts`       |

Nothing fails for a missing `LOADERS` entry or `LAZY_LANGUAGE` name, so check those two by hand.

## Batching issues into pull requests

CI time, not review size, limits how fast changes land, so related issues ship together: fewer pull
requests start fewer CI runs, and every change still passes the same checks.

- **Facet labels.** Every issue has one `lang:` label (java, typescript, rust, go, kotlin, python or
  any), at least one `tool:` label (the outside tool, `tool: own` for nitpicker's own rules and code,
  `tool: engine` for the engine core) and one `kind:` label (false-positive, parity, port, no-start,
  new-rule, speed, memory, bug, feature, ci, design, docs or tracking). `status: on-hold` and
  `status: waiting` mark issues not to start, and `framework: spring` or `framework: react` narrows
  rule issues further. The label descriptions say what each value means.
- **Scores.** Each open issue's `Score`, a number issue field, orders the work. An issue's own
  score is impact x confidence / effective size, with impact high 1, medium 0.4, small 0.1,
  negligible 0.025; confidence measured 1, estimated 0.7, guess 0.4; size XS 1, S 2, M 4, L 8,
  XL 16. Effective size is size x (1 + log2(1 + open blockers)), so an issue that waits on others
  sinks until they close. Each open issue then hands half of its value (impact x confidence / size
  before that penalty, plus what it received) to its open blockers in this repository, split evenly
  and settled over chains and cycles, so the only blocker of an issue gets half of it and each of
  three blockers gets a sixth. Half is the share that puts a sole blocker level with the issue it
  blocks, since one open blocker halves that issue's score. The `Score` is the own score plus the
  shares received. Impact labels never carry what an issue unblocks; the share does.
  `scripts/issues/score.mts` and `scripts/issues/share.mts` hold the weights and the share, and
  `scripts/issues/score-cli.mts` sweeps every open issue: it prints the changes, and writes them
  with `--apply`, to six decimals, highest first and at most 100 a run, so a large backlog fills
  over many runs. The field's id is a constant in `scripts/issues/field/score-field.mts`; change it
  if the field is ever recreated. The `issue-score` workflow runs the sweep when an impact, size or
  confidence label changes, when an issue opens, closes or reopens, and every six hours, since a
  blocked-by link change fires no workflow event. Like every issue workflow it runs the copy on the
  default branch, `main`.
- **Filtering by score.** The issue list takes `issue_field_values=score:>=0.14`, or a range such
  as `score:0.1..0.2`. Search takes `field.score:>=0.14` with `advanced_search=true`. Neither sorts
  by the score, so sort the listed values yourself.
- **Batches are filters.** A batch is the set of open issues that share a `lang:`, `tool:` and `kind:`
  value, such as `lang: java` + `tool: error-prone` + `kind: false-positive`, taken in score order.
  An issue with several `tool:` labels belongs to each of those filters.
  One filter touches one tool's files, so two batches from different filters rarely collide. When a
  filter holds more than 10 issues, take the first 10 by score, or narrow it with `framework:` or by
  rule. A pull request can carry several batches of the same direction (see below); it lists the
  issues it ships, and no label marks them.
- **Coordinator issues.** A bigger feature or refactor that crosses filters gets a coordinator issue
  with `kind: tracking`, such as #147 for the move to TypeScript. It lists each child issue as a
  checklist item with the order to do them in, what each one depends on, and the pull request it
  ships in.
- **Nesting.** A coordinator issue can list other coordinator issues, so small batches join into
  bigger ones. Each connected group of issues becomes one pull request, with one commit per child
  issue whose message names that issue. The pull request closes the child issues it completes, and
  the coordinator issue closes when its last child does.
- **One direction per pull request.** A pull request delivers one feature, refactor or family of
  fixes; unrelated fixes go in their own batch. Aim for 20 to 30 commits: merge small batches of the
  same feature or of closely related features into one pull request, and split a feature that needs
  more into nested batches that land one after another, each its own pull request.
- **New work.** Before starting an issue, check whether it belongs to an open coordinator issue, and
  add a new issue to the coordinator issue it fits. An issue that fits no filter or coordinator issue
  can still ship alone.
- **Fixed on integration.** Closing keywords close an issue only when its fix reaches `main`, so
  until the next main merge a fixed issue still looks open. The `fixed-on-integration` workflow
  runs `scripts/release/fixed-on-integration/cli.mts` on every push. On
  `integration` it gives each open issue that a merged pull request names with a closing keyword
  the `status: fixed-on-integration` label and a ``Fixed on `integration` by #<PR>.`` comment. On
  `main` it closes the labelled issues whose fixing pull requests are now on `main`: their merge
  commit is there, or, where the history was rewritten, a merge of their branch or a commit with
  their title and number. A run writes at most 400 times, a second apart, and stops at a rate
  limit; the next run does the rest, so on `main` the workflow also runs every hour. What `label`
  leaves open waits for the next push to `integration`. An issue stays open while a pull request
  that is not on `main` yet also names it. It reads
  commits from the clone and everything else from GitHub in whole lists. Only a pull request that
  the clone can't answer (not a merge commit of its head, or a commit no longer in the history)
  costs a call of its own. A run by hand needs a full clone and an up-to-date `origin/main`. Without
  `--apply` the script only prints what it would do. Name every issue a fix covers with its own
  keyword, and label by hand any that a merged pull request fixed without naming. Batches and picks
  skip labelled issues.
- **CI.** Run the focused local checks for each commit, then push the batch. A pull request into
  `integration` merges without a CI run of its own; the run on `integration` after the merge checks
  it, and what it reports is fixed forward there in one more push rather than one push per failure.

## Running the checks

Pull requests do not run CI on every push. Check your change locally before you push it and again
before it is merged:

```sh
npm ci
npm run build:engine
git fetch origin main
npm run check
```

`npm run build:engine` reuses a matching engine binary across linked Git worktrees. It hashes the working-tree
contents of the CI engine action's inputs, the compiler identity, Cargo configuration and build settings, then
stores binaries and Cargo artifacts under `nitpicker-engine/` in the shared Git directory. Only a cache miss
builds, cleaning just the engine package first to prevent Cargo from reusing another worktree’s outputs, with cross-crate LTO disabled and 16 codegen units, matching the CI engine action. Concurrent requests
share one build. A successful build whose inputs still match is copied into `engine/target/release/`;
the cache stays separate from later Cargo writes. Failed builds are retried on the next request.
Test startup restores a matching cached binary only when no binary is installed and no explicit engine override is set.
It never starts a cold build or installs a missing toolchain; unavailable cache tooling leaves a note. Run the command above
when no matching binary is available. Delete `nitpicker-engine/` inside the shared Git directory to clear the cache.

The tests and the self-gate need the engine binary in `engine/target/release/` (or `NITPICKER_ENGINE` set to its
path), built with the Rust toolchain that `engine/rust-toolchain.toml` names: without it, nitpicker
[stops with exit code 2](docs/troubleshooting.md#the-engine-is-missing) before any check, and the tests that expect
the engine's findings fail or skip. Many tests pass
their own environment and look only in `engine/bin/<platform>-<arch>/` and `engine/target/release/`, so
`NITPICKER_ENGINE` or a debug build alone is not enough for them. A test run warns before and after its results when it
finds no binary there, or one older than a file it was built from (`scripts/test-engine/`). The `engine` workflow
fails on any compiler warning, such as unused code, and on a file that `cargo fmt` would change: run `cargo fmt` in
`engine/` before you commit (`engine/rustfmt.toml` sets the 120 characters). To leave the commit that first formatted
the engine out of `git blame`, run `git config blame.ignoreRevsFile .git-blame-ignore-revs` once. The `typescript`
workflow builds it once per run in its `engine` job. Every workflow that needs the binary gets it from the
`.github/actions/engine` action, which reuses the stored binary when nothing it is built from changed and otherwise
builds and stores it. The full check of `keep-clean` instead takes the engine that the `optimized-engine` workflow
built from the same sources with a release's optimizations, when there is one yet, and its log says which one it used;
tests always run on the quick build. The key hashes those files, so a file that the engine embeds from another folder
must be in that list; `scripts/ci/engine-key/engine-key.test.mts` fails when one is missing. The `engine` workflow
always compiles. The shipped binaries are built with the `dist` profile of `engine/Cargo.toml` (thin LTO), which
`engine-binaries.yml` uses because fat LTO takes about three times as long. Its `.github/actions/optimized-engine`
action, which `optimized-engine` shares, compiles each binary twice, the second time with a recording of the busy code
(see [the engine's speed rules](engine/README.md#speed-rules-for-engine-code)).
[Where the time of a run goes](docs/run-time.md) shows which parts of a run are worth speeding up.

`npm run check` first checks the engine for compiler warnings (`cargo check` with the workflow's `-D warnings`),
then runs the full test suite with coverage, recording its results in
`reports/test-results`, and then the self-gate (nitpicker checks your change against the remote's
default branch), which reads coverage and CRAP from those results instead of running the suite
again ([Test results recorded by your test jobs](docs/usage.md#test-results-recorded-by-your-test-jobs)).
It fails if any of them fails. Arguments after `--` go to vitest, so `npm run check -- --shard=2/3` runs
only what one CI test shard runs, without the engine check; the self-gate then runs with `--quick`, without coverage and CRAP.
A plain `node core/cli.mts` without recorded results runs the whole suite on both the base and the
head for coverage; use `npm run check`, or `--quick` for the fast checks alone. It needs Node.js 22.18 or newer (CI
uses 24), Java 21 for the structure-metrics test, and for `npm run check` the Rust toolchain named above. It checks your working tree, uncommitted and
untracked files included, while CI checks the pull request merged into its target branch, so commit
everything and merge or rebase on the latest `main` before the final run. A change to a language's
end-to-end behaviour also needs that language's suite (`npm run test:java`, `test:kotlin` or
`test:python`, `test:go` or `test:rust`), which needs the language's toolchain. CI runs all five, in the `java-e2e`,
`kotlin-e2e`, `python-e2e`, `go-e2e` and `rust-e2e` workflows, which follow the same triggers as the `typescript` workflow
below (pushes to `main` and `integration` that touch the paths they list, a manual run, and the `run-ci` label). The
`github-action` workflow, which runs the composite action in `action.yml` on the sample project in
`.github/sample-project`, and the `platforms` workflow described below follow them too; neither is a
required check. On a pull request, each of these six workflows first runs a small `changes` job
(`scripts/ci/affected-jobs.mts`) that compares the pull request's changed files with the workflow's own
push `paths`. When none of them matches, the workflow's other jobs are skipped and its summary job
passes; when the files cannot be listed, all jobs run. Changing a shared path such as `core/`, `shared/`,
`package.json` or `vitest.config.mts` runs them all.
The `typescript` workflow (the required `test` and `self-gate` checks) always runs in full, because
its tests read the whole repository, documentation included. Keep a workflow's `paths` complete:
on pull requests they now decide what runs, not only which pushes to `main` start a run.
The Java and Kotlin end-to-end suites (`vitest.config.mts`), the container smoke
(`.github/container-smoke/run.sh`) and the sample projects of the `platforms` workflow add the Maven
resolver retry options of `.github/maven-retries.txt` to `MAVEN_OPTS`, so a Maven Central HTTP 429 (rate
limit) is retried up to six times, waiting 10 s, 20 s, and so on up to 60 s (a `Retry-After` header from
the server takes precedence), instead of failing the build. Gradle has no such retry, so every
workflow job that sets up Gradle also fetches Maven Central through a mirror
(`.github/actions/maven-central-mirror`), for Gradle and Maven alike. The Java, Kotlin and `platforms` workflows keep
`~/.m2` and `~/.gradle` between runs. The container smoke starts each case from a fresh home, because no
workflow sets `SMOKE_HOME`. Locally the caches are your own.
The TypeScript red-base test (`npm run test:typescript`, which runs real vitest through the CLI) is
not in CI: run it after changing `core/diff/comparison/base-red/`, a test runner's failure report or how
the Stryker report is read.

The `platforms` workflow runs the CLI on the sample projects in `scripts/platforms/samples.mts` on Linux,
macOS and Windows, and the TypeScript sample on Windows arm64 and under Deno. It fails when a run's findings
differ from the Linux run under Node, except for the differences listed in `scripts/platforms/compare-runs.mts`. Its `floors`
job compares the oldest supported Node.js and Gradle with newer ones on Linux.
Reproduce one sample with `node scripts/platforms/smoke.mts typescript --output reports/platforms/local`
(add `--runtime deno` for Deno), then compare two such directories with
`node scripts/platforms/compare-runs.mts <reference> <other>`. After changing a workflow's versions or the
expected differences, run `npm run gen:checks` so that [docs/compatibility.md](docs/compatibility.md)
matches; a test fails until it does.

CI (the `typescript` workflow) runs:

- on every push to `main` that touches a path in the workflow's `paths` list (a run that has started
  finishes; a run still waiting is replaced by the next push's run, which tests everything merged so far);
- on every such push to `integration`, the branch that collects finished work before it lands on
  `main`: pull requests merge into it without a run of their own, and a newer push cancels the older
  push's run;
- on a pull request when someone adds a label while it carries the `run-ci` label: adding `run-ci`
  starts it, and any later label runs it again (remove and add `run-ci` for another run). GitHub
  keeps only the newest run of a workflow for a commit and counts a skipped required check as
  passed, so a label never skips the checks: on a pull request without `run-ci` the self-gate
  still runs and `test` fails until someone adds `run-ci`;
- by hand from the Actions tab (Run workflow) on any branch that already has this workflow.

GitHub does not start a pull request run while the pull request has a merge conflict, so resolve it
before adding the label.

The Rust engine (`engine`), the Go programs (`languages/go/inspect`, `languages/go/lint`), the
Python rules and fixers (`languages/python`) and the Java helpers (`languages/java`, the sources
under `gradle/`) are projects of their own, each with its preset in a `nitpicker.config.json`. The
`self-gate-helpers` jobs run nitpicker inside each folder that the change touches, held to the
changed code, with mutation testing off, and the required `self-gate` check needs them. A folder is
checked once the base of the run has its config. A changed line in a Python rule needs a `unittest`
test under `languages/python/tests`, and one in a Java helper a JUnit test under
`languages/java/helper-tests`: the end-to-end tests do not count as coverage. The engine's run
leaves its tests out, because the `engine` workflow runs them; their coverage is not measured
(#4561).
To run one locally:
`cd languages/python && node ../../core/cli.mts --base origin/integration`.
`languages/java/build.gradle` compiles the helpers against the tool versions pinned in
`gradle/nitpicker.init.gradle`.

The self-gate runs the pull request's own code and workflow, so changes to `.github/workflows/`,
`core/`, `package.json` and `nitpicker.config.json` need a careful review whatever the gate says.

The self-gate runs as three parallel `self-gate shard` jobs, each with its share of the analyzers
([Sharding in CI](docs/usage.md#sharding-in-ci)); the required `self-gate` check combines their
reports with `nitpicker aggregate` and lists the findings of all shards. A shard fails on its own
findings too.
The `self-gate` job also runs `npm run typecheck`, which covers the `.mts` files outside the source
roots that the gate's own type check does not read.
Coverage and CRAP are not in the shards: each test shard records its results and coverage in a
Vitest blob report, and the `self-gate-tests` job merges them and runs those two analyzers on the
merged results, so the suite runs once per run. The base tests are not run, so a coverage or CRAP
finding fails only on a line the change adds or edits. The job first waits, at most an hour, for the
end-to-end suites of the same commit and adds what they reached to the merged coverage
([scripts/test-coverage](scripts/test-coverage/README.md#end-to-end-suites)). A suite that did not run
or finish adds nothing, and a local `npm run check` has none of these counts, so it can report
branches that CI knows are run. The required `self-gate` check also fails
when `self-gate-tests` failed. Mutation testing stays off until it fits a CI budget (#2375, #2376).

Before a pull request merges into `integration`, `npm run check:coverage` checks its branch coverage
and CRAP locally. It first fails when a file that `npm run gen:rules` or `npm run gen:checks` writes
is out of date, so merge `integration` before you run it, and run it for a rule or workflow change in
any file type. When the change touches Rust code or a cargo file of the engine, it next fails on any compiler
warning there, as the `engine` workflow does. When it adds or edits a file that decides what the npm package holds
(`package.json`, `spec/`, `scripts/typescript/`, or a file other than a test under `core/`, `shared/` or `languages/`),
it then runs `core/pack-contents.test.mts`, which fails when the npm package
would leave out a file it needs; that takes about another minute. It then runs the tests in the folders of the changed source files, plus the changed tests, and
judges what the change adds or edits, which takes a minute or two on four cores. As in
CI, an unrun line that adds no branch is not a finding. A branch that only other tests reach reads as
uncovered: test it beside the code, in the cheapest layer that works, or name those test files after
the base: `npm run check:coverage -- origin/integration <test files>`. Coverage is for TypeScript and
JavaScript only, and does not see what deleting tests leaves uncovered. Build the engine first, as
for `npm run check`.

`npm run check:coverage` skips every other check, so also run the quick self-check, which judges what
the change adds to the lint, structure and duplication findings:
`node core/cli.mts --base origin/integration --quick`. It takes about three minutes on four cores the first
time and under a minute when repeated, because the base comes from the cache (#5603).

The gate above judges only what a change adds. The `keep-clean` workflow, on pushes to `integration`,
checks the whole checkout with `--all` and fails on a finding outside the folders that
[`scripts/keep-clean/clean-areas.json`](scripts/keep-clean/clean-areas.json) lists as not yet clean.
Its lists only shrink: remove an entry in the change that clears it (`dir/` is a folder with its
subfolders, `dir/*` its own files). The report is kept as the `keep-clean-report` artifact.
It is a workflow of its own because a newer push must not cancel it: it finishes the run it started
and then takes the newest push. It has no test results, so coverage and CRAP are off there. The
`keep-covered` workflow, which a newer push does not cancel either, runs the test suite on
`integration` and fails on a coverage or CRAP finding in a file that `coverageNotYetClean` does not
name. It leaves out what the end-to-end suites reach, so a file is clean only when the test suite itself
covers it. Its `keep-covered-report` artifact lists what is left. A failing test fails its own shard;
coverage is still judged, so fix the test first: code it did not reach reads as uncovered.

### Which tests a pull request runs

The test shards of the `typescript` workflow and the shards of the `java-e2e`, `kotlin-e2e`,
`python-e2e`, `go-e2e` and `rust-e2e` workflows run only the test files that the pull request can affect. Each
workflow's `changes` job (`scripts/ci/affected-jobs.mts`) asks `scripts/ci/affected-tests.mts`, which
reads the repository's own dependency graph: every code file's relative imports and the path
literals it passes to the file system (`scripts/ci/graph/import-graph.mts`). A test is selected when a
changed file is in its dependency closure; `scripts/ci/test-areas.json` names the few paths the
graph cannot see (the Rust engine, eval scenarios, prose that no test reads). The jobs and their
names do not change, so the required checks stay the same: a shard that holds none of the selected
files still runs, with its steps skipped, and `test` passes when the change affects no test file.
The engine, container, platforms, installed and sample-project jobs keep selecting by the paths in
their workflow.

Everything runs, with no selection, in these cases:

- the run is not a pull request (a push to `main` or `integration`, a manual run, a release), or
  the pull request has the `run-all-ci` label (add it for a change you want checked in full);
- the changed files cannot be listed completely;
- a changed file configures how every test runs (`package.json`, `package-lock.json`,
  `tsconfig.json`, `.npmrc`, `nitpicker.config.json`, `.github/workflows/**`, `scripts/ci/**`,
  `scripts/test-shards/**`, `scripts/test-coverage/e2e/**`, or anything the Vitest configuration, its global setup or its
  coverage provider imports);
- a changed file is read by no test and matches no rule in `test-areas.json`, or a deleted file is
  not named by any import or path literal;
- the dependency graph cannot be built.

The `typescript` workflow always runs its other jobs (container smoke test, installed-package
test, self-gate) in full; only its test shards are selected.

Where the graph cannot decide, the selector chooses more tests, because running a few extra tests
costs less than skipping a needed one. These choices are made in `scripts/ci/graph/import-graph.mts` and
`scripts/ci/affected-tests.mts`, each with a comment:

- Path literals are matched against the file's directory and the repository root, and each literal
  and each join of adjacent literal arguments counts, so one spurious match selects extra tests.
- A directory named by a literal counts for tests and test support code (never the repository root);
  a file named by a literal counts for any code file.
- A computed `import()` or `require()` makes its file depend on the whole tree its literal prefix
  names. `require` counts only where it can be called, so Kotlin source held in strings does not
  trigger it.
- A computed call with no literal prefix follows its review in `computedImports` of
  `test-areas.json`. `repo-files` (a module of this repository chosen at run time) depends on the
  globs in `loads`, and a deleted file they match still selects the call's tests. `project-files`
  (a file of the checked project), `package` (an installed package) and `not-a-call` (text in a
  string or comment) add nothing. An `unclear` call, or one the review does not list, makes every
  test whose closure holds its file always run, and a change to the file itself runs everything.
  A unit test fails, naming the file and line, for a computed call the review does not list and for
  a listed call that no longer occurs: classify a new loader there, and when it could load a file
  of this repository, mark it `repo-files` or `unclear`.
- A path covered only by a `none` rule still selects the tests that name it in a path literal.
- A path that several rules match gets the tests of every rule, together with the tests the graph
  selects.
- A selection too long to pass between jobs (about 100 KB of file names) runs everything.

To see what a change selects, and why, run:

```sh
node scripts/ci/affected-tests.mts --base origin/main            # mode, reason and every file with its chain
node scripts/ci/affected-tests.mts --base origin/main --suite java --json
npm run test:affected -- --base origin/main                      # run the selected unit tests
npm run test:affected -- --base origin/main --suite python       # and the selected Python suite files
```

Each selected file is printed with its chain, `changed <- importer <- test`, or the rule that
selected it. `--changed a,b` takes the changed files from the command line instead of git.

The `affected-tests-oracle` workflow checks the selector against Vitest's own module graph: for a
seeded sample of change sets, every test Vitest relates to the change must be in our selection. It
runs on pushes to `main` and `integration` and on a pull request that changes `scripts/ci/**`,
`scripts/test-shards/**`, `vitest.config.mts` or `test-areas.json`, not in the unit shards, because
it needs `npm ci` and takes minutes. Run it by hand with `npm run test:affected:verify`;
`NITPICKER_VERIFY_SAMPLE` and `NITPICKER_VERIFY_SEED` set the sample size and the seed. When Vitest
finds an edge the scanner misses, fix the scanner.

CI splits the test files into shards that run as parallel jobs, and the required `test` check passes
only when every shard passed. `scripts/test-shards/sequencer.mts` gives each shard about the same
total time, from the per-file times in `scripts/test-shards/durations.json`; a file that is not
listed counts as one second. The split never drops a file, it only gets less even as the times drift.
After adding or reshaping slow tests, record the times again: the script runs the suite (vitest
arguments pass through) and rewrites the times of the files it ran.

```sh
node scripts/test-shards/record-durations.mts --maxWorkers=100%
```

`scripts/test-shards/README.md` says how to take the times from a CI run instead.

Java end-to-end CI uses 4 isolated runner shards and Kotlin uses 3, with files run serially in
each shard. Independent behavior groups have separate fixture trees; the full 233 Java and 261
Kotlin cases remain selected. The final `java` or `kotlin` check passes only when all its shards
pass. Reproduce a shard with `npm run test:java -- --shard=1/4` or
`npm run test:kotlin -- --no-file-parallelism --shard=1/3`. A file that runs longer than about
two minutes belongs in several files with their own fixtures, so the shards stay balanced;
`scripts/test-shards/README.md` has the timings.

Files named `*.e2e.*` or `*.integration.*`, and every file below a folder named `e2e`,
`integration` or ending in `-e2e` (hook helpers included), get a higher default ceiling than
unit tests: three minutes per test, five minutes per hook (Java and Kotlin alike). Helper folders
without such a name are listed in a small `tools.tests.timeouts.projects` entry. The timeout lint
rule remains active for these suites. These are bounded execution limits,
separate from slow-test thresholds and measured shard duration; see [timeout tiers](docs/usage.md#test-timeout-tiers).

After moving E2E files or changing their package-script filters, verify real Vitest discovery
(every E2E test file is gated by exactly one suite flag, and each script selects exactly the cases
its flag enables), profile coverage, the workflow wiring and the configured matrix partition
without starting a JVM build or a Python project (CI runs the same check in the shard-plan job of the
Java, Kotlin, Python and Go workflows):

```sh
node scripts/test-shards/verify-e2e-shards.mts
```

Enabled JVM suites use separate timing files: `scripts/test-shards/java-e2e.json` and
`scripts/test-shards/kotlin-e2e.json`. Ordinary recordings cannot overwrite these with the timings
of skipped E2E tests. To record a JVM suite, set its `NITPICKER_JAVA_E2E=1` or
`NITPICKER_KOTLIN_E2E=1` flag, pass the same file filters as its package script to
`record-durations.mts`, and use `--no-file-parallelism`. The recorder selects the corresponding
timing file automatically. Run one enabled JVM suite at a time. CI uploads a JSON report per
shard for reviewing durations and failures; timing provenance and limits are in
[scripts/test-shards/README.md](scripts/test-shards/README.md).

Python end-to-end CI uses two isolated shards with two test workers each and retains the final
`python-e2e` check. Reproduce one with
`npm run test:python -- --maxWorkers=2 --shard=1/2`. Enabled runs and recordings use
`scripts/test-shards/python-e2e.json` when `NITPICKER_PYTHON_E2E=1`. Enable only one language's
end-to-end suite at a time so the sequencer and recorder can choose the correct timing profile.

Go end-to-end CI uses one shard and the final `go-e2e` check. The suite (`npm run test:go`) needs Go
on the `PATH` (1.26 or newer, or an older one with the default `GOTOOLCHAIN=auto`, which downloads
1.26 to build the pinned gofumpt and goimports) and network access to the Go module proxy the
first time it builds them; timings are in `scripts/test-shards/go-e2e.json`.

Rust end-to-end CI uses one shard and the final `rust-e2e` check. The suite (`npm run test:rust`)
needs `cargo` on the `PATH` with the `clippy` and `rustfmt` components
(`rustup component add clippy rustfmt`); timings are in `scripts/test-shards/rust-e2e.json`.

`npm test` runs `languages/python/metrics/structure_metrics.py` on a real `python3`, so it needs
`python3` 3.10 or newer on the `PATH` (that test file is skipped, with its reason in the name,
without one). The Python end-to-end suite (`npm run test:python`) needs more tools and the
network; see [docs/python-preset.md](docs/python-preset.md).

## Licenses

nitpicker itself is under the [MIT License](LICENSE). By contributing, you confirm that you have the
right to submit your contribution, and you agree that it is licensed under the MIT License.

Code nitpicker copies or ports from other projects must be permissive (MIT, Apache-2.0, BSD, ISC) so
it can ship under these terms, with its notices kept. A tool nitpicker runs unmodified, either
downloaded at run time or installed as an unmodified npm package, may be
weak-copyleft (LGPL, EPL, MPL) or GPL-2.0 with the Classpath exception. Any other GPL, AGPL and
source-available licenses (SSPL, SSALv1, BSL, Elastic and the like) are never allowed, in either
form.

Weak-copyleft tools today: SpotBugs and its find-sec-bugs plugin, and Checkstyle (LGPL); JaCoCo
(EPL-2.0); the JUnit Platform launcher that PIT needs (EPL-2.0, added at run time next to the
project's own engine); Saxon-HE (MPL-2.0), which PMD, SpotBugs and Checkstyle pull in; axe-core,
which `eslint-plugin-jsx-a11y-x` installs (MPL-2.0); and the Checker Framework dataflow jars that
Error Prone and NullAway pull in (GPL-2.0 with the Classpath exception). PMD itself is BSD-style,
which the Java tool list accepts as permissive.

`core/licensing/dependency-licenses.test.mts` enforces what it can read on every test run: each
tool pinned in `languages/java/gradle/nitpicker.init.gradle` must have a license entry in
`core/licensing/test-support/` that the allowlist accepts and an exact version, and every package in
`package-lock.json` must declare an allowed license, with its installed LICENSE text scanned for a
GPL, AGPL or source-available notice (a package that offers an allowed license in an OR expression
passes). `Public Domain`, which is not an SPDX id, is accepted for `jsonify@0.0.1` only. Adding a
pinned Java tool means adding its license entry in the same change, after reading the license text,
since a package's metadata can disagree with its LICENSE file.

`languages/java/adapters/java-e2e/preset/security/java-preset-tool-licenses.e2e.test.mts` runs in the
Java end-to-end suite, since it needs
Maven and the network. It resolves every tool nitpicker downloads with Maven, transitive
dependencies included (the formatters and the Kotlin tools through the coordinates in the Gradle
scripts), and checks the license each jar's POM declares, or the nearest parent POM that declares
one; several licenses in one POM are a choice, as Maven defines them. Free-text names become SPDX
ids in `core/licensing/test-support/pom-licenses.mts`, and a name it does not know fails until it is
added there after reading the license (dom4j's POM says "Plexus" for its BSD-style license, so it
has its own entry). The license texts inside the jars are not read, and lizard, a Python tool, keeps
only its hand entry.

## Changelog

Pull requests do not edit [CHANGELOG.md](CHANGELOG.md). Its entry for a release is written when the
release is cut, from the pull requests merged since the last tag
([docs/releasing.md](docs/releasing.md), step 2), so give a pull request a title that says what
changes for people who use nitpicker: the release draft starts from it.

To cut a release, see [docs/releasing.md](docs/releasing.md).
