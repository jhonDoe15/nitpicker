# Narrowed third-party rules

Part of the [TypeScript strict preset guide](../typescript-strict-preset.md).

The maintainers decided in #3900 that a rule which reports code that has no better form is narrowed,
even where nitpicker then differs from the tool the rule comes from. Each entry below is a known
difference from that tool. The report filters live in
`languages/typescript/adapters/eslint/false-positives/` and run on the reports of every lint pass
(oxlint, the engine and ESLint), so a rule keeps its id, its exceptions and its disable comments.

- `@typescript-eslint/no-misused-promises` (#3900) skips synchronous callbacks on a `knex` receiver
  that return a chain of query clauses on their builder parameter or a regular function’s `this`.
  Knex builders are thenable, but adding clauses does not execute the query. Async callbacks,
  calls to `.then()` and unrelated promises still report. The check uses syntax and leaves aliases
  of `knex` to the original rule.
- `@typescript-eslint/no-namespace` (#3900) skips namespaces declared with `declare` and namespaces
  inside ambient modules or `declare global`. These declarations describe existing types and support
  declaration merging. Runtime namespaces still report.
- `@typescript-eslint/unbound-method` (#3787): in a test file, a method that is only the argument of
  `expect(...)`, `expect.soft(...)`, `vi.mocked(...)`, `jest.mocked(...)` or `mocked(...)` is not
  reported, because it is inspected or replaced, never called without its object. typescript-eslint
  reports it; `jest/unbound-method` and `vitest/unbound-method` already skip `expect` arguments.
- `@typescript-eslint/no-require-imports` (#3844): `require(...)` inside a module factory of
  `jest.mock`, `jest.doMock`, `jest.unstable_mockModule`, `vi.mock` or `vi.doMock`, or inside the
  callback of `jest.isolateModules`, is not reported. A factory cannot use the file's imports, so
  `require` is the only way to load a module there. typescript-eslint has no such exception.
- `expect-expect` of every test runner (#3893): a test whose callback holds a `// @ts-expect-error`
  comment is not reported as having no assertions, because the type check fails the run when the
  expected error is missing. `expectTypeOf` and `assertType` already count as assertions. The
  runner plugins ignore comments.
- `node-test/valid-describe-callback` (#3829): `describe(name, options, fn)`, the form `node:test`
  documents, is not reported when the second argument is an object literal or a variable and the
  last argument is a function. The jest rule the `node-test` plugin reuses only accepts
  `(name, fn)`; the callback of the three-argument form is not checked further.
- `no-standalone-expect` of every test runner (#3818): an `expect` is not reported when its function
  is the callback of a project's own test function. That is a `test` or `it` imported from a module
  other than the runner, a name a relative module exports as `<runner test>.extend(...)`, a local
  alias in scope such as `const itIfDocker = hasDocker ? it : it.skip` or
  `const local = it.extend({...})`,
  or a call `it.<name>(...)` and `test.<name>(...)` outside `describe`. The runner plugins only know
  `it`, `test` and the names in `additionalTestBlockFunctions`.
- `no-template-curly-in-string` (#3809): off in test files, where such strings are the input of a
  template, substitution or parser under test, and not reported anywhere for a string whose
  placeholders all use double braces (`${{ secrets.TOKEN }}`, the GitHub Actions and Nunjucks
  syntax). ESLint reports every such string.
- The `Math.random` entry of `no-restricted-properties` outside `domain/` (#3887) reports a call
  only when its value may become an id, token or key: it is shaped with `String`, `toString`,
  `slice`, `substring`, `substr`, `padStart` or `padEnd`, stored in, returned from or passed to a
  name with a word such as `id`, `token`, `key`, `nonce`, `secret`, `salt`, `password`, `code` or
  `hash` (plurals too), or used in a place nitpicker does not follow. Retry jitter, sampling
  (`Math.random() < 0.05`), shuffling, picking an array element, display values and arguments of
  other calls (`sleep(Math.random() * 200)`) are not reported. ESLint's `no-restricted-properties`
  bans the property wherever it is used. The
  `domain/` ban, which keeps all randomness out of domain code, is unchanged.
- `@typescript-eslint/ban-ts-comment` (#3828): a `@ts-expect-error` with a description of at least
  three characters is allowed in type test files, which are `*.test-d.*` and `*.spec-d.*` files and
  test files without a runtime test call (`it`, `test`, `describe`, `suite`, `context`, `bench`).
  There the directive is the assertion that a line must not compile. That is typescript-eslint's
  default (`allow-with-description`); the preset bans it everywhere else, and `@ts-ignore` and
  `@ts-nocheck` stay banned in every file.
- `@typescript-eslint/no-deprecated` (#3827): a use inside a declaration that is itself marked
  `@deprecated` (a function, method, class, interface, type, variable or property) is not reported,
  because it cannot change before the declaration is removed. typescript-eslint reports it. When the
  deprecation text names its replacements with `{@link ...}`, which the type-aware lint leaves out
  of the message ("Use  and  instead"), the message is rebuilt from the `@deprecated` comment of a
  declaration in the same file or in a relatively imported one.
- The `forEach` ban of `no-restricted-syntax` (#3858) skips a jscodeshift `Collection`, which has no
  iterator, so `for...of` cannot replace its `forEach`. A call is skipped when it follows
  `j(...)`, `findJSXElements`, `findJSXElementsByModuleName`, `findVariableDeclarators`, `closest`,
  `closestScope`, or `find` with a node type (`root.find(j.Identifier)`), directly or through one
  `filter`. This is the preset's own selector, and the engine's port of the rule runs the same one.
- `nitpicker/no-default-export` (#3833) allows the default export of `*.stories.*` and `*.story.*`
  files also when Storybook is installed at the repository root of a monorepo: the `storybook` or
  `@storybook/*` dependency, or the `.storybook` folder, is looked for in the package and in every
  folder above it up to the repository root. Before, only the analyzed package was checked, so the
  documented exemption did not apply in a workspace package.
- `@typescript-eslint/prefer-promise-reject-errors` (#3892) runs with `allowThrowingAny` and
  `allowThrowingUnknown`, so `reject(error)` with a caught or emitted reason of type `unknown` or
  `any` is not reported; a string, a template or a value known not to be an `Error` still is.
  typescript-eslint reports `unknown` and `any` by default.
- `@typescript-eslint/require-await` (#3793): an `async` function without `await` is not reported
  when it sits where a function returning a Promise is expected, such as an argument typed
  `() => Promise<T>`, a typed loader or handler property (also a method of an object literal),
  a mock implementation of a Promise-returning API or a variable with such a type. There, dropping
  `async` would no longer compile. A function declaration, and a callback whose expected type
  returns no Promise, stays reported. For a call argument the parameter's declared type decides, so
  a generic slot such as `run<T>(make: () => T)`, `useCallback` or `map` keeps the report. A
  solution-style root `tsconfig.json` (no files, only references) is not followed, so there the
  reports stay. The rule cannot see this, so nitpicker asks the compiler about
  each such report once per run through the engine's `report-types` check; without the engine or
  TypeScript 7 the reports stay. typescript-eslint reports all of them.
- `valid-title` of every test runner (#3875): "Title must be a string" is not reported for a title
  whose type is a string, a string literal or template, a string enum member, `any` or `unknown`,
  such as `test(sku, ...)` over a list of enum values or `it(testCase.name, ...)`. The runner plugins
  cannot see types and report every title that is not written as a string. nitpicker asks the
  compiler through the same `report-types` check; a number, an object or `string | undefined` stays
  reported, and so do the prefix, whitespace and word checks of the rule.
