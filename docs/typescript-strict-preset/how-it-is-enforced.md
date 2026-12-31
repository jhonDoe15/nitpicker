# How it is enforced

Part of the [TypeScript strict preset guide](../typescript-strict-preset.md).

- `languages/typescript/preset/defaults/eslint.config.mjs` (the `eslint-lint` analyzer) adds `strictPresetConfig()` from
  `languages/typescript/preset/eslint-config/strict.mjs` to typescript-eslint's strict type-checked config. Rules that
  strict replaces are removed: `consistent-type-assertions`, `explicit-member-accessibility` and
  `no-unsafe-type-assertion` (the `as`, class and member bans cover them), and `no-explicit-any` and
  `no-non-null-assertion` are off in production code because the strict selectors report the same
  sites with a message that names the allowed form.
- The unsafe-any checks (`no-unsafe-member-access`, `no-unsafe-assignment`, `no-unsafe-call`,
  `no-unsafe-argument`, `no-unsafe-return`, `restrict-template-expressions` and
  `restrict-plus-operands`) and `no-unnecessary-condition` run on TypeScript files and JavaScript
  files covered by a project tsconfig with `checkJs: true`, including inherited options and
  referenced projects. Untyped JavaScript in a TypeScript project is still reported by
  `javascript-in-typescript-project`. The JavaScript preset keeps its own type-checked policy.
  Known difference from typescript-eslint, which runs `no-unnecessary-condition` on every
  JavaScript file: in an unchecked file the types come from literals alone (a property set to
  `null` is typed `null` although other code stores numbers in it), so the rule would call a live
  check "always nullish".
- The unsafe-any checks and `no-redundant-type-constituents` do not report a value of the
  compiler's `error` type (an unresolved import, a missing global). Known difference from
  typescript-eslint, which reports both the compiler error and one finding per use of the broken
  value: the type check reports the root error once, and the uses come back if they are still
  unsafe once it is fixed. This holds also when the `typescript-typecheck` analyzer is not selected.
  A real `any` stays reported.
- A project that opts in with `tools.eslint.precedence` has its own `eslint.config.*` layered over these
  configs (`layeredPolicy` in `languages/typescript/adapters/lint-engine/project-layer.mts`), on both lint
  engines and for the JavaScript preset too. It can add rules and tune nitpicker's, only on the files
  nitpicker runs each rule on, and never switch one of them off. Its `no-restricted-syntax`,
  `no-restricted-globals` and `no-restricted-properties` entries are added to nitpicker's, and a `max-*`
  or `complexity` limit takes the lower of the two. Any other options replace nitpicker's for the files
  the entry matches, which can weaken a rule (`allowEmptyCatch: true` for `no-empty`), so the policy
  review lists each nitpicker rule whose options the project replaces; see
  [ESLint configs](../usage.md#eslint-configs-typescript-and-javascript-presets).
- A file that does not parse (a data file saved as `.js`, say) becomes one report-only `unparsed-file`
  note naming the file and the parse error, from `eslint-lint` and the other ESLint and oxlint analyzers
  as from `structure` and `coding-standards`. The other files keep their findings, and an old broken file
  does not fail every change.
- `no-restricted-syntax` is one rule with one list per scope. ESLint flat config replaces a rule's
  options when several config objects match the same file, so each scope carries the complete list:
  `restrictedSyntaxByScope` in `eslint-config/strict.mjs` has `source`, `configFile`, `domain` and `adapters`, and
  the `domain` and `adapters` lists contain the `source` list plus their own selectors. Default
  exports, `null`, promise chains and the domain/ UI-framework ban left these lists for rules of
  their own (`nitpicker/no-default-export`, `nitpicker/no-null`, `nitpicker/no-promise-chain`,
  `nitpicker/no-ui-framework-in-domain`). The loop and `forEach` selectors live in
  `strict-control-flow.mjs` and are part of `source`; `domain` drops
  the loop and `forEach` ones because its own selectors report those nodes with a stricter message. Add a
  selector to the list of its scope; a test proves that a file under `features/x/domain/` gets both
  the global and the domain bans.
- The React scope lives in `languages/typescript/preset/eslint-config/react/react-scope.mjs`; see "React"
  above and `docs/internals/presets/typescript.md`. Its rules are strict rules too (`react-rules.mjs` lists them).
- The i18n scope lives in `languages/typescript/preset/eslint-config/i18n/i18n-scope.mjs`; see
  "Internationalized messages" above and `docs/internals/presets/typescript.md`. Its rules are strict rules too
  (`i18n-rules.mjs` lists them).
- The server scope lives in `languages/typescript/preset/eslint-config/server/server-scope.mjs`; see
  "Server code" above. Its rules, `nitpicker/no-local-time-zone` and
  `nitpicker/no-uncoerced-request-input`, are strict rules too. The same file turns on the boolean-cast
  part of the second rule for browser apps.
- The test rules live in `languages/typescript/preset/eslint-config/strict-tests.mts` (`strictTestConfigFor(layout)`),
  which `strictPresetConfig()` includes. They follow the layout's test roots and are strict rules,
  so the differential gate holds touched test code to them. The test `no-restricted-syntax` list
  (`testRestrictedSyntax`) reuses the `as` selectors of `strict-escape-hatches.mjs` and the
  loop and `forEach` selectors of `strict-control-flow.mjs`, whose loop message also names
  `it.each`; promise chains in tests are `nitpicker/no-promise-chain`.
  `evals/detectors/gate-agreement.test.mts` checks that the evaluation harness's code-shortcuts
  detector and this list report the same constructs in a test file.
- `domain/` and `adapters/` rules are scoped by the globs `<sourceRoot>/main/features/*/domain/**`
  and `<sourceRoot>/main/features/*/adapters/**`. They follow the layout's source roots.
- The boundary rules (`languages/typescript/preset/architecture/strict-boundary-rules.mts`) are part of the default
  dependency-cruiser config used by the `dependency-architecture` analyzer.
- `no-import-outside-roots` (`languages/typescript/preset/architecture/outside-roots/`) fails production code that
  imports a project file under no source or test root. Packages, Node built-ins, `.json` files,
  `generated/` and paths in `exclude` are not counted; the other built-in output folders (`dist/`,
  `build/`, `coverage/`, `reports/`, `target/`) are, because the `dependency-architecture` analyzer
  drops only `node_modules` from the graph (`DEPENDENCY_PATH_PATTERN`) and leaves the output folders
  unfollowed but visible. Generated code is commonly imported from `generated/`, so that folder stays
  allowed. Its message names the ways out: move the file under a source root or add its folder to
  `layout.sourceRoots`; to leave it unchecked, list it in `exclude`. Imports into another package of the
  same workspace and into `vendor/`, `vendored/` or `third_party/` folders are not reported either: those
  files belong to the run of their own package, or are third-party code
  ([#3810](https://github.com/jhonDoe15/nitpicker/issues/3810)). This also lets a deep relative import
  into a sibling package through; the import rules of that package do not see it.
- `src/main/composition-root.{ts,tsx,mts,js,jsx,mjs}` and `src/main/composition-root/index.*` are knip entry
  points, since nothing imports the composition root.
- An export that a Gradle script calls by name is used: `exports` and `test-only-export` skip it when one
  `*.gradle` or `*.gradle.kts` file of the project quotes its file name, names its folder and passes
  the export's name as a later argument (`nodeCalls.run(file('tools/effects.mts'), 'submit')`), outside comments.
- Touched code is enforced by the diff engine (see "How touched code is detected").
- Exceptions go through `exceptions` in `nitpicker.config.json`. An exception names one rule id and
  turns that rule off for the listed paths. For a dependency-cruiser boundary rule (the `domain-*`
  rules, for example `domain-does-not-import-node-io`), the rule id is the rule's name and the paths
  are the importing files. `no-restricted-syntax` is a single rule id, so an
  exception for it lifts every selector (all the syntax bans) for those paths; prefer fixing the
  code, and keep such exceptions narrow. The bans that frameworks and libraries legitimately need
  lifted have their own rule ids, `nitpicker/no-default-export`, `nitpicker/no-null` and
  `nitpicker/no-promise-chain`, built from the same `{ selector, message }` lists, so an exception
  for one of them leaves the other bans on.
- Upgrade note: these three bans, and the UI framework ban in `domain/`
  (`nitpicker/no-ui-framework-in-domain`), used to be `no-restricted-syntax` selectors. An existing
  `no-restricted-syntax` exception no longer lifts them; add an entry for the new rule id with the
  same paths.
- The rules nitpicker adds are not ESLint rules, but the same `exceptions` key accepts them: `file-lines-limit`,
  `line-length-limit`, `folder-files-limit`, `function-lines-limit`, `function-statements-limit`,
  `function-control-nesting-limit`, `function-parameters-limit`, `folder-depth-limit`, `package-cycle`,
  `class-methods-limit`, `class-fields-limit`, `inheritance-depth-limit`, `crap-score-limit`, `crap-coverage-unknown`,
  `changed-branch-coverage`, `mutant-survived`, `mutant-nocoverage`, `stability-direction`, and the dead-code findings
  `files`, `exports` and `types`, plus the reuse rules (`shared-used-by-one-feature`, `duplicate-definition`,
  `sibling-copy-edit`, `near-duplicate`, `duplicate-branch`, `result-slip`, `exported-name-collision`,
  `parallel-modules`, `repeated-key-table`, `repeated-format`, `restated-list`, `restated-schema`,
  `repeated-hook-logic`, `repeated-block`, `unread-setting`, `second-library`, `library-copy`, `helper-copy`,
  `redefined-library-component`, `new-icon-asset`), `list-item-fetch`, `undefined-client-env`,
  `server-action-without-auth`, `request-without-route`, `stale-prop-copy`, `lossy-json-type`, `failed-read-as-empty`, `rescanned-stream-text`,
  `work-outlives-timeout`, `unchanged-search-in-loop`, `overwritten-optional-spread`,
  `overwritten-merge`, `no-imported-state-change`, `skipped-request-validation`, `unrounded-cents`,
  `ignored-falsy-value`, `payment-amount-from-request`, `skipped-month`, `lost-update`, `stored-secret-in-response`, `row-change-without-effect`, `hidden-job-failure`,
  `unverified-token-trusted`, `query-outside-transaction`, the unused-API rules and `component-story-missing`, which come from the `coupling` and
  `structure` checks, not from ESLint; the JavaScript preset runs them too, except
  `restated-schema`, `lossy-json-type` and `skipped-request-validation`, which need written types. The structure, CRAP
  and coverage rules take an optional `function` (required for `changed-branch-coverage`) that limits the entry to one
  function. The message of each finding prints the entry. See [Exceptions for rules nitpicker
  adds](../usage.md#exceptions-for-rules-nitpicker-adds).
- `function-parameters-limit` leaves alone a parameter list that somebody else's type fixes. In a TypeScript file this
  covers an arrow function, function expression or object method given to a call (directly or in an array argument) or
  to a JSX prop, held by an object, or in a default export checked with `satisfies` or a cast. One assigned to a
  variable or class property is covered only when the assignment has an annotation, `satisfies` or a cast. It is then
  not counted when none of its parameters has a type, a default or `...`, or when the variable or property is annotated
  with a named type (`: ErrorRequestHandler`). An annotation written out in place, or naming a type alias or interface
  of the same file, is still counted, since it can be changed there. A four-parameter function ending in Express's
  `NextFunction` is an error handler and is not counted. In a JavaScript file only the four-parameter callbacks of
  `reduce` and `reduceRight` are left alone.
- `function-control-nesting-limit` counts a function written in place as the argument of a list call (`forEach`,
  `map`, `flatMap`, `filter`, `some`, `every`, `find`, `findIndex`, `findLast`, `findLastIndex`, `reduce`,
  `reduceRight`) as one level, like the loop it replaces, when it holds a control statement. The finding is on the
  function around it. A callback whose own statements are over the limit keeps its own finding and is left out of that
  function. In Java the calls are `forEach`, `forEachOrdered`, `map`, `mapToInt`, `mapToLong`, `mapToDouble`,
  `mapToObj`, `flatMap`, `filter`, `peek`, `anyMatch`, `allMatch`, `noneMatch`, `removeIf`, `replaceAll`, `ifPresent`
  and `ifPresentOrElse`. Callbacks of other calls, functions stored in a variable first and anonymous classes start
  again at zero. A callback written in a condition, a loop header or a `switch` subject counts from the depth of that
  statement.
- The `else` after a branch that always leaves is reported on the first `else` of an `if` chain only, and not when the
  `else` block declares a name (`let`, `const`, a class, a function, a type, an interface or an enum). After `return`
  it fails the run; after `throw`, `continue` or `break` it is report-only.
- `folder-depth-limit`: code may sit at most one folder below `features/<feature>/<layer>/` (a file in
  `domain/orders/x.ts` is fine, one in `domain/orders/rules/x.ts` is not), so nesting cannot dodge
  the 6-files-per-folder limit. `thresholds.folderDepth` changes the one folder. `__tests__` and `__mocks__` folders do not
  count as a level. A folder already deeper on the base fails only when it gets deeper, and the rule takes exceptions like the file
  limits.
- `class-methods-limit` (20), `class-fields-limit` (10) and `inheritance-depth-limit` (3) hold a class in the
  production sources to the same limits as the Java, Kotlin and Python presets, and the JavaScript preset runs
  them too. A class declaration or class expression counts; an object literal or a module does not. Methods
  include accessors and static methods but not the constructor, and an overload counts once. A method that only calls
  the same method, with the same parameters, of a field typed as an interface the class `implements` does not count. Fields are the
  instance fields: class fields and constructor parameter properties, not static ones. The depth is the length of
  the `extends` chain through the project's classes; a base class outside the project (a library class or a mixin
  call) ends the chain and counts one level, as in Java. `thresholds.classMethods`, `classFields` and
  `inheritanceDepth` change the limits, a class already over a limit on the base fails only when it grows, and
  the rules take exceptions like the file limits.
- The reuse rules (`shared-used-by-one-feature`, `duplicate-definition`, `sibling-copy-edit`, `near-duplicate`,
  `duplicate-branch`, `result-slip`, `exported-name-collision`, `parallel-modules`, `repeated-key-table`,
  `repeated-format`, `restated-list`, `restated-schema`, `repeated-hook-logic`, `repeated-block`, `unread-setting`, `second-library`,
  `library-copy`, `helper-copy`, `redefined-library-component`, `new-icon-asset`), `list-item-fetch`,
  `undefined-client-env`, `server-action-without-auth`, `request-without-route`, `stale-prop-copy`, `lossy-json-type`,
  `failed-read-as-empty`, `rescanned-stream-text`, `work-outlives-timeout`, `unchanged-search-in-loop`,
  `overwritten-optional-spread`, `overwritten-merge`, `no-imported-state-change`, `skipped-request-validation`,
  `unrounded-cents`, `ignored-falsy-value`, `payment-amount-from-request`, `skipped-month`, `lost-update`, `stored-secret-in-response`, `row-change-without-effect`,
  `hidden-job-failure`, `unverified-token-trusted` and `query-outside-transaction` come from the `coupling` and `structure` checks, not from ESLint, and
  take exceptions the same way; the JavaScript preset runs them too, except `restated-schema`, `lossy-json-type` and
  `skipped-request-validation`.
- `layout.sharedRoots` and `layout.featureRoots` (folder globs, default `<sourceRoot>/main/shared` and
  `<sourceRoot>/main/features`) change which folders `shared-used-by-one-feature` and
  `foreign-feature-persistence` treat as shared and as features; `[]` in `featureRoots` turns it off. The ESLint boundary rules keep the default layout.
  When feature roots nest, a file belongs to the innermost one. A folder a configured `sharedRoots`
  glob matches is shared even inside a feature folder; while `sharedRoots` is not set, a folder the
  default shared root matches inside a feature folder is part of that feature, so
  `shared-used-by-one-feature` does not report its modules and `foreign-feature-persistence` counts
  them as that feature's own. A configured glob that matches no
  folder is named in a notice.
- `layout.excludedGlobs`, `layout.entryPoints` and `layout.sourceRoots`/`layout.testRoots` are all valid `layout` keys. The
  default `testRoots` are `test`, `tests`, `__tests__` and `e2e` (repo-root folders only, so
  `src/crypto/e2e/` stays production code; a missing one is ignored). Type checking, duplicate
  detection, dead-code analysis and the test-file lint scopes cover all four. The roots must be
  directories; `excludedGlobs` are globs and replace the built-in exclusions;
  `entryPoints` are globs added to knip's entries for files that are loaded by path, not imported (what
  they re-export is not reported as `test-only-export`);
  the module-load-effects check does not apply to them, since running at load is what a script does.
  The TypeScript and JavaScript presets add the files that something starts by path, so they need
  no entry: a file that a `package.json` script or a GitHub Actions step runs (`node`, `tsx`,
  `ts-node`, `bun`, `nodemon` and similar launchers, including the modules given to `--import`,
  `--loader`, `--require` and `--test-reporter`, which may also `export default`); a file named by a
  literal path in `new Worker(...)`, `fork(...)` or a spawn of `process.execPath`, in a script that
  uses them; a file that a Gradle or Maven task runs with `node`; and a file with a shebang or a
  main-module guard (`import.meta.main`, `require.main === module`, `process.argv[1]` compared with
  the file's own URL). Only a path that names a tracked file counts, and a compiled name
  (`worker.js`) finds its source (`worker.ts`). `layout.entryPoints` stays for what this misses.
- A root `e2e/` of Playwright or Cypress specs needs no exception. Its specs need no production
  import (`nitpicker/test-must-use-production-runtime` and the `test-runtime` analysis skip it, as
  they skip `contract/`), `async ({}, use)` fixtures are allowed there, and the folder is never
  mutated. The type check adds the DOM lib when the folder exists, so `document` and `window` inside
  `page.evaluate` compile (the lib then applies to every file in that check). The default quality
  test run does not run `e2e`, since end-to-end runners start those tests themselves; a `testRoots`
  you list yourself is always run, so list `e2e` to keep a vitest or supertest suite there.
- A Jest project with tests in a root `__tests__/` gets them run by Jest, with the project's Jest
  config, like every other test root (see [Test runners](../usage.md#test-runners)).
- Files in a `__mocks__/` folder below a source root are test support, like `__tests__/`: Jest and
  Vitest load manual mocks from there by name, so they are not reported as test helpers in
  production code and production code may not import them.
- A file named `*.e2e-spec.*` below a source root (the NestJS end-to-end convention, run by Jest
  with its own `testRegex`) is a test file like `*.test.*` and `*.spec.*`. Story files
  (`*.stories.*`, `*.story.*`) are not production sources for `no-production-to-test`, so a story
  may import mocks and test helpers.
- A workspace package that sits inside a test folder of the repository (`test/`, `tests/js/`,
  `__tests__/`, `e2e/`) and sets no `layout` is a test harness: its own folder is both its source
  and its test root, so every file in it is a test file and the production rules skip it.
- Generated files are not linted or type checked: a file named like generated code
  (`*.generated.*`, `*.gen.*`, `*_pb.*`, or under a `generated/` or `__generated__/` folder) with a
  generator marker (`@generated`, `DO NOT EDIT`, `auto-generated`) in its first five lines, and any
  file whose leading comments carry a known generator header (`Code generated by ... DO NOT EDIT.`,
  `THIS FILE IS AUTO-GENERATED - DO NOT EDIT`, the OpenAPI and protobuf headers). They are still
  run when they are tests. Known difference: ESLint and `tsc` report these files like any other.
- Files that are input or expected output of another tool are not linted: anything under a
  `fixtures/`, `__fixtures__/`, `__testfixtures__/`, `test-cases/` or `testdata/` folder, codemod
  cases (`*.actual.*`, `*.expected.*`, `<case>.test/actual.*` and `expected.*`) and bundled or
  minified scripts (`*.bundle.js`, `*.min.js`). The type check leaves out the JavaScript ones and
  keeps checking TypeScript fixtures. Known difference: ESLint and `tsc` know nothing of fixtures,
  so a project normally lists them in its own ignores.

## Fixes

Seventeen of nitpicker's own ESLint rules offer a rewrite. A `safe` rule has an ESLint fix that
`nitpicker --fix` applies. A `review` rule (`no-falsy-default`, `require-http-timeout`,
`require-test-process-timeout`, `no-raised-test-timeout`, `no-disabled-tls-verification`,
`no-shell-string-command`) changes behaviour on purpose, so it offers the rewrite as an ESLint
suggestion that only a run which selects the rule applies. A fixer gives up and leaves the finding when it
cannot prove the rewrite is safe. The list, with what each rewrite does, is under
[ESLint rule fixes](../usage.md#eslint-rule-fixes).
