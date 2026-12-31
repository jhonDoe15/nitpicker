# Inside tests

Part of the [TypeScript strict preset guide](../typescript-strict-preset.md).

These rules cover every file of the test layout area (`<testRoot>/**`, `*.test.*` and `*.spec.*`
next to sources, and `__tests__/`). They ban forms that make a suite slow or non-hermetic. Each one
came from nitpicker's own suite, where it cost CI minutes. "Per test" means code that runs in an
`it`/`test` callback or in `beforeEach`. That includes same-file functions those callbacks call, but
not functions imported from other modules.

The test rules follow the runner the project uses (Vitest, Jest, `node:test` or Mocha). It is
`tools.tests.runner` in `nitpicker.config.json` when set, else found in the head checkout from the
`test` script (or another `test*` script), a runner config file, or a dependency, in that order,
with Vitest as the default. The result is recorded in the head policy, so base and head are
linted alike. What changes with it:

- The upstream test-file rules come from `@vitest/eslint-plugin` for Vitest and from
  `eslint-plugin-jest` for the others, under the namespaces `vitest/`, `jest/`, `node-test/` and
  `mocha/`. The same checks are on for every runner (`expect-expect`, `no-focused-tests`,
  `no-identical-title`, `no-conditional-in-test`, `no-conditional-expect`, `no-standalone-expect`,
  `valid-title`, `valid-describe-callback` and the rest), so the strictness does not depend on the
  runner. Jest also gets the matcher rules (`valid-expect`, `no-mocks-import` and similar);
  `vitest/require-awaited-expect-poll` and `vitest/no-import-node-test` exist for Vitest only.
  `vitest/no-import-node-test` therefore never fires on a `node:test` project. The same guard for
  every runner is `no-restricted-imports` in test files: importing another runner's test functions
  (`vitest`, `@jest/globals`, `node:test` or `mocha`) fails, with a message that names the runner
  nitpicker uses, how to set `tools.tests.runner`, and the exception route for a file that needs
  the module for another reason.
- On `node:test`, `test`, `it`, `describe` and `suite` (and their `skip`, `todo`, `only` and
  `expectFailure` forms) return a promise that the runner itself waits for, so
  `@typescript-eslint/no-floating-promises` leaves them alone in test files; any other promise a
  test file drops is still reported. An unawaited `t.test()` subtest that is still running when its
  parent ends is cancelled and fails, so the runner reports it. Mocha's `describe` and `it` return no
  promise, so nothing changes there.
- An assertion for `expect-expect` is `expect`, `assert`, `expectTypeOf` or `assertType` on Vitest and
  Jest, `assert` (`assert.equal`, `t.assert.ok`) or `expect` on `node:test`, and `assert`, `expect`,
  `sinon.assert` or a `.should` chain on Mocha.
- The nitpicker test rules below recognise each runner's own APIs: `vi.mock`, `jest.mock` (and
  `doMock`, `unstable_mockModule`, `setMock`), `mock.module` from `node:test`, `mock-require`,
  `testdouble`, `quibble`, and the modules a `proxyquire` or `esmock` call replaces (the keys of
  its stubs object) for module mocks; `vi.useFakeTimers`, `jest.useFakeTimers`,
  `mock.timers.enable`, `sinon.useFakeTimers` (also on a sandbox) and `@sinonjs/fake-timers`
  `install` for fake clocks, with `clock.restore()` and `this.clock.restore()` turning a sinon
  clock off; and `vi.spyOn`, `jest.spyOn`, `mock.method` and sinon's `stub`, `spy` and `replace`
  for spies. Their messages name the call of the project's runner instead of `vi.*`, and so do the
  messages of the other test rules (`before` instead of `beforeAll` on `node:test` and Mocha, a
  `for...of` loop of `it` calls instead of `it.each`).
- `tsconfig.quality.json` and `tsconfig.stryker.json` list `vitest/globals` in `types` only for a
  Vitest project. A Jest project gets `jest` when `@types/jest` is installed, a Mocha project gets
  `mocha` when `@types/mocha` is installed, and `node:test` needs only `node`.

The `duplicates` check scans test files too, but between two test files it reports only a clone
that defines a named function (a copied helper: keep one in a non-test file such as
`test/support/` and import it). Repeated expected values and assertions between tests are left
alone.

The `duplicates` check also runs jscpd over a copy of the sources where every name, string, number and
comment is the same token, with at least 100 tokens and 5 lines, so a copy-pasted function whose
locals and literals were renamed fails too (`duplicate-clone`, identity starting `renamed:`), except when it is a
table of rows with the same columns and other contents.
Imports and re-exports, `interface`, `type` and `enum` declarations, literal-only objects and
arrays, field declarations and JSX markup (tags, attributes, text and plain `{name}` holders) are
left out of that copy, and so are generated files, so test tables, import lists and components that
only share markup structure are not clones, and neither is code that only repeats one or two
statements (constructor mappers, enum `switch` tables); handlers and conditions inside the markup count. The
message names the same route as for any clone: add either file of the pair to `exclude`. Between two test files it points at a helper or a table-driven test.

Every runnable test imports production code at runtime
(`nitpicker/test-must-use-production-runtime`), directly or through a relative test helper that
does, such as a `renderWithProviders` in `test/support/` that imports the app. The rule follows one
hop, and type-only imports do not count. Its message sends a shared helper to a file the runner does
not run as a test, named the runner's way: not `*.test.*` or `*.spec.*` (and not under `__tests__`
for Jest), not one of Node's default patterns (`*-test.*`, `test/`, ...) for `node:test`, outside
the spec for Mocha.
A module of the test's own package counts as production code wherever the source roots are, when
the import resolves to it (a relative path, a `baseUrl` or `paths` alias, the package's own name)
and it is not a test, test helper, fixture or generated file; the `test-runtime` analysis also
counts code of another workspace package.

- `nitpicker/no-git-repository-per-test`: no `git init` or `git clone` per test. This covers direct
  `child_process`/`execa` calls and same-file wrappers such as `git(root, ['init'])` or
  `run('git', ['init'])`. Build a template repository once in `beforeAll` (`before` on `node:test`
  and Mocha) and `cpSync` it per test.
- `nitpicker/no-shared-temp-path-in-tests`: a test-area file does not write, delete or hand to a
  child process a temp path that every test builds the same way: a fixed name under `os.tmpdir()` or
  `/tmp`, or one whose only varying part is `process.pid` (with literals and constants around it, and
  helper parameters only next to `process.pid`). Concurrent tests and test files on other workers, and worker threads that
  share one process id, then write the same file, and one test deletes or overwrites the other's.
  The rule follows the path through `const` variables, array and object arguments and same-file
  helpers that return it, to the `fs` writes and removals and the `child_process`/`execa` calls. A
  `mkdtemp` prefix is fine, and so is a name with a random part or a counter. Create a directory per
  test with `fs.mkdtemp(path.join(os.tmpdir(), "prefix-"))` and write inside it.
- `nitpicker/hermetic-git-in-tests`: every git process a test-area file starts passes an `env`
  object, written in that file, that sets `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_NOSYSTEM`. Same-file
  `const` objects and spreads count. An imported env object does not, because the rule cannot see
  it. Keep the git helper in one fixture file so the env is written once. The autofix also
  unsets the inherited `GIT_` variables after a `...process.env` spread, when it adds `env`, and for
  `execa`, which merges `process.env` in by itself, so a git hook's `GIT_DIR` does not redirect the
  test's git commands. It offers no fix when a `GIT_` key or another spread stands before
  `...process.env`, and it does not see an inherited environment under another name.
- `nitpicker/no-node-process-per-test`: no Node process per test. That covers `process.execPath`,
  `node`, `npx`/`npm`/`pnpm`/`yarn`/`bunx`/`tsx`/`ts-node`, a `node_modules/.bin` path, and `fork`.
  Import the function instead. Start the application as a process only through the `AppProcess`
  harness in `<testRoot>/fixtures/app-process.ts`, the subprocess bridge that the `test-runtime`
  analyzer recognizes. Spawning once in `beforeAll` is allowed.
- `nitpicker/no-server-or-worker-per-test`: no `createServer`/`createSecureServer`/`new Server`
  from `node:http`, `https`, `http2`, `net` or `tls`, and no `new Worker` from
  `node:worker_threads`, per test. Start them once in `beforeAll` (`before` on `node:test` and
  Mocha) and reset state between tests, or
  test the logic against an in-memory implementation.
- `nitpicker/no-fixed-sleep-synchronization` (existing, extended): besides `await sleep()` and
  `await new Promise((resolve) => setTimeout(resolve, n))`, it also flags
  `setTimeout(() => resolve(), n)`, `await setTimeout(n)` from `node:timers/promises` and
  `scheduler.wait(n)`, and a call named `sleep`, `delay` or `pause` (also as the start of the name,
  `sleepMs` or `delaySeconds`) with one positive number, alone, or (not `pause`) on an imported object or on `Bun`. A timer the test
  joins in `Promise.all`, keeps and awaits, or returns is a sleep too, and so is a `setTimeout` whose
  callback asserts while the test waits for `done`, or is `done` itself (a timer that calls `done`
  with an error is a limit). A helper of the file that returns the timer is
  reported once, at its timer, when a test waits for it. A sleep in a function handed to other code
  (an argument, an object property, an array element, a returned function, a local function passed by
  name, a class member or a generator) plays slow work and is silent, unless an assertion follows it
  in that function and the function is no `vi.fn` or mock; callbacks of the runner and of `act`
  still count as the test. The forms without `await new Promise` or `await sleep()` are silent in a
  file that uses fake timers that replace `setTimeout`. An awaited sleep in a polling loop (`while`,
  `do`, or a `for` that tests more than its counter or leaves early) is silent too. Wait on a condition with `vi.waitFor` or `expect.poll` (a Jest project is
  pointed at Testing Library's `waitFor` or `jest.advanceTimersByTimeAsync`, a `node:test` project
  at an awaited event or `mock.timers.tick`, a Mocha project at a fake clock). It also flags waits
  on wall-clock time. A timeout-based negative assertion, `expect(waitFor(...)).rejects`,
  `expect(vi.waitFor(...)).rejects` or `expect(screen.findByRole(...)).rejects` (a `findBy*` or
  `findAllBy*` call on `screen`, on a `within(...)` result or on a render result, or a bare
  `waitFor`; awaited or not, also through a `const`; a data-layer `repo.findByEmail(...)` is not),
  passes only after the full wait times out, so it is slow and depends on the delay: advance fake
  timers past the delay (`vi.advanceTimersByTime`, `jest.advanceTimersByTime`, `mock.timers.tick`)
  and assert absence at once
  (`expect(screen.queryByRole('tooltip')).toBeNull()`). Playwright `<anything>.waitForTimeout(n)`
  and Cypress `cy.wait(500)` (a number literal, or a `const` bound to a number; `cy.wait('@alias')`
  is fine, and so is `cy.wait(0)`) are flagged too: wait on a condition (`await expect(locator).toBeVisible()`,
  `cy.wait('@request')`). The rule covers every test-area file: the test roots (e2e folders under
  them included), `*.test.*`/`*.spec.*` next to sources, and `__tests__` directories (their
  fixtures are skipped). A wait that cannot be avoided gets an exception for the rule.
- Browser tests: in a file that imports `@playwright/test` (or another `playwright` module), a read
  that checks the page once is reported (`playwright/prefer-web-first-assertions`:
  `expect(await locator.textContent()).toBe('42')` fails when the page is still updating; use
  `await expect(locator).toHaveText('42')`, which retries), and so are `waitForLoadState('networkidle')`
  (`playwright/no-networkidle`), element handles from `page.$`/`page.$$` (`playwright/no-element-handle`,
  use a locator), an action or retrying assertion without `await` (`playwright/missing-playwright-await`)
  and `page.pause()` (`playwright/no-page-pause`). In a Cypress spec (one that uses `cy`), keeping a
  command's result in a variable (`cypress/no-assigning-return-values`; use `.then` or an alias), an
  `async` test or hook (`cypress/no-async-tests`) and `cy.pause()` (`cypress/no-pause`) are reported.
  The messages name the allowed form.
- `nitpicker/no-raised-test-timeout`: no test, suite or hook timeout above 10 000 ms. That is the
  test timeout nitpicker runs a project's tests with (`languages/typescript/preset/defaults/vitest.quality.config.ts`, which
  Stryker also uses, and the timeout it passes to Vitest, Jest, `node:test` and Mocha; a test keeps them in step; the
  coverage run adds the larger slow-test budget to it, see [Slow tests](slow-tests.md)).
  The rule covers the third argument of `it`/`test`, `{ timeout }` options, hook timeouts
  (`beforeAll`, `beforeEach`, `afterAll`, `afterEach`, and `before`/`after`), `vi.setConfig`,
  `jest.setTimeout`, and Mocha's `this.timeout(n)` and chained `.timeout(n)`. A timeout that is not a constant written in the file is also reported. There is
  no e2e exemption; a genuinely long suite needs an exception in the config file.
  A hook name that the file declares or imports from a module that is not a test runner counts
  only when it is given a function.
- `nitpicker/no-test-retry`: no retry in test code, so a flaky test cannot pass on a later attempt.
  It reports a `retry`/`retries` option on `it`/`test`/`describe`/`suite` (any argument position,
  so Vitest, Cypress and Playwright), `vi.setConfig({ retry })`, `jest.retryTimes(n)`, Mocha
  `this.retries(n)` and Playwright `test.describe.configure({ retries })`. Aliased imports, `const`
  options, spreads of them and `as`/`satisfies` wrappers are followed; `0`, `false`, `null` and
  `undefined` are allowed. Options from an import or a call result, `const { retryTimes } = jest`
  and `test.extend` results are not followed. It checks Cypress and Playwright files under a test
  root too. Config-level retries (Vitest `test.retry`, Mocha `retries`) are pinned to 0 by
  nitpicker's runs and are not this rule's job.
- `nitpicker/no-copied-constant`: a test literal must not copy the value of a production constant
  the test can import. It reports a string or number literal in a test-area file that equals an
  `UPPER_SNAKE` constant with one literal value (`export const MAX_ITEMS = 50`, a public
  `static readonly` member of an exported class such as `Paging.PAGE_LIMIT` (any public `static`
  member in a JavaScript file; namespaces are not read, the preset rejects them), also through
  `export { NAME }`, `export { NAME } from` and `export * from`) of a project module the file
  loads with an `import` declaration, `import x = require()`, `require()`, `import()` or the
  test runner's `requireActual`/`importActual` with a fixed module path (a path built with `${...}`
  is not followed; names destructured from the loaded module count as its names). When the
  constant changes, such a test keeps checking the old value, or a boundary test stops testing the
  boundary: use the name (`MAX_LENGTH + 1`). Not reported: integers from -10 to 10,
  strings shorter than 3 characters, a literal whose statement names the constant
  (`expect(MAX_ITEMS).toBe(50)` pins a value that is a contract, which is the allowed form), test
  names, property keys, types, module paths, and constants of the files the layout counts as tests,
  test helpers, fixtures or generated code (the test roots, `*.test.*`/`*.spec.*`, `__tests__/`,
  `test-support/`, `fixtures/`).
- `nitpicker/require-test-process-timeout`: synchronous `spawnSync`, `execSync` and `execFileSync`
  calls from `node:child_process` or `child_process` in test-area files need a positive subprocess
  timeout, for example `spawnSync(program, args, { timeout: 10_000 })`. A runner's timeout cannot
  interrupt a synchronous call that blocks Node's event loop. Named import aliases, namespace and
  default imports, CommonJS bindings, local constant options and object spreads count. A missing,
  zero or negative timeout is reported; a timeout or options supplied dynamically is left to the
  caller's contract. The rule sets no maximum: the process budget depends on the operation.
  It covers integration tests and test helpers as well as unit tests, including `test-support/`
  folders under the source roots, and works in the TypeScript,
  JavaScript and React presets. If a process must wait without a deadline, add a reviewed exception
  for the rule in `nitpicker.config.json`. A child that ignores its termination signal can still
  outlive Node's subprocess timeout; this rule checks the configured deadline, not OS containment.
- `nitpicker/no-first-test-charged-setup`: no lazily memoized shared setup that tests reach. It
  reports a call whose value is stored in a module-level `let`/`var` only while that variable is
  empty (`x ??= expensive()`, `x ||= call()`, `x = x ?? call()`, `if (!x) x = call()`,
  `if (x === undefined) { x = call() }`, or `if (x) return x; x = call()`), when an `it`/`test`
  body or `beforeEach` runs it, directly or through same-file helpers. The first test to run pays
  for the setup, reports show that test as slow, and test order matters. Compute it in
  `beforeAll`. Constants, `new` expressions and calls on `path`, `Math`, `Object`, `JSON` and
  similar built-ins are not reported. A deliberate memo needs an exception in the config file.
- `nitpicker/no-unused-dom-environment` (not strict: a finding counts only when new in the diff): a
  runnable test file (`*.test.*`, `*.spec.*`) that runs in `jsdom` or `happy-dom` must use the DOM.
  Keep `node` as the project's environment and put `/** @vitest-environment jsdom */` (`@jest-environment`
  under Jest) only on the files that render. It reports once per file, on the directive when the file has one.
  `node:test` and Mocha run in Node with no DOM environment, so the rule has nothing to report there.
  - Environment: the file's own `@vitest-environment` or `@jest-environment` directive (found in
    the file text, as Vitest and Jest find it), else the project's. For Jest, nitpicker runs the
    project's own `jest --showConfig` once per snapshot, so a `jest.config.*` in any supported
    format, a preset and the `package.json` `jest` key are all resolved by Jest itself, and reads
    `testEnvironment` (`node`, `jsdom`, `jest-environment-jsdom`, `happy-dom`), `setupFiles`,
    `setupFilesAfterEnv` and `moduleNameMapper`; several `projects` become scopes by their
    `testMatch`. For Vitest, nitpicker loads the project's
    `vitest.config.*` or `vite.config.*` once per snapshot in a short-lived child process, with the
    project's own `vite`, and reads `test.environment` (default `node`), inline `test.projects`
    (`include`, `exclude`, `root`/`dir`, `environment`, `extends: true`) and the `resolve.alias` /
    `test.alias` entries. A file in several projects counts as DOM if any of them is. When the
    config cannot be read, sets `test.browser.enabled`, `test.environmentMatchGlobs` or
    `test.workspace`, or a project is named by path, those files have no known default and only
    directives are checked. An unreadable config is also reported as one report-only finding on
    the config file.
  - Uses the DOM, so nothing is reported: the file, or any project module it reaches through
    imports, re-exports, `require`, dynamic `import()`, `vi.mock`/`vi.importActual`/`vi.doMock`
    (and `jest.mock`/`jest.requireActual`/`jest.unstable_mockModule`, `mock.module`),
    `tsconfig`/`jsconfig` `paths`, Vite aliases, workspace packages linked into `node_modules` and
    barrels: imports a DOM testing package (`@testing-library/*`, `@*/testing-library`,
    `react-dom`, `enzyme`, `@vue/test-utils`, `@storybook/test`, `jest-axe` and similar) or a
    Storybook `composeStories`; imports a `.tsx`, `.jsx`, `.vue` or `.svelte` module; or reads a
    browser-only global (names from the `globals` package's `browser` set that Node does not have;
    `navigator` only beyond `userAgent`, `language(s)`, `platform` and `hardwareConcurrency`), or
    stubs one by name: `vi.stubGlobal('document', ...)`, or `jest.replaceProperty`, `jest.spyOn`,
    `vi.spyOn`, `Object.defineProperty`, `Reflect.defineProperty` and `Reflect.set` on `globalThis`, `global`,
    `self` or `window` with a DOM global as the key. A stub whose name is computed is not read, so
    the file is not reported.
    Type-only imports and type annotations do not count, nor do `react-test-renderer`,
    `react-dom/server` or `jsdom` imported as a library. When the imports reach deeper than 8
    modules or more than 200 files, or a reached module loads a computed path (`import(name)`,
    `require(name)`), the file is not reported.
  - Setup files: when the project's environment is DOM and one of its `test.setupFiles` (or a
    project module it imports) reads a browser-only global, every file in that project counts as
    using the DOM. A setup file that imports a DOM testing package such as
    `@testing-library/jest-dom` counts too, and so does a setup entry that is a package name
    rather than a path (`@testing-library/jest-dom/vitest`, `jest-canvas-mock`), which the rule
    cannot read.
  - Not seen: DOM use that only shows at run time, or behind a module nitpicker cannot resolve.
    Adding `@vitest-environment jsdom` to such a file does not clear the finding; the only way out
    is an exception for the rule in the config file.
- `nitpicker/no-uninjectable-delay` (production code, not tests): `setTimeout`/`setInterval`
  (global, `globalThis`, or from `node:timers`/`node:timers/promises`) whose delay is a module-level
  `const` of 500 ms or more, inside an exported top-level function that has no parameter which
  could carry the delay. A destructured, defaulted or rest parameter, or one named like
  `options`/`config`/`delayMs`/`timeoutMs`, counts as able to carry it. Inline numbers, delays set
  inside a non-exported helper and class methods are not reported. Tests cannot shorten such a
  delay without fake timers, so accept it as an option with the constant as its default.
- `nitpicker/test-tsconfig-pins-lib-and-types`: a tsconfig object a test serializes with
  `JSON.stringify` must set `compilerOptions.types` and `compilerOptions.lib` (or `noLib`), so a
  fixture `tsc` run does not load every `@types` package and the full default lib. If
  `compilerOptions` spreads an object the rule cannot resolve, it is not checked.
- `nitpicker/no-process-globals-outside-main-guard`: test helper and fixture scripts (test-area
  files that are not `*.test.*`/`*.spec.*`) use `process.argv`, `process.exit` and
  `process.exitCode` only inside a main guard: an `if` whose condition uses `import.meta` (such as
  `import.meta.main`) or `require.main`. Export a function that takes the arguments and returns the
  exit code, so tests can import it instead of spawning it.
- `nitpicker/no-partial-output-assertion` (not strict: a finding counts only when new in the diff, not
  on every touched line): no positive `expect(x).toContain('text')`, ``toContain(`template`)`` or
  `toContainEqual(...)`, also through `.resolves`/`.rejects` and `expect.soft`. A fragment passes
  even when the rest of the output is wrong. Assert the whole output with `toEqual` or `toBe`. A
  negated assertion (`.not.toContain`) is allowed, and so is `toContain` with a non-text argument.
  Membership in a list is allowed too: `toContain` with text on an array literal, on a call that builds
  an array (`map`, `filter`, `flatMap`, `sort`, `toSorted`, `reverse`, `toReversed`, `Array.from`,
  `Array.of`, `Object.keys`, `values`, `entries`) or on a name declared with an array type, and the same
  in the Chai `include` and `assert.ok(list.includes('x'))` forms. A chain that starts from `split` is still
  reported: the lines of a text are still the text. A name, member or call also counts as a
  list when a type, a value or a function of this file or of another project file shows it: an alias or
  interface with an array type, a variable that starts as an array, or a function that declares or returns one.
  The list may be a member of an object or an item of another list, at any depth (`report.rows[0].ids`,
  `const { ids } = reportOf(x)`), through interfaces with what they extend, joined types, `Record`, `Partial`,
  `Pick`, `Omit` and the like. Named, default and namespace imports, re-exports and `export *` are followed;
  `export * as name` is not.
  Still reported, so declare the type: a member that a function makes from the pieces of a `split`, a `let` that
  starts without a value and a type, in a JavaScript file also a variable that is set again, a property of an object
  literal with a spread or a computed key, and a value whose type comes from an installed package.
  The same holds for `toMatchObject` and for `toEqual`/`toStrictEqual` given `expect.objectContaining`,
  `expect.stringContaining` or `expect.arrayContaining`, even nested inside an object or array
  literal: pass the whole expected value, using `expect.any(Type)` for a field that varies. Asymmetric
  matchers inside `toHaveBeenCalledWith` are not reported. Under every runner the rule also sees the
  `assert` and Chai forms of the same checks: a text fragment through `assert.ok(text.includes('x'))`
  (also `assert(...)`, `t.assert.ok(...)` and Chai's `assert.isTrue(...)`), Chai's
  `expect(x).to.include('x')`, `contain`, `have.string`, `deep.include`, `assert.include` and
  `assert.deepInclude`, and a partial match through `assert.partialDeepStrictEqual`, Chai's
  `include` with an object literal, `include.members`, `containSubset`, `assert.includeMembers` and
  `assert.containSubset`. Negated forms are allowed. Its messages name the runner's own whole-value
  assertion (`assert.deepStrictEqual` under `node:test`, `expect(...).to.deep.equal` or
  `assert.deepStrictEqual` under Mocha). Output too large or unordered to pin needs an exception in
  the config file.
- `no-restricted-syntax` bans the same constructs as in production code, with the same messages:
  `for(;;)`, `for...in`, `while` and `do...while` (use `for...of`, or `it.each` for one test per
  case; on `node:test` and Mocha, which have no `it.each`,
  `for (const testCase of cases) { it(testCase.name, () => { ... }); }`), `forEach`, `as` (except `as const`) and
  `<Type>value`; `.then()`/`.catch()`/`.finally()` chains are `nitpicker/no-promise-chain`. `any`
  and non-null `!` are already reported in test files by
  typescript-eslint's `no-explicit-any` and `no-non-null-assertion`. Like the other bans, these are
  strict rules: a finding on a line a change edits, or in a new test file, fails the run. An exception for
  `no-restricted-syntax` lifts all the syntax bans for those paths.
- Weak assertions pass whatever the code returns, so `vitest/no-restricted-matchers`
  (`jest/no-restricted-matchers` under Jest) bans `toBeDefined`, `toBeTruthy`, `toBeFalsy`,
  `not.toBeNull` and `not.toBeUndefined` (also after `.resolves`/`.rejects`): assert the value with
  `toBe` or `toEqual`. `vitest/prefer-called-with` rejects a bare `toHaveBeenCalled()` (pass the
  arguments), `vitest/require-to-throw-message` rejects `toThrow()` without a message or class (both
  `jest/` under Jest), and `no-restricted-syntax` rejects a literal subject (`expect(true)`).
  `nitpicker/no-unpinned-assertion` does the same for `node:assert`, Chai and Sinon, under every
  runner: `assert.ok(value)` or `assert(value)` on a variable or property (a comparison or a call is
  allowed), `assert.isOk`, `assert.exists`, `assert.isDefined`, `assert.isNotNull`, Chai's `.ok`,
  `.exist`, `.not.null` and `.not.undefined`, `assert.throws(run)`/`assert.rejects(promise)` and
  `expect(run).to.throw()` without the expected error, chai-as-promised's bare `.rejected`, and a
  bare `sinon.assert.called(spy)` or sinon-chai `.called` (use `calledWith`). It follows the
  assert function under any name: `import { ok } from 'node:assert'`, a renamed default import,
  `assert.strict.ok`, `require('node:assert')` and Chai's `assert`; `assert.ok(value!)`,
  `assert.ok(value?.x)` and `assert.ok(!!value)` are the same unpinned check. A literal as the
  value under test (`assert(true)`, `assert.strictEqual(1, 1)`) can never fail and is reported too.
  The negated failure checks Chai offers (`.not.throw()`, `.not.be.rejected`) are allowed. The
  `should` style is not checked. `nitpicker/no-partial-output-assertion` also rejects `toMatch` with a string or a
  pattern that is not anchored `^...$` on every top-level alternative, or that has the `m` flag (`assert.match` and Chai's `match` with an unanchored
  pattern too); an anchored pattern pins the whole value.
- `nitpicker/no-weak-assertion` (not strict) rejects the other spellings of a weak check, in test
  files of the TypeScript and JavaScript presets alike:
  - presence: `.not.toBe`, `.not.toEqual` or `.not.toStrictEqual` given `null` or `undefined` (also
    after `.resolves`/`.rejects`), and node:assert `assert.notEqual(x, null)`,
    `assert.notStrictEqual(x, undefined)`, `assert(x != null)` and `assert.ok(x !== undefined)`;
  - non-empty only: `expect(x.length)` or `expect(x.size)` with `toBeGreaterThan(0)`,
    `toBeGreaterThanOrEqual(1)` or `.not.toBe(0)`/`.not.toEqual(0)`/`.not.toStrictEqual(0)`,
    `.not.toHaveLength(0)`, `.not.toEqual([])`, `.not.toEqual('')`, `expect(x.length > 0).toBe(true)`,
    and `assert.ok(x.length > 0)`, `assert(x.size >= 1)`, `assert.ok(x.length)`,
    `assert.notEqual(x.length, 0)`; `expect(spy.mock.calls.length).toBeGreaterThan(0)` is one of them;
  - wildcard-only calls: `toHaveBeenCalledWith`, `toHaveBeenLastCalledWith`,
    `toHaveBeenNthCalledWith` (after the index), `toHaveBeenCalledExactlyOnceWith` and their
    aliases, when every argument is `expect.anything()` or `expect.any(Type)`.
    Assert the exact value, contents or length (`expect(rows).toEqual([...])`,
    `expect(rows).toHaveLength(3)`, `assert.deepStrictEqual(...)`) and the call's arguments
    (`expect(spy).toHaveBeenCalledWith(orderId)`). `assert` is matched by name, with no import
    tracking. `assert(x != null)` and `assert.ok(x !== undefined)` narrow the type in TypeScript, so
    they are allowed when the same expression (`x`, `order.id`) appears later in the same
    function; `assert.notEqual(x, null)` and `assert.notStrictEqual(x, undefined)` do not narrow and
    are always reported. A negated call check (`.not.toHaveBeenCalledWith`) and a call that pins at least one
    argument are allowed. The matchers `toBeDefined`, `toBeTruthy`, `toBeFalsy`, `not.toBeNull` and
    `not.toBeUndefined` stay with `vitest/no-restricted-matchers`, and `assert.ok(x)` on a value
    that is not a `.length` or `.size` is not reported.
- `nitpicker/no-shared-test-state`: no `let` with a value at module level or directly in a `describe`
  callback. Keep the state in the test, or declare it without a value and set it in `beforeEach`. A `const` array, object, `Map` or `Set` declared there is reported too when one test changes it
  (a mutating method, a property or element write, `delete`, also through a function of the file)
  and another test reads it, unless a `beforeEach` or `afterEach` empties or writes it, or the tests empty it themselves, first or
  in a `finally`. A memo cache that a helper fills (it looks the key up and returns what it finds) is
  not reported.
- `nitpicker/no-copy-pasted-tests`: three `it`/`test` calls in one block whose callbacks are the same
  once literals are ignored are reported from the third on. Write one `it.each` table (on
  `node:test` and Mocha, one `for...of` over the cases with an `it` per case).
- `nitpicker/fake-timers-require-restore`: a file that calls `vi.useFakeTimers()` needs
  `vi.useRealTimers()` in `afterEach`/`afterAll` (`afterEach(vi.useRealTimers)` counts), in an
  `onTestFinished` callback or in a `finally`. Otherwise the fake clock leaks into the next tests,
  which then time out. The same holds under the other runners: `jest.useFakeTimers()` needs
  `jest.useRealTimers()`; `mock.timers.enable()` from `node:test` needs `mock.timers.reset()` or
  `mock.reset()` (an `after`/`afterEach` hook counts; a clock enabled on the test context,
  `t.mock.timers.enable()`, resets when the test ends and is not reported, while the module's own
  tracker reached as `test.mock` or through a namespace import is); a Sinon clock from
  `sinon.useFakeTimers()` needs `clock.restore()` or `sinon.restore()`, and one from
  `@sinonjs/fake-timers` `install()` needs `clock.uninstall()`. A restore in the `afterEach` or
  `afterAll` method of a Mocha root hook plugin (`export const mochaHooks = { ... }`) counts. With `@testing-library/user-event`,
  create the user with `userEvent.setup({ advanceTimers: vi.advanceTimersByTime })` (the
  message names the runner's own call). In a `*.test.*`/`*.spec.*` file the
  rule does the same for `vi.stubGlobal` (restore with `vi.unstubAllGlobals()`) and `vi.stubEnv`
  (`vi.unstubAllEnvs()`); a setup file may stub a global for every test, as jsdom setups do. A
  project whose Vitest config sets `unstubGlobals: true` or `unstubEnvs: true` restores that kind of
  stub itself, so it is not checked there: the flag is read as a literal from the root config, from
  an inline `test.projects` entry (for the files under its `root`) and from the config of a path or
  glob `test.projects` entry (for the files under that package).
  The rule also reports a direct write in a function of a test file that the file never puts back:
  an assignment to `process.env.X`, `process.env[name]` or `process.env`, `delete process.env.X`,
  `Object.assign(process.env, ...)`, `Reflect.set`/`Reflect.deleteProperty` on `process.env`, and an
  override of a member of `globalThis`, `global`, `window`, `self`, `Date`, `Math`, `Intl` or
  `console` (`Date.now = ...`, `globalThis.fetch = ...`, also through `Object.defineProperty` or
  `Reflect.set` with a literal name). A write of the same target (any `process.env` write for the
  environment) in `afterEach`, `afterAll`, `onTestFinished` or a `finally`, or in a function that
  one of those calls, restores it. Top-level code and the callbacks of a top-level `beforeAll`,
  `beforeEach`, `vi.hoisted`, `vi.mock` or `vi.doMock` are not checked: they set the same state for
  every test in the file.
  The same holds for other state a test leaves behind for the next one: `localStorage` and
  `sessionStorage` writes (`setItem`, `removeItem`, `clear`; cleared in `afterEach` or `beforeEach`,
  or asserted empty with `expect(sessionStorage.length).toBe(0)` or a `getItem(...)` checked to be
  `null` in the same test), `document.cookie = ...` and `process.chdir(...)`, and an override of a
  member of `navigator`. A write that puts back a value saved in the same function
  (`const old = process.env.MODE; ... process.env.MODE = old;`) restores it too, and so does a later
  `clear`/`removeItem` in the same function, a second `process.chdir`, cookie write or `navigator`
  override there, and a clear in a helper that a hook calls or is given (`afterEach(resetStorage)`).
  Storage, `document`, `navigator` or `process.chdir` replaced with `vi.stubGlobal` or `vi.spyOn`
  are not checked. Code that runs in
  the browser page (the callbacks of Playwright's `page.evaluate`, `addInitScript` and the like, also when
  passed by name, and WebdriverIO's `browser.execute`) is
  not checked, and in a Cypress spec (one that uses `cy`) storage and cookies are not checked,
  since Cypress clears them before each test.
  The allowed forms are `vi.stubEnv`, `vi.stubGlobal`, `vi.spyOn` and fake timers, restored as above.
- `nitpicker/no-undefined-orm-filter`: a `client.model.deleteMany` or `updateMany` written in an
  `after`, `afterAll` or `afterEach` callback, whose `where` reads a `let` or `var` that is declared
  without a value (or as `undefined`) and assigned only in setup hooks or tests. Teardown runs even
  when that step fails; the client then drops the `undefined` condition and the write matches rows it
  should leave. Reported for the name itself, `name?.id`, nested relation and operator filters and a
  `const where = {...}`. Silent when the write sits in a condition on the name, or the teardown uses
  the name earlier for anything but another bulk filter (a check, an assertion, a `delete` by it), and
  for array elements such as `{ in: [id] }` (the client rejects `undefined` there) and `name.id`
  (reading it throws). Also silent for a teardown in a `describe` when the file's, or an outer
  `describe`'s, `before` or `beforeAll` assigns the name outside a `try`: if it fails, Vitest and Mocha
  skip the nested hooks (Jest runs them, a case this gives up). `node:test` runs them after a
  file-level `before`, so a file that imports it is still reported there. Not checked: a teardown passed by name (`afterAll(cleanup)`), a client model
  held in a variable, and writes outside teardown.
- `nitpicker/no-uncleared-shared-mock`: a mock created once for several tests (at module level, in a
  `describe` callback, in `vi.hoisted`, or the exports of a module mocked with `vi.mock`/`jest.mock`)
  keeps its calls from one test to the next. When a test then checks how often or in which order it
  was called (`toHaveBeenCalledTimes`, `toHaveBeenCalledOnce`, `toHaveBeenNthCalledWith`,
  `not.toHaveBeenCalled` and their aliases, or `mock.calls`, `mock.results` and `node:test`'s
  `mock.callCount()`), the result depends on the tests that ran before it. The last call is the
  test's own, so `toHaveBeenLastCalledWith` is not counted. The rule reports such a mock when two or
  more tests use it (an `it.each` with two or more rows counts as two; a use in
  `beforeEach`/`beforeAll` or in a top-level helper counts for the tests that run it). Clear it in
  `beforeEach` (`send.mockClear()`, `mockReset`, `mockRestore`, `vi.clearAllMocks()` or
  `vi.resetAllMocks()`, also passed as `beforeEach(vi.clearAllMocks)`, `send.mock.resetCalls()` under
  `node:test`), give it a new `vi.fn()` in `beforeEach`, or create it inside the test. A clear in a
  hook or helper whose target the rule cannot name (a loop over mocks) counts as clearing every
  mock. The rule is off for the folders whose runner clears mocks itself: a Vitest or Jest config
  (or the `jest` key of `package.json`) that sets `clearMocks`, `resetMocks` or `mockReset`
  (to anything but `false`), a setup file or module the config imports or names
  by path (followed three levels deep) that clears mocks (a path under a key or variable that names
  sources, such as `alias`, `dir`, `root`, `include`, `exclude`, `coverage` or `moduleNameMapper`,
  is not followed, and in an imported `package.json` only the paths under its `jest` key are; comments
  do not count), `react-scripts` (and CRACO or `react-app-rewired`), which
  reset mocks by default, and a config that builds on a shared config, a preset or a project alias
  (`@/`, `~/`, `#`) that cannot be read, since that one may clear them.
  What a runner does by itself depends on its version, which the rule reads from the installed package,
  the lockfile or `package.json`. Vitest 5 clears every mock before each test, so a Vitest mock is
  reported only below 5 (a Vitest 5 config with `clearMocks: false` is missed), and not when the version
  is unknown. `restoreAllMocks()` and the `restoreMocks` setting clear the calls only below Vitest 4.
  From Vitest 4 and in every Jest version a mock keeps them, also one made with `spyOn`; so does a mock
  after `mock.reset()` or `mock.restoreAll()` of `node:test`.
- `nitpicker/no-worker-state-in-concurrent-tests`: concurrent tests (`it.concurrent`,
  `describe.concurrent`, `{ concurrent: true }`, or every test when the root Vitest config, or a
  project with its own `root`, sets `test.sequence.concurrent: true`) run interleaved in one worker,
  so state that belongs to the worker is shared between them while they await. When two or more
  concurrent tests of the same suite run side by side (skipped and `todo` tests do not count), the
  rule reports fake timers (`useFakeTimers`, `setSystemTime`), `spyOn` on a global or on an object
  declared outside the test, `stubGlobal`, `stubEnv`, `process.chdir`, writes to `process.env` and
  setting the implementation of a mock declared outside the test, in such a test or in a
  `beforeEach`/`afterEach` hook those tests run. `describe.sequential`, `{ sequential: true }` and
  `{ concurrent: false }` opt a block or test out, and a project that sets
  `sequence.concurrent: false` anywhere turns the config flag off. Run the tests that change such
  state in sequence, or keep the state inside the test.
- `nitpicker/no-moving-image-in-tests`: a container of `testcontainers` or `@testcontainers/*` is not
  started from a published image (an official one such as `postgres`, or a well known vendor one such as
  `confluentinc/cp-kafka`) with no tag or ending in `:latest`: the registry decides which version runs.
  The name is a string given to `new ...Container(image)` or to `super(image)` in a subclass, directly or
  through a `const` of the file. Any other tag, a digest, any other image name (the project may build it
  itself), a name built at run time and a constant of another file are fine, and so is a file that mocks
  `testcontainers`. Containers started outside test and setup files are not checked.
- `nitpicker/no-unhandled-request-passthrough`: a `setupServer()` server of `msw/node`, created in the
  file or imported from a project module, does not `listen()` in test or setup code without
  `onUnhandledRequest`, or with `'warn'` or `'bypass'`: a request no handler matches goes to the real
  network, and the test passes or fails with that service. `'error'`, a function, options built
  elsewhere, a server or setup that listens for `request:unhandled` or handles `http.all('*')`, and a
  file that imports `supertest` (its own requests would fail) pass.
- `nitpicker/no-inherited-git-environment`: in test code (a `test`, `tests`, `test-support`, `testing`,
  `__tests__` or `e2e` folder, or a `.test.`, `.spec.` or `.e2e.` file), `git` does not change a repository in another
  folder (`cwd`, `-C`, `cd` or `git init <path>`) with the caller's environment. Under a git hook `GIT_DIR` and
  `GIT_INDEX_FILE` are set, and git then ignores the folder and writes to the real repository: a fixture's `git init`,
  `git config` and `git commit` land there. Reported for `spawn`, `exec`, `execFile` and execa calls whose subcommand
  writes, and for a subcommand held in a variable where the file makes a temporary folder. Passing: reading commands,
  dry runs, `clone` and `git init --bare <path>` (it ignores an inherited `GIT_DIR`), options the file does not spell
  out, and a Node `env` that does not spread `process.env` (execa adds it unless `extendEnv: false`). Each call is
  judged by its own `env`: it passes when the object, a constant or function of the file behind it, or a later
  `delete env.GIT_DIR` removes or sets git's variables, and when the command itself does (`env -u GIT_DIR git init`).
  Another call of the file that passes a plain environment is still reported. The whole file passes only when it
  cleans its own process: it removes or sets git's variables on `process.env`, stubs them with `stubEnv`, or calls a
  function such as `scrubGitEnvironment()` as a statement. Not seen: tagged templates
  (``$`git init` ``), a command line built with `+`, and a scrub in a separate setup file (pass the cleaned `env` at
  the call, or switch the rule off for those tests).
- `nitpicker/no-fixed-port-in-tests`: a test, hook or `describe` body does not start a server on a fixed
  port: `listen(<port>)` or `listen({ port: <port> })` on any server, and `new WebSocketServer({ port })`
  (`WebSocket.Server` too), with a port from 1 to 65535 written in the file (a literal or a same-file
  constant). The port is taken whenever parallel test workers, a second run of the suite, a running
  app or a socket of the previous test still closing hold it, and the test fails. Port 0, a port from
  a parameter, a free-port helper or the environment are fine. Not reported: a `listen` the test
  expects to fail (inside `expect(...)`, or a `try` block that calls `fail`, `assert.fail`,
  `t.fail` or `expect.fail`), a test or suite whose title is about a taken port (`EADDRINUSE`, or
  `port` with `in use`, `not available`, `occupied`, `taken` or `busy`), a test that doubles `listen`
  (a local named `listen`, `spyOnListen`, `listenStub` and the like, or a `'listen'` string such as
  `vi.spyOn(server, 'listen')`), and code outside tests, hooks and suites. Listen on port 0 and read
  the port the server got (`server.address().port`).
- `nitpicker/no-listing-order-in-assertions`: a directory listing or glob result is not compared in
  order with a list of two or more items. `readdir`/`readdirSync` (`fs`, `fs/promises`, `fs.promises`,
  `fs-extra`, `graceful-fs`), `glob`/`globSync` from `glob` (v9 and later, which do not sort),
  `fast-glob`, `globby` and `tinyglobby` return entries in the order the file system gives, which
  differs between file systems and machines. The rule reports `toEqual`/`toStrictEqual` and
  `assert.deepEqual`/`deepStrictEqual` (and `t.deepEqual`) with the listing as the actual value and an
  array of two or more plain elements (no spread) as the expected one. The listing is the call itself
  (also awaited, through `?.`, `as` or `map`/`filter`), or a `const` holding one that is never sorted,
  reversed or passed to another function. The listing function must be the module-level import or
  `require`, not a local of the same name. `glob.sync` is not reported, since `glob` before v9 sorts
  it. A file that mocks the listing (`vi.mock`/`jest.mock` of a listed module, `memfs` or `mock-fs`
  anywhere in the file, an import of `memfs` or `mock-fs`, or a `spyOn`/`stub` of a listing function)
  is not checked. Sort the result first, or compare without order.
- `nitpicker/no-wall-clock-bound-in-tests`: a test does not assert a limit below one second on measured
  time, as an upper bound or as a lower bound. The measured time is a later read minus an earlier read of the same clock
  (`Date.now()`, `performance.now()`, `new Date().getTime()`, `+new Date()`), directly or through
  variables that only hold such reads or such a difference. The assertion is `toBeLessThan`,
  `toBeLessThanOrEqual`, `toBeGreaterThan`, `toBeGreaterThanOrEqual`, chai's `below`, `lessThan`, `lt`,
  `most`, `above`, `greaterThan`, `gt` or `least`, a comparison checked with
  `toBe(true)`, `toBeTruthy()`, `toEqual(true)` or `toStrictEqual(true)`, or `assert`, `assert.ok`
  or `assert.isTrue` of a comparison; the limit is a number or a same-file constant. A loaded CI
  runner, a garbage collection pause or a cold cache pushes the time over an upper limit, and a timer or coarse clock that fires early
  falls short of a lower one, so the test fails. Limits of a second or more (a hang guard), `*.bench.*` files and files that
  fake or replace the clock (fake timers, `setSystemTime`, `spyOn` of `Date.now` or
  `performance.now`, `stubGlobal` of `Date` or `performance`, an assignment to `Date.now`,
  `FakeTimers.install()`) are not reported. Assert the behaviour (the calls made, the work counted) and
  keep speed checks in a benchmark. `nitpicker/no-real-time-random-or-network` reports the
  `Date.now()` reads of such a test too; this rule reports the assertion, and covers `performance.now()`.
- `nitpicker/no-switched-off-tests`: no `it.todo`/`test.todo`/`describe.todo` (`vitest/no-disabled-tests`
  already reports `skip`; neither is a way to switch a test off) and no `skipIf(true)`/`runIf(false)`.
  A condition that folds to a constant counts as a literal: `skipIf(1 === 1)`, `skipIf(!false)`,
  `runIf(0)`, `skipIf('x')`, `skipIf(true && true)`, `skipIf(undefined)`.
  A real condition such as `skipIf(process.platform === 'win32')` is allowed, and so is `it.fails`,
  which runs and documents a known bug: it starts failing once the bug is fixed. Under every runner
  it also reports a fixed `skip` or `todo` test option (`test('x', { skip: true }, ...)`, a skip
  reason string, `{ todo: true }`) and an unconditional `t.skip()`, `t.todo()`, `this.skip()` or
  destructured `skip()` in the test body; a skip under a real condition is allowed, and so is
  Vitest's `skip(condition)`/`ctx.skip(condition)`, which skips only when the condition holds. Mocha's
  `specify` and `context` and `node:test` subtests (`t.test(...)`) are checked the same way, and
  Playwright's `test.describe` counts as a suite while `test.step` and its hooks are not tests. The runner's
  `no-disabled-tests` (`vitest/`, `jest/`, `node-test/` or `mocha/`) reports `.skip`, `x`-prefixed
  tests and a Mocha `it('name')` without a callback.
- `nitpicker/no-float-equality-in-tests`: no exact equality assertion against a non-integral float
  literal (`0.1`, `-2.5`, `1e-3`, `.5`, also as `0.1 as number`), because the sum or product it checks
  rarely equals the decimal literal bit for bit. It reports `toBe`, `toEqual` and `toStrictEqual`
  (also after `.not`, `.resolves`, `.rejects` and on `expect.soft`/`expect.poll`), the `node:assert`
  forms `equal`, `strictEqual`, `deepEqual`, `deepStrictEqual` and their `not` forms (also from
  `assert/strict`, as a default, namespace or named import, and on a `node:test` `t.assert`) with the
  literal in either of the first two arguments, and chai `equal`/`eq`/`eql` (`expect(x).to.equal(0.1)`,
  `assert.equal` from chai). `toEqual`, `toStrictEqual`, `deepEqual`, `deepStrictEqual`, `eql` and
  `.deep.equal` also look inside array and object literals. An `===`, `==`, `!==` or `!=` comparison
  with such a literal inside `assert(...)`, `assert.ok`, chai `isTrue`/`isFalse` or `expect(...)` is
  reported too (`expect(total === 0.1).toBe(true)`), also inside a call or an arrow-function
  callback in that condition (`assert.ok(values.every((value) => value === 0.5))`). Use
  `toBeCloseTo(0.1)`,
  `expect.closeTo(0.1)` inside the expected value, chai `closeTo`, or
  `assert.ok(Math.abs(actual - 0.1) < tolerance)`. Integral literals such as `1.0` or `2e3`, `BigInt`,
  `NaN`, infinities and ordering comparisons are allowed. A value that is exact by construction needs
  an exception in the config file.
- `nitpicker/no-unowned-async-assertion`: an assertion inside a callback the test hands off must
  run before the test ends, or its failure is lost or blamed on another test. The callbacks it
  follows, written inline or passed by the name of a local function, anywhere in the test body
  (also inside helpers, nested callbacks and immediately called functions the test defines).
  A bare `setTimeout`, `setImmediate`, `queueMicrotask` and the like count only when they are the
  global: a function or variable of that name declared in scope is not a timer, and a bare
  `nextTick` counts only when imported from `node:process` (Vue's `nextTick` is not a timer):
  - timers: `setTimeout`, `setImmediate`, `requestAnimationFrame`, `requestIdleCallback`, also on
    `globalThis`/`window` and imported from `node:timers` under any name. Awaiting an unrelated
    promise only drains microtasks, so `await Promise.resolve()` or `await load()` does not own a
    timer. The test owns one when a later step awaits or returns a timer wait at least as long as
    the timer's literal delay (`sleep(n)`, `delay(n)`, `wait(n)`, `page.waitForTimeout(n)`,
    `setTimeout(n)` from `node:timers/promises`, `new Promise((r) => setTimeout(r, n))`), awaits a
    polling wait (`waitFor`, `vi.waitFor`, `waitUntil`, `expect.poll`, Testing Library `findBy*`),
    or advances a fake clock (`vi.advanceTimersByTime`,
    `jest.runAllTimers`, `clock.tick`, `clock.next`, `jasmine.clock().tick`, `cy.tick`,
    `t.mock.timers.tick`, `page.clock.runFor`, ..., also inside a local helper the test calls, a
    function passed to another call such as `act(() => vi.advanceTimersByTime(10))`, or after
    `const { advanceTimersByTime } = vi`). A clock method on another object (`game.tick()`) does
    not count.
  - microtasks: `queueMicrotask` and `process.nextTick`. A later `await` owns them, and so does
    `jest.runAllTicks()`; advancing fake timers does not, as Vitest's fake timers leave them real.
  - handlers: `on`, `once`, `addListener`, `prependListener`, `prependOnceListener`,
    `addEventListener`, an `onmessage`-style handler property, the callback of a
    `MutationObserver`, `ResizeObserver`, `IntersectionObserver` or `PerformanceObserver`, and
    the long-lived handlers of `http`/`https`/`http2`/`net`/`tls` `createServer` and
    `createSecureServer`, `dgram.createSocket`, `connect` and `fs.watch`/`fs.watchFile`. A later
    step that awaits, calls something other than `console` or a log method, creates an object or
    writes a property may fire the event and owns it. `subscribe` counts only on an rxjs source
    known to be asynchronous (`interval`, `timer`, `fromEvent`, `webSocket`, or a `pipe` with
    `delay`, `debounceTime` and the like, imported from `rxjs`): `of(1).subscribe(...)` or a
    `BehaviorSubject` run synchronously and are not reported, and neither is anything inside
    `testScheduler.run(...)`.
  - Node callback APIs: a callback passed to a function of `fs`, `child_process`, `dns`, `zlib`,
    `crypto`, `stream`, `net`, `tls`, `http`, `https`, `http2` or `dgram` (imported or required
    under any name). Only the promise form or `done` owns it; other synchronous callbacks, such as
    `assert.throws(run, (err) => ...)`, `errors.map((error) => ...)` or `vi.fn((error) => ...)`,
    are not reported.
  - Also owned: a callback inside a `new Promise(...)` executor whose promise is awaited, returned,
    yielded or passed on to something that is (`Promise.all([...])`, an arrow body handed to
    `map`, a variable, property or array it is stored in and that is awaited later); a test that
    takes the runner's `done` callback and uses it (Mocha and Jest: the first parameter;
    `node:test`: the second; in a Jest `it.each` table the last, once the row length is known or
    the parameter is called; Vitest has no `done`); and a test whose plan needs an assertion from
    the callback (`expect.assertions(n)` or `t.plan(n)` with more than the assertions that run
    synchronously, counting each `expect(...).matcher` chain once, or `expect.hasAssertions()`
    with none). Returning or awaiting the timer or listener call itself (`return setTimeout(...)`)
    does not own it, and an expression-bodied test (`it('x', () => setTimeout(...))`) is checked
    like a block. Hooks, `describe` bodies and Playwright's `test.step` are not tests: a listener
    registered in a hook lives through the test. A host and its owner may sit together in a nested
    block, loop, `test.step` callback or helper; whatever runs after the host in source order, or
    after a call of the helper that holds it, can own it.
  - Limits: a host is found only by its own name, so an alias (`const st = setTimeout`) hides it,
    and module-level helpers outside the test are not followed. Any later await, call or property
    write owns a handler, even one unrelated to it. `expect.hasAssertions()` or a larger
    `expect.assertions(n)` exempts the test whichever callback the assertions are in, and a
    `hasAssertions` in a global `beforeEach` is not seen. A tagged-template `it.each` table is not
    read as a table, and a computed template member name (``obj[`on${name}`]``) is not matched.
- `nitpicker/no-assertion-in-loop`: an assertion inside a loop or an iterating callback of a test body
  runs once per element, so an empty collection (a bug in the code under test) makes the test pass
  without asserting anything. It is the loop counterpart of `vitest/no-conditional-expect`, and the
  TypeScript and JavaScript form of Python's `conditional-assertion-in-test` and Kotlin's
  `AssertionInControlFlow`. It works for Vitest, Jest, `node:test` and Mocha (`it`, `test`,
  `specify`, `xit`, `fit` and `xtest`, also `test.each` with a tagged template, a named function
  as the callback, and a callback wrapped in a call such as `it('x', withFixture(async () => ...))`),
  with `expect` (also `expect.soft`, `expect.poll`, `.resolves`/`.rejects` chains and imported
  aliases such as `import { expect as ex }`), `node:assert` and `assert/strict` (imported under any
  name), Chai `assert`/`expect`/`should`, the `t.assert` of `node:test`, a chained `.expect(...)`
  call (supertest), any imported function whose name starts with `assert` or `expect`, and the
  project's `assertionFunctionNames` convention. Matcher builders (`expect.not.arrayContaining`,
  `expect.any`), `chai.use` and `chai.should()` are not assertions. `it` and `test` count as test
  registrations only when they are unbound globals or come from `vitest`, `jest`, `node:test`,
  `mocha`, `@jest/globals` or `@playwright/test` (or from a `const test = base.extend(...)` of
  such an import), so a local `const test = load()` or a helper parameter named `test` hides
  nothing. The rule is shared by the ESLint and oxlint engines through the plugin. Reported, once
  per outermost loop of a test, at its first assertion:
  - the loops `for`, `for...of`, `for await...of`, `for...in` and `while`, and the callbacks of
    `forEach`, `map`, `flatMap`, `filter`, `some`, `every`, `reduce`, `reduceRight`, `find`,
    `findIndex`, `findLast`, `findLastIndex` and `Array.from(items, callback)`, also on
    `Object.entries(...)` and the like and inside
    `await Promise.all(items.map(async (item) => ...))`; a callback given to `new X(callback)` is
    read like a call argument;
  - a call to a helper that asserts (a function of the same file, found through `const check = ...`
    or `function check`, also when it asserts through another helper), made in a loop or handed to
    an iterating call (`orders.forEach(check)`), whether the helper sits in the test or at module
    level;
  - a loop of assertions inside such a helper that a test calls, reported at the assertion in the
    helper's loop (once, however many tests call the helper, and also when the helper reaches the
    loop through other same-file helpers);
  - a loop over a literal table (`for (const row of [[1, 2], [3, 4]])`), with a message that points
    at `it.each` (or, in `node:test`, at subtests registered from the table): a table that is not
    empty today is still a loop that checks nothing when the table is emptied or filtered;
  - a loop whose assertion does not read the loop variable (`expect(config.mode).toBe('strict')`),
    since it has the same hole. The rule does not follow data flow, as in the Python and Kotlin
    rules;
  - `node:test` subtests registered in a loop (`await t.test(name, () => ...)`, `t.it`) over a
    collection that is not a literal, non-empty array: an empty collection registers no subtest and
    the test passes.

  Allowed, and named by the message:
  - asserting the whole collection (`expect(orders).toEqual([...])`,
    `assert.deepStrictEqual(orders, [...])`); `expect(orders.every((o) => o.paid)).toBe(true)` is
    also true for an empty `orders`, so pair it with `expect(orders).not.toHaveLength(0)`;
  - a parameterized test for a table of cases (`it.each`/`test.each`); in `node:test`, which has no
    table API, a loop over a literal, non-empty array (written inline, or a same-file `const`
    initialised with an array literal) that registers one subtest per row with
    `await t.test(name, () => ...)`; a loop outside any test that registers `it(...)` calls is not
    in a test body and is not reported either;
  - a loop whose body always runs at least once and so cannot pass on an empty collection:
    `for (let i = 0; i < 3; i++)` with a literal start and a literal bound that holds at the start,
    `Array.from({ length: 3 }, ...)` (and `Array.from({ length: 3 }).forEach(...)`) with a literal
    positive length, and `do ... while`, whose body runs once before the condition is read;
  - a loop that only builds data before an unconditional assertion.

  `expect.assertions(n)` and `expect.hasAssertions()` do not exempt a loop. They catch an empty
  loop only when `n` is exact for today's data and nobody keeps it in step with the table, so the
  rule reports the loop anyway and the message sends the test to the allowed forms. Limits: only
  same-file functions are followed, called by name (`check(x)`) or handed to an iterating call;
  methods (`helpers.check(x)`), object-method helpers and helpers imported from another file are
  not followed; a helper that no test calls, or that only a hook calls, is not read, and neither is
  a function defined inside a test that nothing calls. A `test` imported from a local fixture file
  (`import { test } from './fixtures'`) is not recognised as a test registration. Hooks,
  `describe` bodies and `test.step` callbacks are not tests (a step in a loop is judged as part of
  its test). A chained property assertion without a call (`value.should.be.true`) is not an
  assertion call and is not seen; `value.should.equal(1)` is. A tagged-template `it.each` table is
  not read as a table, but its test body is read.

- `slow-test` (coverage check, head only): an added or edited test fails above 5 s, or 30 s in an integration/e2e test folder. All supported runners share this policy. Suspected slow tests are rerun without coverage instrumentation, using the existing head policy's thresholds and reviewed exceptions; unchanged test calls do not add findings.
- `nitpicker/no-real-time-random-or-network`: in tests, no `Date.now()`, `new Date()` without an
  argument or `Math.random()` (fake the clock with `vi.useFakeTimers()` and `vi.setSystemTime`, or
  spy on `Math.random`; either one anywhere in the file lifts the check). The other runners' fakes
  count too: `jest.useFakeTimers()`, `mock.timers.enable()` and `mock.timers.setTime()` from
  `node:test`, a Sinon or `@sinonjs/fake-timers` clock (also from named imports such as
  `import { useFakeTimers } from 'sinon'`, and from `withGlobal(...).install()`), and `jest.spyOn`,
  `mock.method` or `sinon.stub` on `Math.random`; the message names the project runner's form.
  `setSystemTime`/`setTime` count only on a runner or clock object, and fake timers that leave
  `Date` real (`{ apis: ['setTimeout'] }`, `{ toFake: [...] }` without `Date`, or
  `{ doNotFake: ['Date'] }`) do not lift the clock check. In unit tests
  (`__tests__/`, `<testRoot>/unit/` and `*.test.*` next to sources) no `fetch`, `http`/`https`
  `request`/`get`, `net.connect` or `new WebSocket`. Inject the client instead.
- `nitpicker/no-uncollected-tests`: a file in the test area that the project's runner does not
  collect but that defines `describe`/`it`/`test` at its top level never runs. The rule uses the
  runner's own test files, the same set the gate reads (Vitest's `include` plus `*.test-d.*` and
  `*.spec-d.*` type tests, Jest's `testMatch`/`testRegex`, Mocha's spec, which is
  `test/*.{js,cjs,mjs}` and not recursive by default, and the `node --test` patterns, where a
  `*.spec.*` name is not a default). A collected test can also load suites through direct or
  transitive runtime imports. Type-only imports do not run a suite. Rename or move an uncollected
  file as the message says. The structure check reports the same rule on the
  `package.json` of a workspace package (npm, yarn or pnpm workspaces) that has test files but no
  `test` script, when the root test config does not include it either: a root Vitest config's
  `test.projects` (read as literals; a glob or a path to the package or its config counts), its
  `test.include`, Jest's `projects`, or a root `test` script that runs Vitest or Jest itself. The
  finding counts the package's test files and is held while the count does not grow, so a new
  package or a new test file in such a package fails. Add a `test` script or a `projects` entry, or
  add an exception for `nitpicker/no-uncollected-tests` with the package.json path.
- `nitpicker/no-test-helpers-in-source`: a file under a source root that sits in a `testing/`,
  `test-utils/`, `test-helpers/`, `test-support/`, `fixtures/` or `__mocks__/` folder, or is named
  `test-utils`, `test-helpers`, `test-support` or `*.fixtures`, is a test helper. Placed in
  production source it is mutation-tested and shipped. When the project has a test root on disk
  (`layout.testRoots`, `test/` or `tests/` by default), move it under that root, for example
  `test/test-support/`; a `test-support/` folder under a source root is reported too. When no test
  root exists and the tests sit next to the code, a `test-support/` folder beside the code it
  serves is the allowed place for test-only modules and is not reported; the other helper folders
  and names are. The layout then counts those files as test code, so coverage, CRAP and mutation
  leave them out.
- `nitpicker/no-internal-module-mocks` also reports `vi.spyOn(namespace, ...)` on a namespace import
  (`import * as domain`) of production code.
- `nitpicker/no-mocking-subject-under-test`: mocking a collaborator is allowed when the test
  imports at least two runtime production modules or loads the subject another way (dynamic
  `import()`, `require`, `vi.importActual`, `jest.requireActual`); when it statically imports only
  one, mocking that module is reported whatever its name. A mock of a module named like the test
  file is always reported.
- `nitpicker/no-production-imports-in-setup-files`: a setup file may not import production code (a
  setup file runs before every test file, so calls made there would count as covered). The setup
  files come from the runner's own config: Vitest's or Vite's `setupFiles`, Jest's `setupFiles` and
  `setupFilesAfterEnv` (in `jest.config.*` or the `jest` key of `package.json`, `<rootDir>/` read as
  the config's `rootDir`), Mocha's `require` and `file` (in `.mocharc.*`, the `mocha` key of
  `package.json`, or the test script's `--require` and `--file`), and the `--import`/`--require`
  preloads of a `node --test` script, also inside `NODE_OPTIONS`. Global setup files may import
  production code, because coverage does not count what they run: Vitest's `globalSetup`, Jest's
  `globalSetup` and `globalTeardown`, and Node's `--test-global-setup`. With
  `--test-isolation=none` Node counts it, so there the file is checked. The test scripts are `test`, the `test:*` scripts and the
  scripts they run (`npm run test:unit`). The configs of Vitest and Jest `projects` named by a path
  or a `dir/*` glob are read for their packages. An entry without an extension counts when it names
  a project file or a folder with an `index` file. Commented-out keys are ignored. They are read
  from the config text as string literals, so a computed value (built from a variable) is not
  checked. A test
  may not mention `__stryker__`,
  `STRYKER_*` or `activeMutant` either (`no-restricted-syntax`): behaviour that depends on the
  mutation harness hides every mutant. For the same reason a test reads a global by its name
  (`globalThis.name`), not by a computed key (`Reflect.get(globalThis, key)`, `globalThis[key]`).
- `vitest/no-conditional-expect` (from the vitest recommended set) reports an `expect` inside a `catch` or a branch; the message adds that a test asserts a failure with `expect(() => run()).toThrow(Specific)` or `await expect(promise).rejects.toThrow(Specific)`.
- `nitpicker/no-dropped-test-callback` (strict, type-aware, so on both lint engines it runs through
  ESLint with the project's types) rejects a call statement in a test file whose type is a plain
  function, and an expression-bodied arrow function passed where a `void` callback is expected whose
  body is such a call: `contextRunner.run((context) => hasSessions(1))` builds the check and drops it,
  so it never runs and the test passes. Allowed: call the result (`hasSessions(1)(context)`), pass it
  on (`run(hasSessions(1))`) or assign it. Registration calls are left alone: `subscribe`, `on`, `once`, `addListener`, `addEventListener`, `listen`,
  `watch`, `observe` and `onX` return an unsubscribe function on purpose, and so does a call that takes a
  function returning a no-argument `void` function. A function-typed value with properties (a `sinon` stub, a
  Vitest mock) is not a plain function and is left alone. No existing `@typescript-eslint` or Vitest
  rule reports this: `no-floating-promises`, `no-unused-expressions` and `expect-expect` read other
  shapes. JavaScript projects have no type checker in the preset, so the rule does not apply there;
  Python does not need it, since a dropped callable is legal and common there.
- `@typescript-eslint/no-unused-vars` takes the same `_` marker in test files as in production code: a parameter that only gives a function its arity, such as `(_state, _props) => ({})`, is not reported.
- `vitest/expect-expect` needs an `expect`, `assert`, `expectTypeOf` or `assertType` call in every test, except in `*.test-d.*` and `*.spec-d.*` files (Vitest's type-test files): there the compiler is the assertion, so a test that only has to compile, or carries a `// @ts-expect-error`, passes.
- `vitest/no-conditional-in-test` (`jest/`, `node-test/` or `mocha/` for the other runners) is
  enabled for test files: no `if`, ternary or `&&`/`||` branching inside a test body. Give each
  outcome its own `it.each` table row instead of branching on it.
  Assertions inside loops are `nitpicker/no-assertion-in-loop`.
- The vitest config nitpicker runs tests with (`defaults/vitest.quality.config.ts`, used for
  coverage and mutation) sets `restoreMocks: true`, so a `vi.spyOn` spy is restored after every test
  even when an assertion fails, and cannot leak into the next test. It also overrides a
  `restoreMocks` value in the project's own vitest config for these runs. Vitest has no option that
  restores fake timers automatically: call `vi.useRealTimers()` in `afterEach`. Jest runs get
  `--restoreMocks` as well (Stryker's Jest runner gets `restoreMocks: true`), with
  `jest.useRealTimers()` in `afterEach`. Jest's coverage run also gets
  `--coveragePathIgnorePatterns=/node_modules/` beside nitpicker's own `--collectCoverageFrom` globs,
  so a `coveragePathIgnorePatterns` in the project's Jest config (or one of its `projects`) cannot
  leave source files unmeasured; `exclude` in `nitpicker.config.json` is the way to leave a file
  out. `node --test` (and Stryker's tap runner) preloads a module
  with `--import` (with `--require` when the script loads a require hook such as
  `ts-node/register`, which an `--import` would bypass for the test files) that registers a global
  `beforeEach` and `afterEach`: a double made with the shared `mock` (`mock.fn`, `mock.method`,
  `mock.getter`, `mock.setter`, `mock.property`) while a test or its `beforeEach` hooks run is
  restored after that test, and one made in a `before` hook or at the top of the file stays until
  the suite restores it, so `before(() => mock.method(...))` with `after(() => mock.restoreAll())`
  keeps working. A `t.mock` double is restored by Node itself; a `mock.module` mock on the shared
  `mock` is not restored per test (use `t.mock.module`); call `mock.timers.reset()` in `afterEach`.
  The preload takes itself out of `process.execArgv` in the test process, so a process a test
  starts with `child_process.fork()` or a worker does not load it. Mocha (and Stryker's Mocha
  runner) loads a root hook plugin with `--require` that does the same for the project's sinon,
  through both its CommonJS and its ESM entry, when the project has sinon (and does nothing
  otherwise): the stubs, spies, fakes, mocks and `useFakeTimers` clocks made while a test or its
  `beforeEach` hooks run are restored after that test, and so is what `sinon.replace`,
  `sinon.define`, `sinon.replaceGetter` and `sinon.replaceSetter` changed, while the doubles a
  `before` hook made stay until the suite calls `sinon.restore()` (the
  `before(() => sinon.stub(...))` with `after(() => sinon.restore())` idiom). `sinon.restore()`
  restores a clock made with `sinon.useFakeTimers()` as well, so only a clock made with
  `@sinonjs/fake-timers` directly needs its own `clock.uninstall()` in `afterEach`.
- A test that creates a spy once (in `beforeAll` or a `describe` body) and asserts on it in later
  tests passes in the project and fails under the pin. When the coverage run has failing tests on
  Vitest or Jest, nitpicker reruns only those test files once without the pin (the project's own
  `restoreMocks` setting applies). If they then pass, the `tests-failed` message says the tests fail
  only because of the `restoreMocks` pin and gives the fix: create the spy in `beforeEach` or
  inside the test. Coverage, CRAP and mutation are still skipped for that run: the pin is the one way
  tests run, so a pass without it is not a result nitpicker can measure. Tests that also fail
  without the pin keep the plain failure message.
- Vitest versions: nitpicker works with Vitest 3.2 or newer (3, 4 and 5). Vitest 3 needs
  `coverage.experimentalAstAwareRemapping: true`, which `vitest.quality.config.ts` sets, so that
  coverage reports branches in the Istanbul shapes the changed-branch check reads; without it
  Vitest 3 reports generic V8 blocks. Vitest 4 and 5 accept the option and behave the same. Vitest
  2 and older are not supported: they lack `test.projects`, which splits unit and integration
  tests, and the AST-aware remapping.

- `test-console-output` (the `test-console` check, not an ESLint rule): a test file that prints
  `console.error` or `console.warn` output the base run did not print fails, with the message and
  the test that printed it. A change that makes a suite start printing one (a React update on an
  unmounted component from a timer that survives the test, a key warning, a logged error) is
  usually a bug, and warnings in a suite hide the next real one. The allowed forms are fixing the
  cause (cancel the timer or subscription in the cleanup), a `testConsole.allow` entry for a known
  third-party message, or an `exceptions` entry for the test file. Messages are compared by their
  normalized text, per test file, so an old warning that only moved is not new. It runs on
  Vitest, Jest, `node:test` and Mocha projects alike (Jest names the file but not the test), and
  the JavaScript preset gets the same check. See
  [Console output from tests](../usage.md#console-output-from-tests).

Left out, from the same write-up: recomputing one expensive result in every test, and running the
whole pipeline to check a decision made earlier. Both need a heuristic (repeated constant arguments
across tests, or what an assertion depends on), so a finding would not reliably mean a slow test.
Vitest's worker count in CI is a CI setting, not code. It belongs in the CI workflow or in a check
of the project's CI files, not in these rules. That check would need its own analyzer (a runner
kind, a version entry, a check definition and project-level findings) and is not built yet.
