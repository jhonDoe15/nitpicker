# Changelog

All notable changes to nitpicker are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Until 1.0.0, a minor release can contain breaking
changes and a patch release is fixes only.

Each release lists what was added, what changed (including rules that are stricter and can fail code
that passed before), what was fixed, and what to do when upgrading. A failure that is not a finding
about your code is explained in [troubleshooting](https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md).

## [Unreleased]

## [0.1.0-rc.6] - 2026-12-26

### Added

- Design rules for code that a change makes harder to work with: modules and classes that only pass
  work on, steps every caller repeats, parameters, props, settings and result fields nobody uses,
  a helper, condition, conversion or block of logic written again, and a second library for the same
  job (#4831, #5152, #5180, #5218, #5350, #5404, #5572, #5687, #6523, #6643). Most only report and
  do not fail a change yet.
- Rules for failures that go unnoticed: a failed read taken for "nothing found", a request that was
  refused but still runs, validation that never runs, a failure swallowed inside a transaction and
  work that goes on after its timeout (#5361, #6243, #6348, #6359, #6393, #6412, #6527).
- Rules for slow code: list rows that each fetch their own data, repeated searches in loops, stream
  text read again for every chunk and text copied on every step (#5316, #6308, #6447, #6504).
- Spring, NestJS, Express and Next.js rules for security matchers that never match, clients built
  without their settings, middleware in the wrong place and server actions without an access check
  (#5212, #5303, #5518, #5767, #5839).
- `nitpicker doctor` shows what a run would find, replace or skip, before the first run (#4961).
- A `rules` section in `nitpicker.config.json` for the settings of single rules. The first one lets
  a project accept a logged default in `failed-read-as-empty` (#6510).
- Support for TypeScript 5.0 to 5.6, Gradle 7.5 and 7.6, Kotlin below 2.4, Stryker with Vitest 5,
  and older, minimal, Alpine and arm64 Linux (#4742, #4915, #4933, #5234, #5536).

### Changed

- **Breaking:** each member of a Cargo workspace is a project of its own, with its own report and
  thresholds (#5626).
- **Breaking:** a run fails when the native engine cannot run or cannot read a file, and names what
  was not checked. The JavaScript copies of the TypeScript rules that used to answer instead are gone
  (#6983).
- **Breaking:** an exception for a rule that the preset never runs is refused, and so is
  `coupling/<rule>` for a design rule, which is printed as `structure/<rule>` (#5946).
- **Breaking:** a TypeScript run can be split into 12 shards at most, so `--shard-count 13` fails
  (#6527).
- **Breaking for direct use of `nitpicker-engine`:** `--format legacy` is gone, and settings come
  from flags only, no longer from environment variables (#6782, #6876).
- The run summary lists what to change by file and function instead of by rule (#6752, #6821).
- The type-aware lint rules run in the linter inside tsrs by default, with about 70% less CPU time
  than tsgolint. Windows stays on tsgolint. `"compiler": "tsgo"` or `"typedLinter": "tsgolint"` goes
  back (#5786, #6089).
- The engine decides conditions alone, so Z3 is no longer installed: 35 MB less on disk (#6923).
- A Gradle module with Kotlin next to Java no longer runs SpotBugs by default; the engine checks its
  Java classes (#6869).
- `--quick` leaves out the tests of Rust projects (#6953).
- Copies are reported once per group instead of once per pair, and copies that nobody can merge are
  left out (#6513, #6672, #6891).
- Runs take less time and CPU in every language: warm tool processes for Gradle, Maven and Kotlin,
  one listing of the project after a Java build, one clippy run for crates that build alike, and
  cheaper Java, TypeScript, Rust and Python rules (#6464, #6469, #6497, #6717, #6853, #6928, #7002).

### Fixed

- Rust checks run from the installed package. Up to rc.5 a file they need was missing from it
  (#6401).
- Installing nitpicker with npm no longer replaces the project's `tsc` (#5337).
- Several hundred false positives in the Java, Spring, TypeScript, React, Kotlin and Rust rules,
  found on large open-source projects and in nitpicker's own code (#4429, #4888, #5096, #5124, #5131,
  #5856, #6519).
- A crash in one rule keeps the findings of the others, and Java checks that did not run are named
  instead of passing silently (#6693, #6725).
- The engine no longer hangs or crashes on long comment runs, glob imports, broken Java and values
  that refer to themselves (#6446, #6520, #6864).

### Upgrade notes

- npm can leave a project without a `tsc` command when it upgrades nitpicker from rc.5 or older. Run
  `npm rebuild` or `npm ci` once.
- To keep a Cargo workspace one project, set `"projects": []` in the top `nitpicker.config.json`.
  That turns off every other workspace kind too, so a repository that also has npm, pnpm, uv or other
  workspace members lists its earlier projects instead, such as `"projects": [".", "packages/*"]`.
- Each Cargo workspace member needs tests of its own: a test in one member no longer covers the code
  of another. The feature boundary rules no longer see a use of another member.
- A repository of another language with a Cargo workspace at its top gets a Rust project per member
  and needs the Rust tools for them. `"projects": []` turns that off.
- Remove exceptions for rules your preset does not run. They never had an effect.
- Findings about copies and findings that quote a very long type get a new identity, so a list of
  accepted findings can show them once more. Exceptions by rule and path keep working.

## [0.1.0-rc.5] - 2026-12-18

### Added

- A `rust` preset: rustfmt, one `cargo clippy` build, file limits and nitpicker's own Rust rules,
  which read the source alone and also run when cargo cannot load the project (#3464, #3489, #3603,
  #4029, #4030, #4031).
- Custom rules without writing a plugin: YAML or JSON rule files with type and semantic matchers for
  TypeScript, JavaScript and Java, `test-rules` and `check-rules` commands, an author guide and
  example plugins. Complex rules load as WebAssembly plugins (#3130, #3163, #3189, #3229, #3248,
  #3430, #3447, #3455, #3482, #3576).
- The native engine works as a standalone command line tool, with rule descriptions, `list-rules`
  and one findings report (#3280, #3450).
- tsrs, a faster TypeScript 7 compiler, runs the type check and the type-aware checks by default
  where a build exists for the platform; tsgo stays the fallback (#3683, #3697, #3897).
- Rules for catches that only log or that log and rethrow, in every preset (#3541), for `ThreadLocal`
  values that are set and never removed (#4034), network calls inside a parallel stream (#3403),
  subtree walks repeated at every visited node (#3468), a `Vec` drained from the front in a loop in
  Rust (#4036), and TypeScript accumulator copies, value widening and Effect misuse (#3127).
- Java runs report javac deprecation, removal and cast warnings (#3769).
- Runs show the detected React version, and rules for a later React major are listed as
  descriptive (#3436). Runs say why Error Prone started when it does (#3417).

### Changed

- Much more of the analysis runs on the native engine, so fewer separate tools start. Java: most
  SpotBugs, FindSecBugs and Error Prone checks, NullAway, the javac lint compile, Checkstyle outside
  the layout checks, PMD for unparsable files, structure metrics, effects and the Spring
  architecture rules. TypeScript: the residual ESLint pass is gone, React projects start no lint
  plugin host, and the eslint-plugin-regexp, react-hooks, react-x, jsx-a11y, jest, vitest,
  testing-library, Cypress, Playwright, node:test, mocha and formatjs rules, knip's unused files
  and exports and the import graph all run on the engine.
- Big runs are faster and use less memory. Gradle runs a project's heavy tool tasks at once on its
  workers and starts its daemon during nitpicker's own start-up; Error Prone starts only for code
  the engine leaves to it; TypeScript workspaces share one typed compiler server for the diff type
  check and the lint pass, with a soft memory limit; light analyzers run in reused processes, and
  one worker serves many packages.
- SpotBugs no longer runs low-value detectors (naming, serialization declarations, Android and
  legacy frameworks) or detectors whose findings no report shows (#3400, #3754, #3928, #3943,
  #4032).
- With `javaStyle: none`, Checkstyle runs only the layout checks (#4033). On an unclear formatter
  vote, Java runs apply no formatter instead of google-java-format (#4258).
- Stricter rules for shared state, tests that pass by chance and Java concurrency can report code
  that rc.4 passed.

### Fixed

- Hundreds of false positives across the Java, Spring, TypeScript, React, accessibility, i18n,
  test, dead-code, architecture and hygiene rules, found by running nitpicker on large open-source
  projects (#3104, #3916, #3919, #3921, #3922, #3923, #3925, #3927, #3945, #3949, #3950, #3958,
  #4096, #4097, #4098, #4307, #4322, #4323, #4326, #4330).
- Lint steps no longer stall waiting for memory, the effects pass no longer runs out of memory, hung
  engines are stopped at their deadline, and Java runs keep going past an unreadable file (#3401,
  #3957, #4259, #4288).
- Error Prone checks no longer take exponential time on tables of lambdas or a `pom.xml` on the
  class path (#3520, #3760).

## [0.1.0-rc.4] - 2026-12-03

### Added

- A native engine ships inside the package for Linux (x64, arm64), macOS (x64, arm64) and Windows
  (x64). In Java runs it answers for the PMD rules, the SpotBugs and FindSecBugs patterns, Error
  Prone checks, NullAway, Checkstyle and duplicate detection, and a tool whose checks it covers
  completely is not started. In TypeScript runs it computes the structure metrics, the reuse facts,
  the near-duplicate search and many of the lint rules (#2172, #2174, #2196, #2293, #2313, #2473,
  #2505, #2608).
- TypeScript and React rules for lifecycles, async work, leaked resources, wasted renders, stale
  state updates, impure updaters and render side effects (#1894, #2158, #2162, #2397).
- Rules for values, strings, parsing, web inputs, text, paths, URLs, numbers and escaping, in every
  preset where they apply (#1896, #1897).
- Rules for tests that fail by chance: shared mocks, leaked state, concurrent tests, ports, listing
  order, wall-clock limits and temp paths shared between tests, in TypeScript, Java and Spring
  (#2159, #2173, #2330, #2388).
- Rules for work repeated in loops and calls in TypeScript, Java and Python, for recursion and
  worklists without a guard, and for memory patterns in TypeScript tooling (#2305, #2370, #2392,
  #2396, #2413).
- Java concurrency and value rules, and Spring rules for proxies, transactions and caches (#2369,
  #2409).
- Rules for handler status codes, UTC dates and placeholders (#2161), and for tooling code: compiler
  APIs, tool configs, batches and source scans (#2399).
- Java runs scan for security issues and check tool licenses (#395).
- A big run that crashes keeps its finished results and can be resumed (#1409).
- The typed TypeScript checks run against the TypeScript 7 compiler (#2199, #2346).

### Changed

- Reports lead with the findings worth fixing (#1289).
- Large projects run faster and in less memory: one memory budget across workspace projects, smaller
  type-aware lint programs, warm tool JVMs shared on Gradle, findings streamed between processes,
  and the coding-standards lint rules run through oxlint (#1410, #1415, #1964, #2037, #2063, #2079,
  #2095, #2160, #2224, #2282, #2283, #2292, #2298, #2350, #2373).
- Stricter rules that can fail code that passed before: shared-state, release-path, async, value,
  equality and API-misuse bugs, and Java bugs that span files, such as an inherited `equals` across
  modules (#1673, #1876, #1895, #1943).
- `--fix` leaves safe code alone, and the maintainability and performance fixes keep behaviour when
  applied in bulk (#1846, #1848, #1946, #1955, #1972).
- Lint rules, types and test files follow the project's test runner (#284).
- Test coverage counts only the code Vitest runs (#2800), and a change that removes tests widens the
  coverage check only to the code those tests import (#2652, #2665).
- The policy-change check is removed (#2193).

### Fixed

- False positives that rc.3 showed on real projects (#1416).
- The TypeScript collection, reuse, async, fan-out, N+1 and ORM query rules (#1850, #1902, #1903).
- Monorepos: member checks keep running for files outside the member and with a workspace Vitest
  config, packages without a tsconfig use the workspace one, and type-aware lint resolves packages
  hoisted to the workspace root (#1413, #2220, #2225).
- Large Java builds: Gradle 9 with PIT, partial task failures, Maven and Error Prone wiring, PMD 7
  node names and NUL characters in sources (#1981, #2326, #2329, #2360, #2364, #2377).
- TypeScript adapter bugs that dropped a project's lint or dead-code findings (#2363).
- A file ESLint cannot parse is noted instead of failing the run (#1944), `.yarn` is treated like
  `node_modules` (#2295), and dependency-cruiser keeps running on `./module` imports and
  `bundleDependencies: true` (#2157).
- Several out-of-memory kills in one run are reported as one memory problem (#2436).
- Runs that did not complete or wrote more than one report (#1414).

## [0.1.0-rc.3] - 2026-11-17

### Added

- Monorepos and multi-project repositories: `projects` in the root config (folders, globs,
  `{ "path", "preset" }` or `"."`), or detected from npm, Yarn, Bun and pnpm workspaces, uv
  workspaces, Python projects and the outermost Gradle or Maven builds. A run checks the projects a
  change touches and the projects that depend on them; `--project <path>` and `--all` choose
  others. Each project reports under `<output>/<project>/`, with a combined summary and one exit
  code. A config can `extends` a shared config file (#509).
- `nitpicker --fix` fixes findings in every preset: safe recipes and tool fixers run on a plain
  `--fix`, review recipes when their rule is named with `--fix --rule`, and `--fix --dry-run`
  previews the edits. Findings and SARIF say which ones are fixable (#1206, #1246).
- Labels on every rule and finding (`bug`, `security`, `performance`, `reliability`,
  `simplification`, `maintainability`, `tests`, `style`, plus `spring`, `react`, `persistence`,
  `async`). `--label <label>` runs only the analyzers and lists only the findings with that label;
  the console prints counts by label, and `--json`, SARIF, `nitpicker explain` and
  `nitpicker rules --label` carry them (#1223).
- `nitpicker show` prints the last run's findings again, filtered by `--rule`, `--path` or
  `--details`, without rerunning (#1193).
- Per-item I/O rules in every preset: queries or requests once per loop item, lookups once per
  element of a reactive or concurrent pipeline, GraphQL resolvers that query once per parent, rows
  loaded only to change, delete or read one column, accumulators copied in a loop, remote calls in
  transactions or under locks, retries without idempotency or with a stale object, dual writes,
  check-then-write races, blocking work in async methods, scheduled jobs where one failing item
  stops the rest, and queries or in-memory loops that skip the project's soft-delete filter (#1203,
  #1244).
- Rules for bugs that open-source projects fixed: null values in `Collectors.toMap`/`groupingBy`,
  sums that overflow on a `MAX_VALUE` sentinel, HTTP values compared by exact case or split by
  hand, request text that reaches a lookup untrimmed, validation, column and API spec limits that
  disagree, and report-only presence checks by truthiness on optional strings and booleans (#1243).
- Java and Kotlin tests that read the real clock, draw unseeded random values or call a real remote
  host are reported, like in the TypeScript and Python presets (#960).
- The logic rules decide more conditions: counted-loop, value, switch-arm and precondition facts,
  same-file predicate helpers and exact integer arithmetic. New rules report conditions with a
  shorter equivalent form and integer slips, and the logic rules run on Go (#1249).
- JavaScript files that lose type-aware checking through a tsconfig change are reported as a policy
  loosening (`checked-js-scope`) (#1212).

### Changed

- Comparisons check only what a change can affect: analyzers whose inputs did not change are
  skipped, and Gradle multi-project and Maven reactor builds run tests, coverage and mutation only
  on the affected modules. A docs-only change exits 0 at once (#1193).
- One finding per mistake: overlapping rule pairs report once, and `any` chains collapse to one
  finding per value (#1193).
- `report.txt` separates failing from report-only findings and shows metric values; repeated tool
  errors print once with project-relative paths (#1193).
- A TypeScript `tsconfig.json` with only `references` resolves to the referenced config that covers
  the most source and test files, and the run says which one it used. A Vitest config with its own
  `projects` or `include` keeps its test selection (#1261).
- Integration and end-to-end tests get a higher default timeout ceiling. Projects can opt in to the
  test retries their pytest, Gradle or Maven config sets (#1190).
- The Java formatter follows the version and options the build file pins (#1190).
- `init` names peers that are installed but too old, pins TypeScript and picks a Vitest that fits
  the project's Vite (#1190).
- Gradle runs PIT with its own deadline: a slow PIT becomes a tool error and the other findings are
  kept, as on Maven (#1193).
- Container images are published for amd64 and arm64 (#1193).
- Finding identities follow moved packages, folders and modules, so a move does not report old
  findings as new (#1193, #1261).

### Fixed

- Fix false positives found by running nitpicker on open-source projects: Spring config properties
  reported once per overlapping resource root, tab-indented lines reported twice, multi-write
  methods whose callers all run in a transaction, SpotBugs findings on classes without project
  source, ignored results of fluent methods that return `this`, Spring proxy self-calls that only
  join the caller's transaction, and unused eslint-disable directives reported twice (#1190).
- Fix the type check skipping the root files of the project's own tsconfig, dead-code findings on
  published build output and nested packages, files started by path missing as entry points, and
  unsafe-any rules running on files without type information (#1190).
- Fix failing tests that only fail under the `restoreMocks` pin: the message now says so (#1190).
- Fix the dependency-architecture crash on a module that imports itself, and formatting checks that
  skipped hidden files (#1130).
- Fix public-contract findings that were reported once per source root with the wrong paths
  (#1128).
- Fix the structure report of large projects being dropped for exceeding the analyzer output
  limit (#1250, #1259).

### Upgrade notes

- Running at the root of a repository with workspaces or several builds now checks each project
  separately. Add `"projects": []` to the root config to keep one project.
- Expect new findings from the rules above. Only the findings a change adds fail it; existing code
  stays baselined.

## [0.1.0-rc.2] - 2026-11-14

### Added

- Test runners: coverage, CRAP and mutation testing use the project's own runner (Vitest, Jest,
  `node:test` or Mocha), chosen from `tools.tests.runner`, the `test` script, config files or the
  dependencies (#269).
- `tools.typescript.project` selects the project's TypeScript config for the type check and the
  mutation checker (#305).
- `tools.tests.timeouts` sets test and hook deadlines per language and named project (#368).
- `NITPICKER_GRADLE_TIMEOUT_MINUTES` raises the 15 minute budget of each Gradle command (#308).
- Project conventions: nitpicker follows the project's own style, such as quotes, indentation, line
  length, trailing commas, import style and file name casing, in every preset (#261, #266, #280).
- Python: Django and nose2 runners, mutation of unittest suites, pipenv, hatch and conda
  environments, a separate environment for a base with other dependencies, basedpyright, and opt-in
  project configs for pyright, mypy, mutmut, ruff and black (#272, #273, #281, #286).
- Java and Kotlin: every Gradle `Test` task that `check` runs, every project of a multi-project
  build, and JUnit 4, TestNG, Spock and Kotest projects (#242, #279, #387, #389).
- `spring.roles` in the `java` and `kotlin` presets names the project's own controller, service and
  repository annotations or supertypes (#486).
- The base of a TypeScript or JavaScript comparison is installed with the project's own package
  manager: npm, pnpm, Yarn or Bun (#282).
- `"history": { "coChange": true }` turns on a report-only `change-history/co-change` analyzer that
  names production modules that keep changing together (#492).
- `report-baseline.sarif` holds the unchanged findings next to `report.sarif`, which keeps only the
  new ones, and `--all` writes `report.sarif` too (#517).
- Every finding that can be intended ends with the exact `exceptions` entry to add (#396).
- A base whose tests fail no longer blocks the comparison: it becomes a note, and the results that
  need passing tests are judged only in the code the change touches (#390).
- Projects whose only TypeScript is TypeScript 7 run with a bundled JavaScript API (#490).
- `tools.jscpd.precedence` lets a project's `.jscpd.json` set the duplicate detection options, in
  every preset (#379).
- `nitpicker changelog [<version>]` prints a version's entry from this changelog, which now ships in
  the package (#555).
- [Troubleshooting](https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md) explains
  each failure that is not a finding, and the messages whose fix needs more than they say link to
  their entry, for the version you run (#555).

- The Go preset (`"preset": "go"`): gofmt, go vet, tests, coverage and structure limits, duplicates,
  package coupling, dead and test-only code, `go mod tidy`, staticcheck, errcheck and other x/tools
  passes, revive, curated linters for resources, errors, context, types, values and tests, and
  nitpicker's own Go rules for errors, concurrency, package state, HTTP timeouts and I/O in loops
  (#499, #957, #972, #994, #995, #997, #998, #999, #1001, #1002, #1004, #1018, #1023).
- Kotlin on Maven, and Kotlin Multiplatform and Android modules with their source-set excludes
  (#397, #955).
- `nitpicker init` sets a project up (config, install command, agent skill matching the installed
  version, CI with `--ci github`) and checks the TypeScript peers, plus `--version` and a full
  `--help`; a typo in a flag, subcommand or config key suggests the closest one (#495, #696, #932,
  #939, #940).
- A GitHub Action with a job summary and annotations, and CI recipes for GitHub Actions, GitLab CI
  and Jenkins (#512).
- A JSON Schema for `nitpicker.config.json`, structured fix hints in findings, a rule reference, and
  the `nitpicker explain` and `nitpicker rules` commands (#526, #527).
- Paths on the command line check one file or folder, `--json` prints one compact result on stdout,
  and a run with no change since the base skips the analysis (#698, #699, #943).
- Project config opt-ins with `tools.<tool>.precedence`: ESLint, knip, dependency-cruiser, ruff
  lint, coverage.py, SpotBugs, Error Prone, Stryker, TypeScript compiler options and test runner
  retries (#557, #576, #577, #579, #580, #608, #609, #627, #629, #634).
- Analyzer timeouts are configurable (#615), and projects without `node_modules` get a local
  findings cache (#693).
- Tested on macOS, Windows and Deno, with a compatibility table, and the TypeScript 7 type check
  runs under Deno and Bun (#525, #614).
- Failing tests of the change lead the summary, with each failure's location and expected and
  received values, and exit 1 (#719, #730).
- Compile errors in the change are reported as findings, and Gradle failures are condensed (#966).
- Java and Kotlin comparisons reuse the base's PIT results on the head (#962).
- Go: tests under the race detector, mutation testing of the changed lines through
  `go test -overlay`, the test-honesty rules, gosec security rules, and GORM and ent foreign keys
  without an index, with sqlc schema files read (#938, #984, #996, #1065, #1066).
- Container images per preset, smoke-tested in CI and published to GHCR with each release (#561).
- Go: the go-critic checkers, 80 of its 108, each finding named by its checker (#1005).
- Go: `nitpicker --fix` runs the formatters the check uses on the changed files, a line that only
  gofmt reformatted counts as unchanged, and Go gets the copied-constant, test-runtime,
  unused-option and public-alternative-bypass rules (#781, #951, #1045, #1046, #1200).
- Java and Kotlin: `"java": { "buildTool": "maven" | "gradle" }` picks the build when a project has
  both, and `init` says which one it chose and why (#1166).
- Java and Kotlin: `"disable": ["mutation"]` turns PIT off on both sides of a comparison (#1051).
- Java: Spring Java Format is detected as the project's formatter, and the layout checks it owns are
  left out (#1175).

### Changed

Stricter rules, which can fail code that passed before:

- Policy review: a change to `nitpicker.config.json` that checks less than the base fails with
  `nitpicker-config/policy-loosened` until a person accepts it with `--accept-policy-change=<digest>`
  or `NITPICKER_ACCEPT_POLICY_CHANGE=<digest>` (#265, #274).
- A change to the build or test selection that checks less (Gradle `sourceSets` or `exclude`, Maven
  source directories and surefire excludes, pytest `testpaths` and `--ignore`, `do_not_mutate`,
  opted-in tool configs) is a policy loosening in Python, Java and Kotlin too (#385).
- `repository-hygiene` fails a change that commits `.env` files, private keys, archives, binaries,
  files over 1 MB or build output (#289).
- New console output from tests (`console.error` and `console.warn`, or warnings in the JUnit XML)
  fails, in every preset, with `testConsole.allow` for known messages (#264, #292, #391).
- Copies: a renamed copy fails `duplicates/duplicate-clone` in every preset, and a change that edits
  only one of two near-identical copies fails `sibling-copy-edit` (#259, #384).
- TypeScript and JavaScript tests follow honest-test rules (no disabled tests, real clock,
  `Math.random`, network or unrestored fakes), have 5 and 30 second budgets, and mutation testing
  notices weakened tests of unchanged code (#287, #288, #294).
- TypeScript and JavaScript: security rules for SQL built from strings, MD5 and SHA-1, disabled TLS
  checks, HTTP calls without a timeout and unsafe deserialization (#257, #265, #278).
- TypeScript, JavaScript and React: dev dependencies in production code, unused, unlisted and
  unresolved dependencies, hidden test-only exports, and more React mistakes (#226, #267, #268,
  #289).
- TypeScript and JavaScript tests: an assertion in a callback the test does not wait for (#491).
- Python: the one-way rules of the other presets, swallowed errors, logged errors without a
  traceback, tests without an assertion, and the security rules (#228, #273, #277, #283).
- Python: async cancellation that is swallowed or replaced, resources closed while a child task can
  still use them, and unshielded `await` in Trio or AnyIO cleanup (#377, #484).
- Java: PMD's `performance`, `multithreading` and `security` categories, on Gradle and Maven (#374).
- Java and Kotlin: the review checks of the TypeScript preset, such as fixed sleeps in tests, an
  unused `@SpringBootTest` context, test classes without tests, hand-written enum subsets and
  test-only exports (#292).
- Java and Kotlin: limits on class size (20 methods, 10 fields, inheritance depth 3) and folder depth,
  with initializers, lambdas and local functions measured as their own units (#229, #276, #290).
- Java and Kotlin: Spring configuration, bean, proxy, transaction, web, security, JPA and Spring Data
  rules with the same rule ids in both languages, and ArchUnit checks of layering and package layout
  (#279, #388, #398, #513).
- Java and Kotlin Spring projects: a controller that holds a controller, a repository that depends on
  a service, and a singleton that takes a request or session scoped bean without a proxy (#486).
- Java and Kotlin projects on jMolecules: an aggregate that holds another aggregate's root or entity,
  and a value object that holds an entity (#498).
- Java and Kotlin Spring projects: request data stored in a singleton or static field (#542).
- Java and Kotlin: external effects that run while a class or file loads (#518).
- Python: domain purity follows effects through project helpers, and effects at import time fail
  (#503).
- Kotlin: the security, logging and review checks of the other presets, lint for Kotlin tests, and
  coroutine test rules such as `delay` on a real dispatcher inside `runTest` (#250, #380, #382,
  #489).
- A slow test that the change adds fails in every preset, Java included (#242, #287).

- Java: the patterns agents get wrong, on Gradle and Maven: `Optional` misuse, cast after
  `instanceof`, sneaky throws, swallowed interrupts, `Collectors.toList`, unclosed streams, side
  effects in `forEach`, SQL built by concatenation, nested regex quantifiers, honest-test rules
  (sleeps, disabled tests, assertions in control flow), banned APIs, renamed clones, package cycles,
  unused declared dependencies and `javac -Xlint` (#275).
- Java: the full PIT mutator set, and Javadoc and KDoc content follows the shared doc-comment rule
  (#635, #694).
- Every preset: service lookups outside composition points, method forwarding aliases in one class,
  unbounded fan-out of remote calls (also through Reactor, Kotlin Flow and RxJS), blocking calls in
  async code, timeout scopes that cannot cancel and timeouts that leave the work running, cleanup
  that can be cancelled and tasks that outlive their resource, lock-order inversions and
  inconsistently locked fields, and one way for command-line programs to write to standard output
  (#550, #551, #558, #564, #565, #570, #601, #625, #861).
- Every preset: tri-state booleans, falsy defaults, reassigned parameters, compatibility shims and
  naive datetimes; unused parameters; shared state updated across `await` or a suspend call (#371,
  #487, #566).
- Tests in every preset: weak assertions, exact float comparisons, assertions in loops, retries set
  in test code (and a test that passes only on a rerun or retry fails), tests that copy a production
  constant, process-wide state changed without restoring it, mutable state shared by tests, tests
  that mock the class under test, mocks without a spec, relaxed MockK mocks and patches that miss
  the lookup, inverse functions no test round-trips, and containers or servers started for each test
  (#585, #628, #631, #632, #700, #701, #703, #720, #858, #860, #862, #937, #941, #953, #965, #1012).
- Data access in every preset: rows counted, filtered, sorted or aggregated in memory (in Java and
  Kotlin also Spring Data results), streamed rows collected into one collection, unordered pages and
  unbounded query arrays, two to-many relations joined in one query, foreign keys without an index,
  eager relations and cascading removes on many-to-many, ORM schema sync at startup and query
  logging, and migrations added out of order or with hardcoded names (#824, #854, #857, #914, #916,
  #926, #969, #970, #982, #986, #988, #990, #1026).
- Correctness: unhandled rejections of void promises, writes to properties of parameter objects,
  recursive map updates, URI parsing of runtime text outside a handled parse, numbers tested for
  truthiness, singular and plural inputs, unchecked schema fields, partial enum and union
  predicates, subprocess waits without a timeout, streams and clients without an `error` listener,
  dates in the server's time zone, log arguments that do not match the format (Java and Kotlin),
  reused stateful regexes, closeables nothing closes, shareable objects built on every call, seconds
  mixed with milliseconds and 32-bit epoch times, generated `equals`/`hashCode`/`toString` over
  cyclic or inherited fields, request numbers, booleans and dates read without conversion,
  collection forms with a cheaper equivalent, and environment reads outside the composition root
  (Java and Kotlin) (#819, #820, #823, #825, #826, #847, #848, #851, #852, #853, #855, #856, #863,
  #864, #919, #921, #922, #945, #959, #961).
- Logic: boolean logic with a simpler exact form, conditions earlier guards already decide
  (TypeScript and JavaScript), copy slips in operands such as the same operand twice or
  contradicting comparisons, and the TypeScript logic rules the presets left off (#911, #913, #915,
  #968, #979, #985, #987, #989).
- Regular expressions in every preset except Go: parts that never change the match, duplicates,
  misleading assertions, forms with a shorter equivalent and super-linear backtracking (#918, #927).
- Spring (Java and Kotlin): more proxy annotations (Resilience4j, Micrometer, JSR-250, method
  validation and the project's own), reactive `findAll` filters, static post-processor beans, beans
  that never release what they start, writes outside a transaction or in a read-only one, cache
  writes inside one, untyped request body fields, property keys that bind to nothing, exceptions
  that reach the client as a 500, and HTTP calls without a timeout in every Java project (#818,
  #849, #850, #859, #865, #866, #924, #950, #978).
- Java and Kotlin: duplicate, copy-edit and name-collision rules, shared classes that only one
  feature uses, Kotlin validation annotations without a use-site target, and generated Kotlin
  mutants are filtered and the rest enforced (#412, #606, #637, #949).
- Python: `typing.cast` and explicit `Any`, reviewed Ruff pitfall families, unresolved imports,
  assertions in test control flow and switched-off tests, and the shared feature boundary rules
  (#372, #373, #449, #477, #636).
- Every preset: promises and futures with no failure path, and configuration strings tested only for
  null or undefined (#917, #925).
- Python: a negated `if`/`else`, a negated ternary and an all-negated chain (#980).
- Python and Kotlin: imports around public entry points (#971).
- Feature boundaries and domain purity in every preset, Go included: imports of another feature's
  internals, shared code that imports a feature, feature cycles, using another feature's entities or
  repositories instead of its services, and domain code that reaches adapters, I/O, clients, loggers
  or randomness. Java and Kotlin read the features from a class graph; Go also gets the deep-module
  design signals, most of them report-only (#1158).
- Tests, review comments and concurrency in every preset: assertions in iterating callbacks, dropped
  test callbacks, messages after assertions, repeated string literals, unused parameters of public
  methods, generic names, hardcoded secrets and secrets in logs, TODOs without an issue and
  commented-out code in Java, boolean flag parameters, cleanup that stops at the first failed
  release, close functions that leave requests pending or listeners and timers attached, cached
  failed promises, long-lived maps that only grow, unbounded waits, blocking calls reached from
  async code and unhandled root coroutines (#1163).
- Near-duplicate copies, proved equal from syntax trees, in every preset except Go; collection steps
  whose result is thrown away; conditions that earlier guards decide, now in Java, Kotlin and Python
  too; and duplicate branches in every preset (#1191).

Other changes:

- Boundary validation and catch-block logging rules follow the libraries the project uses (valibot,
  yup, joi, winston and others, not only zod and pino), and Spring test-profile checks follow the
  project's own profile names (#263).
- Project tool configs for ruff, black, mypy, pyright, mutmut, ktlint, ktfmt and detekt are read only
  when `tools.<tool>.precedence` lists `"project"` (#266, #273).
- Python complexity comes from the syntax tree, and a flat `else if` chain counts as one nesting level
  in Python, TypeScript and Java (#227).
- Gradle failures show the failure block first and link the full build log (#307).
- The console summary groups policy loosenings by kind and prints the digest and the acceptance
  command once (#370).

- Legacy findings stay legacy across moves, renames, reformatting, new parameters, overloads and
  repeats, and count findings on legacy code are held at their base count (#573, #612, #621, #623,
  #722, #723).
- The console summary groups findings by rule, prints each exception entry once, folds mutation
  entries per function and shows report-only design findings; output off a terminal is plain (#537,
  #689, #702, #718).
- TypeScript and JavaScript `--fix` writes safely and touches only the files the gate checks;
  formatter findings name `nitpicker --fix` or the exact command (#613, #931, #947).
- Project facts come from the Git file set, not the whole tree, and the preset is checked against
  the folder's build files when the config loads (#521, #958).
- A run that checked only the analyzers named with `--analyzer` says so (#690).
- TypeScript and JavaScript: `nitpicker/no-null` allows `null` as an object field, array element or
  conditional branch in the data passed to `JSON.stringify`, where it is the JSON value for nothing
  (an explicit `null` field of a request body, or a key a tsconfig or merge patch must unset) (#1100).
  `null` built outside the call, or passed to another function inside it, is still reported.
- Java: Error Prone's `ForEachIterable` and `FieldCanBeStatic` are off. Every Error Prone release
  from 2.26 to 2.52 crashes on them for record patterns with `var` bindings and Lombok `@Getter`
  fields; `pmd/ForLoopCanBeForeach` and `spotbugs/SS_SHOULD_BE_STATIC` now report those loops and
  fields (SpotBugs only when the initializer is a compile-time constant).
- An added `layout.entryPoints` or `python.entryPoints` entry is listed among the policy changes
  and no longer fails the gate as a `nitpicker-config/policy-loosened` finding, so it needs no
  `accept-policy-change` approval (#1094). An entry that covers a file other production code
  imports, such as a `**` glob, still fails, as do exceptions, exclusions, disabled analyzers and
  the other loosenings.
- A run given paths mutates only the files in scope, and a comparison mutates only the Java and
  Kotlin code the change touches (#974, #1078).
- Java 25: sources are read with Checkstyle 13.5, PMD 7.16 and google-java-format 1.35, and the
  JaCoCo agent runs at the project's own version and reads Java 25 class files (#1086).

### Fixed

- TypeScript: the type-aware lint rules run on projects whose tsconfig sets `rootDir`, `rootDirs`,
  `isolatedDeclarations`, an option TypeScript 7 removed, or a `types` entry that is not installed.
  Any other tsconfig error oxlint reports now fails the ESLint analyzer with a message naming it,
  instead of reporting without the type-aware findings (#1056).
- Maven: a project that binds its own JaCoCo `prepare-agent` (Spring Boot apps often do) no longer
  aborts its test JVM with two JaCoCo agents; nitpicker's agent runs at the project's JaCoCo version
  (#1052).
- Java 25 class files: JaCoCo moves to 0.8.16, PIT to 1.22.1 and SpotBugs to 4.9.8. Before, a
  Java 25 build lost coverage and mutation results to a tool error, and SpotBugs reported nothing
  without saying so (#1068).
- Java 25 sources: Checkstyle moves to 13.5.0, PMD to 7.16.0, google-java-format to 1.35.0 and
  palantir-java-format to 2.90.0, so module imports and statements before `super(...)` parse; the
  formatter check no longer comes back empty when the formatter fails. Checkstyle and the
  formatters run on JDK 21 or newer, and the source parsers and `--fix` run on a JDK that reads the
  project's language level (#1068). PMD findings of every priority still fail the gate, though
  PMD 7.16 marks its lower priorities as notes.
- An uncommitted edit made in the same second as the last index write is no longer analyzed as the
  old content (#258).
- A timed-out Gradle build is stopped, with the processes it started, before the next snapshot
  begins (#312).
- A `**/` exclude no longer crashes the dependency analyzers (#306).
- Mutation testing keeps running when the project already has TypeScript errors (#295).
- Gradle: excluded JUnit tags stay out of mutation runs, modules without Java sources are not
  formatted, and architecture tests no longer change application coverage (#309, #310, #311).
- Import-only clones are no longer reported, and an `exclude` on either file of a clone lifts it
  (#231).
- A branch that changes `layout` no longer reports existing test-helper findings as new (#386).
- SARIF locations are relative to the repository root, so code scanning resolves them in a project
  in a subfolder, and the files hold no absolute path of the machine that ran them (#517).

- `nitpicker cache publish` refuses options it does not take, such as `--rule` and `--defer-exit`,
  which it used to ignore.
- oxlint no longer fails with "oxlint planning exited with 2" when nitpicker is installed under a
  `node_modules` folder that `.gitignore` lists.
- Coverage gaps no honest change can close are no longer reported, project settings and annotations
  no longer hide code from coverage, and mutants of unreached code count as not covered in diff runs
  (#528, #691, #692).
- Base findings are recomputed when nitpicker itself changes, and a fresh consumer install no longer
  trusts a stale npm cache (#538, #736).
- Vite loads through Vitest, so pnpm projects run coverage and mutation, and `file:` packages
  outside the repository install for the base (#586, #618).
- Jest, `node:test` and Mocha console output is attributed to the right test and file (#602, #610,
  #626, #930).
- Type check config diagnostics point at the project's `tsconfig`, and Stryker's TypeScript 7
  checker runs in comparisons (#603, #731).
- Gradle: included plugin builds and `buildSrc` stay unconfigured, task dependencies are no longer
  resolved while projects configure, and Spring AOT and generated source sets are left out of the
  Java analysis (#604, #724, #732).
- Repository-local Git variables a hook passes no longer leak into nitpicker, a base is found in a
  repository without a remote, and a killed build that blocks worktree cleanup keeps the report
  (#605, #697, #717).
- Only the `reports/quality` output folder is skipped, not every `reports` folder (#617).
- SARIF columns, base ids and file size fit code scanning (#624).
- Diff worktrees are checked out under the real temp path, which fixes runs on Windows with short
  temp paths (#993).
- A Node.js older than 22.14 gets a message naming the required version instead of a crash (#695).
- Java: Spring architecture findings no longer print their exception sentence twice, which made
  the Java analyzer fail on most Spring projects and report no Java findings (#1050).
- A finding that fails nitpicker's finding schema is left out with one tool error that names it,
  and the analyzer's other findings are kept (#1050).
- Java: an Error Prone check that crashes is turned off for the run and reported as one
  `errorprone/check-crashed` tool error; the other checks' findings are kept (#1069).
- TypeScript and JavaScript: type-aware lint rules run on more tsconfig setups (a `rootDir`,
  `isolatedDeclarations`, `rootDirs`, unresolved or hoisted `types`, options TypeScript 7 removed),
  and a tsconfig oxlint still rejects fails the analyzer with a message instead of silently linting
  nothing (#1056, #1074).
- Java and Kotlin: a PIT run that fails or times out is reported as one tool error, and the module's
  other findings are kept (#1051, #1073).
- `.ts` imports are graphed as runtime imports when the tsconfig rewrites extensions (#1080).
- `sibling-copy-edit` ignores type-only syntax when it compares copies (#1105).
- Java and Kotlin runs keep going when head tests fail, the build times out or tests fail only under
  PIT, and report what happened instead of dropping every finding; a Maven aggregator pom with a
  versionless annotation processor no longer aborts the run (#1164, #1169, #1172, #1178).
- A test console line longer than 300 characters no longer drops every Java finding (#1162).
- PMD regex findings are no longer dropped, Error Prone's known crash on Lombok classes is a notice
  instead of a tool error, an ESLint plugin that does not support the running ESLint is named, and a
  TypeScript or JavaScript run with no files under its source roots says so (#1168, #1174, #1180,
  #1181).
- A tool killed by a signal says so, and names the likely out-of-memory kill; a file PMD could not
  process is reported as a `pmd/processing-error` notice instead of passing as clean (#1173, #1179).
- Java: fewer false positives from `HardCodedCryptoKey` (keys from parameters, fields, calls or the
  environment), `SpringValidRequestBody` (only bodies whose type has validation constraints) and
  `StreamResourceLeak` (streams closed by `Flux.using` or `Mono.using`), and PMD messages no longer
  show an unrendered `${...}` (#1170, #1171, #1176, #1177).
- TypeScript: a project's `isolatedDeclarations` no longer breaks the type check or mutation run,
  `vitest/expect-expect` is off in type-test files, a curried arrow counts once in the structure
  limits, `no-copied-constant` reads only the imported modules' constants, and tests accept `_`
  for unused parameters (#1182, #1183, #1184, #1185, #1187).
- TypeScript: a test file that fails to load for what looks like missing configuration gets a hint
  about ignored `.env` files, and a mutation run that executed no tests says what to check (#1186).
- `init` names the supported range for an installed peer that is too old, and `committed-binary`
  accepts tarballs used as local `file:`, `link:`, `portal:` or relative-path dependencies (#1165,
  #1167).

### Upgrade notes

- Checkstyle 13.5 renames some rules: `checkstyle/MemberName` is now
  `checkstyle/GoogleNonConstantFieldName`, `checkstyle/OperatorWrap` is `OperatorWrapNL` or
  `OperatorWrapEOL`, and `checkstyle/AnnotationLocationMostCases` is
  `AnnotationLocationMethodsAndCtors` or `AnnotationLocationTypeAndPackage`. A check with an `id`
  reports as that id. Rename `exceptions` entries that use the old names.
- Checkstyle and the Java formatters need JDK 21 or newer to run. The project can still compile
  for an older release; nitpicker finds an installed JDK 21 (or a Gradle toolchain) for them.
- `vitest` and `@vitest/coverage-v8` are needed only when Vitest is your test runner. Install the
  peers of the runner you use.
- A `react` key with `"preset": "javascript"` is a configuration error. Use the TypeScript preset for
  React.
- `lizard` is no longer needed for Python.
- A project that relied on nitpicker reading its own `pyproject.toml`, `mypy.ini`, detekt or ktlint
  settings now needs the `"project"` opt-in described in
  [Your project's tool configs](https://github.com/jhonDoe15/nitpicker/blob/main/docs/usage.md#your-projects-tool-configs).
- Expect new findings wherever a rule above is stricter. Only the findings a change adds fail it;
  existing code stays baselined.
- Drop `--rule` and `--defer-exit` from a `nitpicker cache publish` step: it now refuses them.
- Go projects need the Go toolchain; the [Go
  guide](https://github.com/jhonDoe15/nitpicker/blob/main/docs/go-preset.md) lists the tools the
  preset runs.

## [0.1.0-rc.1] - 2026-10-16

### Added

- Presets for TypeScript (the default, with React rules), JavaScript, Python, Java (with Spring rules,
  on Gradle and Maven) and Kotlin (on Gradle).
- A comparison of the merge base with your change that fails only on new enforceable findings, with
  exit codes 0, 1 and 2, `report.txt`, `report.junit.xml`, `report.sarif`, `summary.json` and
  `new-findings.json`.
- `--all`, `--fix`, `--base`, sharding with `nitpicker aggregate`, a findings cache and
  `nitpicker cache publish`.
- `nitpicker.config.json` with exceptions, thresholds and custom analyzers.
- One agent skill per preset, shipped in the package.
- Install from an attached tarball with a checksum, for versions that are not on npm.

[Unreleased]: https://github.com/jhonDoe15/nitpicker/compare/v0.1.0-rc.6...HEAD
[0.1.0-rc.6]: https://github.com/jhonDoe15/nitpicker/releases/tag/v0.1.0-rc.6
[0.1.0-rc.5]: https://github.com/jhonDoe15/nitpicker/releases/tag/v0.1.0-rc.5
[0.1.0-rc.4]: https://github.com/jhonDoe15/nitpicker/releases/tag/v0.1.0-rc.4
[0.1.0-rc.3]: https://github.com/jhonDoe15/nitpicker/releases/tag/v0.1.0-rc.3
[0.1.0-rc.2]: https://github.com/jhonDoe15/nitpicker/releases/tag/v0.1.0-rc.2
[0.1.0-rc.1]: https://github.com/jhonDoe15/nitpicker/releases/tag/v0.1.0-rc.1
