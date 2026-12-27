# TypeScript and JavaScript: nitpicker ESLint rules

The ESLint rules nitpicker's own plugin adds to the TypeScript and JavaScript presets (`nitpicker/*`). This page lists 340 rules. [All pages](README.md).

The guide for these rules: [docs/typescript-strict-preset.md](../typescript-strict-preset.md).

Unless an entry says otherwise:

- **Presets:** TypeScript and JavaScript
- **Analyzers:** `eslint-lint`
- **Why it is on:** One of nitpicker's own ESLint rules. Each names one allowed form of something TypeScript allows several ways, or a defect, and its message says how to fix it.
- **Fix:** None: fix it by hand.

<a id="eslint-nitpicker-bounded-container-teardown"></a>

### `eslint/nitpicker/bounded-container-teardown`

Stop containers through teardownContainer rather than directly in teardown hooks.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/bounded-container-teardown`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/bounded-container-teardown","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Stop containers through teardownContainer rather than directly in teardown hooks.

<a id="eslint-nitpicker-cognitive-complexity"></a>

### `eslint/nitpicker/cognitive-complexity`

Limit how hard a function is to read: branches, loops and boolean chains cost more the deeper they nest.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/cognitive-complexity`
- **Exception:** If this is intended, add `{"rule":"nitpicker/cognitive-complexity","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This function has a cognitive complexity of {{value}}; the limit is {{max}}. Move nested branches and conditions into smaller named functions.

<a id="eslint-nitpicker-container-pause-requires-finally-unpause"></a>

### `eslint/nitpicker/container-pause-requires-finally-unpause`

Pause a container inside a try block with a finally unpause, or use withPausedContainer.

- **Labels:** reliability, tests
- **Printed as:** `eslint-lint/nitpicker/container-pause-requires-finally-unpause`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/container-pause-requires-finally-unpause","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Pause a container inside a try block with a finally unpause, or use withPausedContainer.

<a id="eslint-nitpicker-contract-infrastructure-type"></a>

### `eslint/nitpicker/contract-infrastructure-type`

Keep persistence handles and request or response objects out of the exports of a feature index.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/contract-infrastructure-type`
- **Exception:** If this is intended, add `{"rule":"nitpicker/contract-infrastructure-type","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Take a repository or a port interface and return a domain type or a plain record from {{member}}: {{type}} from {{package}} is a persistence handle, so every importer of feature {{feature}} depends on its database session. Keep {{type}} in the feature's adapters behind the index; a factory (a function that returns an object synchronously) that receives it from the composition root is fine. An exception fits only when the feature deliberately hands out the handle, such as a shared transaction helper.
  - Take plain values and return a domain type or a plain record from {{member}}: {{type}} from {{package}} is a request or response object, so every importer of feature {{feature}} needs a live HTTP exchange. Read it in the route handler and pass the values in. An exception fits only when the export is a route handler or middleware the framework calls with a different first parameter.

<a id="eslint-nitpicker-effect-no-manual-error-tag"></a>

### `eslint/nitpicker/effect-no-manual-error-tag`

Recover from a tagged Effect error with catchTag, not a \_tag test in catchAll.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/effect-no-manual-error-tag`
- **Exception:** If this is intended, add `{"rule":"nitpicker/effect-no-manual-error-tag","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This `Effect.{{method}}` handler tests the error `_tag` by hand. Recover from one tagged error with `Effect.catchTag("Tag", ...)` or from several with `Effect.catchTags({ ... })`, so the handled errors leave the error type and the rest keep flowing.

<a id="eslint-nitpicker-effect-no-manual-tag-comparison"></a>

### `eslint/nitpicker/effect-no-manual-tag-comparison`

Match tagged Effect values with Match or Predicate.isTagged, not \_tag tests.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/effect-no-manual-tag-comparison`
- **Exception:** If this is intended, add `{"rule":"nitpicker/effect-no-manual-tag-comparison","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Testing `_tag` by hand skips the exhaustiveness check. Match on the tag with `Match.value(x).pipe(Match.tag("A", ...), Match.exhaustive)`, test one tag with `Predicate.isTagged(x, "A")`, or use the `$match` / `$is` helpers of a `Data.taggedEnum`. An exception fits only for data that does not come from Effect.

<a id="eslint-nitpicker-effect-no-manual-tagged-construction"></a>

### `eslint/nitpicker/effect-no-manual-tagged-construction`

Build tagged Effect values with their constructors, not { \_tag } literals.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/effect-no-manual-tagged-construction`
- **Exception:** If this is intended, add `{"rule":"nitpicker/effect-no-manual-tagged-construction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This object literal writes `_tag: "{{tag}}"` by hand, so nothing checks its other fields or keeps it in step with the type. Build it with the constructor of its type: a `Schema.TaggedClass` or `Schema.TaggedError`, a `Data.TaggedError` or `Data.TaggedClass`, or a `Data.taggedEnum` case. Patterns passed to `Match.when` are fine.

<a id="eslint-nitpicker-effect-no-service-constructor-imports"></a>

### `eslint/nitpicker/effect-no-service-constructor-imports`

Get an Effect service from its Layer instead of importing its make constructor.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/effect-no-service-constructor-imports`
- **Exception:** If this is intended, add `{"rule":"nitpicker/effect-no-service-constructor-imports","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` builds the `{{capability}}` service that `{{source}}` also provides as a Layer; calling it directly skips the dependency wiring. Provide the Layer and `yield* {{capability}}` where it is used. Tests may call the constructor.

<a id="eslint-nitpicker-effect-prefer-match"></a>

### `eslint/nitpicker/effect-prefer-match`

Use Match.value for a chain of ternaries over one value in Effect code.

- **Labels:** simplification
- **Printed as:** `eslint-lint/nitpicker/effect-prefer-match`
- **Exception:** If this is intended, add `{"rule":"nitpicker/effect-prefer-match","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This chain of ternaries compares `{{subject}}` with one literal after another. Write it with `Match.value({{subject}}).pipe(Match.when("a", ...), Match.when("b", ...), Match.orElse(...))`, or `Match.exhaustive` when every value is listed, so each case reads on its own line.

<a id="eslint-nitpicker-exhaustive-union-predicate"></a>

### `eslint/nitpicker/exhaustive-union-predicate`

Disallow classifying a union by listing only some of its members.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/exhaustive-union-predicate`
- **Exception:** If this is intended, add `{"rule":"nitpicker/exhaustive-union-predicate","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - These comparisons list only some members of {{ union }}, so a member added later is silently classified as the default. Classify every member with a `switch` that has no `default`, or a `Record<Union, boolean>` lookup, so adding a member fails to compile.

<a id="eslint-nitpicker-fake-timers-require-restore"></a>

### `eslint/nitpicker/fake-timers-require-restore`

Require fake timers, stubs, and writes to process.env or to globals made in test files, to be restored.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/fake-timers-require-restore`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/fake-timers-require-restore","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Fake timers stay on for the tests that follow. Restore them: {{restore}}.
  - Fake timers stay on for the tests that follow. Restore them: {{restore}}. With user-event, create the user with `userEvent.setup({ advanceTimers: {{advance}} })` or its clicks wait forever.
  - This stubbed global stays stubbed for the tests that follow. Restore it: `afterEach(() => { vi.unstubAllGlobals(); });`, or stub it once in a setup file.
  - This stubbed environment variable stays set for the tests that follow. Restore it: `afterEach(() => { vi.unstubAllEnvs(); });`.
  - This write to `process.env` stays for the tests that follow, so they pass or fail depending on the order they run in. Use `vi.stubEnv(name, value)` with `afterEach(() => { vi.unstubAllEnvs(); })`, or save the old value and put it back in `afterEach` or `finally`.
  - This global override stays for the tests that follow, so they pass or fail depending on the order they run in. Use `vi.stubGlobal`, `vi.spyOn(object, name)` or `vi.useFakeTimers()` and restore them in `afterEach`, or save the old value and put it back in `afterEach` or `finally`.
  - This storage entry stays for the tests that follow, so they pass or fail depending on the order they run in. Clear it after each test: `afterEach(() => { localStorage.clear(); });` (`sessionStorage.clear()` for session storage), or remove the key in `finally`.
  - This cookie stays for the tests that follow, so they pass or fail depending on the order they run in. Expire it after each test (`afterEach(() => { document.cookie = 'session=; max-age=0'; })`), or save `document.cookie` and put it back in `afterEach` or `finally`.
  - This working directory change stays for the tests that follow, so relative paths in them resolve from a different folder. Pass the folder to the code under test instead, or save `process.cwd()` and change back to it in `afterEach` or `finally`.

<a id="eslint-nitpicker-file-name-casing"></a>

### `eslint/nitpicker/file-name-casing`

Name files in the one casing the project's files already use.

- **Labels:** style
- **Printed as:** `eslint-lint/nitpicker/file-name-casing`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/file-name-casing`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/file-name-casing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - File name "{{name}}" is not {{casing}}, which this project uses for file names. Rename it, pin a different casing with "conventions": { "typescript.fileNames": "camelCase" } in nitpicker.config.json. An exception fits only when the name is deliberate.
  - File name "{{name}}" is not {{casing}}, which most other files in this folder use. Rename it. An exception fits only when the name is deliberate.

<a id="eslint-nitpicker-handler-entity-type"></a>

### `eslint/nitpicker/handler-entity-type`

Keep ORM entities out of route handler signatures and response bodies.

- **Labels:** maintainability, persistence
- **Printed as:** `eslint-lint/nitpicker/handler-entity-type`
- **Exception:** If this is intended, add `{"rule":"nitpicker/handler-entity-type","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Take and return a plain record (DTO) in {{site}} and map {{entity}} to it in the service: {{entity}} is a {{orm}} entity, so the response serializes every column and loaded relation and ties the API to the database schema. An exception fits only when the entity is deliberately the API model, such as a read-only projection.

<a id="eslint-nitpicker-hermetic-git-in-tests"></a>

### `eslint/nitpicker/hermetic-git-in-tests`

Run git in tests with a hermetic environment: pass an `env` object, written in this file, that sets GIT_CONFIG_GLOBAL (for example to '/dev/null') and GIT_CONFIG_NOSYSTEM=1, so the developer's global git config (commit signing, hooks) does not apply. Drop the inherited GIT\_ variables as well, or a git hook's GIT_DIR redirects the command.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/hermetic-git-in-tests`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/hermetic-git-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Run git in tests with a hermetic environment: pass an `env` object, written in this file, that sets GIT_CONFIG_GLOBAL (for example to '/dev/null') and GIT_CONFIG_NOSYSTEM=1, so the developer's global git config (commit signing, hooks) does not apply. Drop the inherited GIT\_ variables as well, or a git hook's GIT_DIR redirects the command.

<a id="eslint-nitpicker-hover-test-needs-keyboard"></a>

### `eslint/nitpicker/hover-test-needs-keyboard`

Require a keyboard test in every component test file that hovers.

- **Labels:** tests, react
- **Printed as:** `eslint-lint/nitpicker/hover-test-needs-keyboard`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/hover-test-needs-keyboard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Every hover behavior needs a keyboard equivalent. Add a test that tabs to the element (`await user.tab()`) and asserts the same state.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-integration-test-uses-approved-harness"></a>

### `eslint/nitpicker/integration-test-uses-approved-harness`

Require integration tests to execute an approved production harness.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/integration-test-uses-approved-harness`
- **Exception:** If this is intended, add `{"rule":"nitpicker/integration-test-uses-approved-harness","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Exercise the application through an approved integration-test harness.

<a id="eslint-nitpicker-naming-convention"></a>

### `eslint/nitpicker/naming-convention`

Enforce naming conventions for everything across a codebase.

- **Labels:** style
- **Printed as:** `eslint-lint/nitpicker/naming-convention`
- **Allowed form:** See the tool's documentation: [Rule documentation](https://typescript-eslint.io/rules/naming-convention).
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/naming-convention`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/naming-convention","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{type}} name `{{name}}` must match one of the following formats: {{formats}}
  - {{type}} name `{{name}}` trimmed as `{{processedName}}` must match one of the following formats: {{formats}}
  - {{type}} name `{{name}}` must have one of the following {{position}}es: {{affixes}}
  - {{type}} name `{{name}}` must have {{count}} {{position}} underscore(s).
  - {{type}} name `{{name}}` must {{regexMatch}} the RegExp: {{regex}}
  - {{type}} name `{{name}}` must not have a {{position}} underscore.
- **See also:** [Rule documentation](https://typescript-eslint.io/rules/naming-convention)

<a id="eslint-nitpicker-no-accumulating-group-spread"></a>

### `eslint/nitpicker/no-accumulating-group-spread`

Disallow copying a whole group of a Map or object into a new array on every step of a loop.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-accumulating-group-spread`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-accumulating-group-spread","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{target}}` gets a new copy of the whole group of `{{key}}` on every pass of this loop or callback, so a group of n items costs n²/2 element copies. Get the group once and push onto it, and create it with `[value]` when it is missing (`const group = groups.get(key); if (group) group.push(value); else groups.set(key, [value]);`). An exception fits only when every group stays a handful of items.

<a id="eslint-nitpicker-no-accumulating-spread"></a>

### `eslint/nitpicker/no-accumulating-spread`

Disallow spreading a reduce accumulator or a loop accumulator into its own next value.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-accumulating-spread`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-accumulating-spread","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Spreading the accumulator copies it on every step, which is quadratic: use Object.fromEntries(xs.map((x) => [x.key, x.value])) or Object.fromEntries(parts.flatMap((p) => Object.entries(p))), or fill a const object in a for...of loop. An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic: use xs.flatMap((x) => x.items), map or filter, or push onto a const array in a for...of loop. An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic: build it with map, flatMap or filter and wrap the result once (new Set, new Map), or fill a const accumulator in a for...of loop. An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic: use Object.fromEntries(xs.map((x) => [x.key, x.value])) or Object.fromEntries(parts.flatMap((p) => Object.entries(p))), or declare the object const before the loop and set its keys. An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic: use xs.flatMap((x) => x.items), map or filter, or declare the array const before the loop and push onto it. An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic: use Object.fromEntries(xs.map((x) => [x.key, x.value] as const)), new Map(xs.map((x) => [x.key, x] as const)) or Object.fromEntries(parts.flatMap((p) => Object.entries(p))) (drop as const in JavaScript). An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic: use xs.flatMap((x) => x.items), map or filter. An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic: build it with map, flatMap or filter and wrap the result once (new Set, new Map). An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic, and domain/ has no loops: use Object.fromEntries(xs.map((x) => [x.key, x.value] as const)), new Map(xs.map((x) => [x.key, x] as const)) or Object.fromEntries(parts.flatMap((p) => Object.entries(p))) (drop as const in JavaScript). An exception fits only when the input stays small.
  - Spreading the accumulator copies it on every step, which is quadratic, and domain/ has no loops: use xs.flatMap((x) => x.items), map or filter. An exception fits only when the input stays small.
  - Spreading `{{name}}` into its own next value copies it on every pass, which is quadratic: collect the new entries in a const array or object, and write `{{name}}` once after the loop. An exception fits only when the input stays small.
  - Declare the array const and push onto it in the loop instead of copying it on every pass. This changes the array in place, so it is offered only when nothing else holds the array during the loop.

<a id="eslint-nitpicker-no-accumulator-concat"></a>

### `eslint/nitpicker/no-accumulator-concat`

Do not concatenate onto or copy an accumulator on every step of reduce or a loop.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-accumulator-concat`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-accumulator-concat","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Concatenating onto the accumulator copies it on every step, so the work grows with the square of the list. Build the result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`, `Object.groupBy`), or push into an array created before the loop. An exception fits only when the list is always tiny.
  - Copying the accumulator with `{{copy}}` on every step of `reduce` makes the work grow with the square of the list. Build the result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`, `Object.groupBy`), or change a fresh accumulator created for this `reduce` in place and return it. An exception fits only when the list is always tiny.
  - This loop copies `{{name}}` with `{{copy}}` on every pass, so the work grows with the square of the list. Create it once before the loop and change it in place. An exception fits only when the list is always tiny.
  - `Buffer.concat` copies all of `{{name}}` again for every chunk, so the work grows with the square of the data. Collect the chunks in an array and join them once at the end. An exception fits only when the data is always tiny.
  - Push onto the array in place instead of copying it on every pass. This changes the array in place, so it is offered only when nothing else holds the array during the loop.
  - This loop copies `{{name}}` with `concat` on every pass, so the work grows with the square of the list. Build the result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`), or push into an array created before the loop. An exception fits only when the list is always tiny.

<a id="eslint-nitpicker-no-add-only-collection"></a>

### `eslint/nitpicker/no-add-only-collection`

Disallow a long-lived Map, Set or array that its scope adds to and never removes from.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-add-only-collection`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-add-only-collection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{name}} only grows: {{adder}} adds to it, and nothing in this scope deletes, clears or bounds it, so memory grows for the life of the process. Remove the entry when its request, session or run ends (in `finally` or the close handler), bound it (check `{{name}}.{{bound}}` before the add, or use an LRU or TTL cache), or key a `WeakMap` by the object. A registry filled at startup (literal keys, or an init or register function) is skipped. An exception fits only when the keys are a fixed finite set.

<a id="eslint-nitpicker-no-aggregate-package-for-one-member"></a>

### `eslint/nitpicker/no-aggregate-package-for-one-member`

Disallow loading a whole tool package to use one member that ships as its own package.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-aggregate-package-for-one-member`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-aggregate-package-for-one-member","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This loads '{{name}}', which loads every part of the tool, to use only its '{{member}}'. Load '{{replacement}}' instead (resolved from the location of '{{name}}' when it is not a direct dependency); loading the whole package costs about half a CPU second more each time.

<a id="eslint-nitpicker-no-all-or-nothing-batch"></a>

### `eslint/nitpicker/no-all-or-nothing-batch`

Disallow Promise.all over file inputs whose callback can fail per input.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-all-or-nothing-batch`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-all-or-nothing-batch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - One input that fails here rejects the whole `Promise.all` and discards the results of every other input. Decide per input: catch the failure inside the callback and return a skipped-input entry or an error result, then fail at the end if the caller needs that, or use `Promise.allSettled`.

<a id="eslint-nitpicker-no-ambiguous-lookup-key"></a>

### `eslint/nitpicker/no-ambiguous-lookup-key`

Disallow lookup keys joined from runtime strings with a delimiter the parts can contain.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-ambiguous-lookup-key`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-ambiguous-lookup-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This key joins runtime values with a delimiter, so `"a-b"` and `"c"` collide with `"a"` and `"b-c"` (one entry overwrites or answers for another), and an object part becomes `[object Object]`. Key it with `JSON.stringify([a, b])`, a nested `Map`, or parts that are encoded so the delimiter cannot appear in them. Numbers, ids that cannot hold the delimiter and enum or literal-union parts are fine.
- **See also:** [Java and Kotlin counterpart `DelimitedLookupKey`](java-pmd-nitpicker.md#pmd-delimitedlookupkey), [Python counterpart `delimited-lookup-key`](python-nitpicker.md#python-rules-delimited-lookup-key), [Go counterpart `go-rules/delimited-lookup-key`](go-nitpicker.md#go-rules-delimited-lookup-key)

<a id="eslint-nitpicker-no-array-spread-arguments"></a>

### `eslint/nitpicker/no-array-spread-arguments`

Do not spread a list of unknown length into push, unshift, splice, Math.max, Math.min or String.fromCharCode.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-array-spread-arguments`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-array-spread-arguments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Spreading a list into `push`, `unshift`, `splice`, `Math.max`, `Math.min` or `String.fromCharCode` passes each item as an argument, and the call throws `RangeError: Maximum call stack size exceeded` once the list reaches about 125,000 items. Append with a loop (`for (const item of items) target.push(item)`), use `concat`, or compare item by item for a largest or smallest value. An exception fits only when the list is always short.

<a id="eslint-nitpicker-no-assertion-in-loop"></a>

### `eslint/nitpicker/no-assertion-in-loop`

Ban assertions inside loops and iterating callbacks in a test.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-assertion-in-loop`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-assertion-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This assertion sits in a `{{construct}}` whose body can run zero times (an empty collection, or a condition that is false at the start), so the test can pass without asserting anything. Assert the whole collection at once (`expect(orders).toEqual([...])`, `assert.deepStrictEqual(orders, [...])`), put a table of cases in a parameterized test (`it.each`/`test.each`, or node:test subtests registered from a literal table), or use the loop only to build data before an unconditional assertion. An exception fits only when the loop cannot be replaced by one of these, for example cases generated at run time.
  - This assertion runs once per row of a literal table in a `{{construct}}`: in Vitest, Jest and Mocha write the table as `it.each([...])('name', (row) => { ... })` (or `test.each`), so each row is its own test and a table that comes up empty cannot pass unnoticed; in node:test register one subtest per row (`for (const row of [...]) { await t.test(row.name, () => { ... }); }`). To check one collection instead, assert it whole (`expect(rows).toEqual([...])`). An exception fits only when the loop cannot be replaced by one of these, for example cases generated at run time.
  - These node:test subtests are registered in a `{{construct}}` over a collection that can be empty, so no case may run and the test can pass without asserting anything. Register them from a literal, non-empty table (`for (const row of [...]) { await t.test(row.name, () => { ... }); }`, or a same-file const holding that array), or assert the whole collection at once. An exception fits only when the loop cannot be replaced by one of these, for example cases generated at run time.

<a id="eslint-nitpicker-no-blank-number-coercion"></a>

### `eslint/nitpicker/no-blank-number-coercion`

Disallow Number() of a string that can be blank checked only with isNaN.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-blank-number-coercion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-blank-number-coercion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `Number("")` is 0, not NaN, so a blank `{{value}}` passes this check as the number 0. Reject blank text first (`if (!{{value}}?.trim())`), or use `Number.parseInt(..., 10)`, which gives NaN for an empty string.

<a id="eslint-nitpicker-no-boolean-flag-parameter"></a>

### `eslint/nitpicker/no-boolean-flag-parameter`

Disallow a boolean flag parameter on an exported function.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-boolean-flag-parameter`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-boolean-flag-parameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{ name }} is a boolean flag: `{{ owner }}(x, true)` does not say what it switches. Split the function in two, one for each value of the flag, or take an options object (`{ urgent: true }`) or a union of string literals.

<a id="eslint-nitpicker-no-branch-in-composition-root"></a>

### `eslint/nitpicker/no-branch-in-composition-root`

Keep branches out of composition roots, which only wire features together.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-branch-in-composition-root`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-branch-in-composition-root","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The composition root only wires features: it passes things in and does not branch, loop or default a missing value (`??`, `||`). Move this lookup or decision into the feature's adapters/ or domain/. A guard that only throws may stay: `const container = document.getElementById('root'); if (container === null) { throw new Error('#root is missing'); }` and then `createRoot(container)`. An exception fits only when this branch belongs here.
- **See also:** [Python counterpart `branch-in-composition-root`](python-nitpicker.md#python-rules-branch-in-composition-root)

<a id="eslint-nitpicker-no-btoa-on-runtime-text"></a>

### `eslint/nitpicker/no-btoa-on-runtime-text`

Disallow btoa on runtime text, which throws for characters above U+00FF.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-btoa-on-runtime-text`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-btoa-on-runtime-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `btoa` throws for any character above U+00FF, so a name, password or JSON with an accented letter, emoji or CJK text fails. Encode to UTF-8 bytes first: `Buffer.from(text, "utf8").toString("base64")` or `new TextEncoder().encode(text)` with a bytes-to-base64 step.

<a id="eslint-nitpicker-no-buffered-growing-output"></a>

### `eslint/nitpicker/no-buffered-growing-output`

Disallow reading output that grows with the project through a fixed-size buffer.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-buffered-growing-output`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-buffered-growing-output","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{method}} keeps the whole output of this command in memory, up to {{limit}}, and the output grows with the project (a file listing, a diff, a log). Past the limit the child is killed and the call fails with ENOBUFS, so this works on small projects and fails on the first large one; raising the limit only moves the failure. Read the output as a stream (spawn and read stdout line by line, or pass a file descriptor in stdio), or have the command write to a file and read that.
  - {{method}} has a fixed maxBuffer of {{limit}}, and its whole output is parsed at once, so the limit is a cap on the size of the project. Past it the child is killed and the call fails with ENOBUFS. Read the output as a stream (spawn and read stdout line by line, or pass a file descriptor in stdio), or have the command write its report to a file and read that.

<a id="eslint-nitpicker-no-cache-after-guard-fallback"></a>

### `eslint/nitpicker/no-cache-after-guard-fallback`

Disallow caching an answer that a recursion guard may have cut short in a deeper turn.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-cache-after-guard-fallback`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-cache-after-guard-fallback","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - '{{cache}}' stores this answer although '{{guard}}' refuses turns that come back to a value already in progress, so a deeper turn may have returned its fallback and the stored answer may be partial. What the cache holds then depends on which caller asked first. Do not store an answer that a refused turn fed into (or store it marked as partial and compute it again when asked from outside the cycle).
- **See also:** [Java and Kotlin counterpart `CacheAfterGuardFallback`](java-pmd-nitpicker.md#pmd-cacheafterguardfallback)

<a id="eslint-nitpicker-no-cache-per-inner-unit"></a>

### `eslint/nitpicker/no-cache-per-inner-unit`

Disallow creating a cache on every pass of a loop when nothing it is built from depends on the pass.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-cache-per-inner-unit`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-cache-per-inner-unit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This cache is created again on every pass of the loop although nothing it is built from depends on the element of the pass, so each pass starts empty and works out the same answers again. Create it once before the loop (or once per enclosing unit, such as the file or the run) and share it across the passes.
- **See also:** [Java and Kotlin counterpart `CachePerInnerUnit`](java-pmd-nitpicker.md#pmd-cacheperinnerunit)

<a id="eslint-nitpicker-no-cache-write-in-transaction"></a>

### `eslint/nitpicker/no-cache-write-in-transaction`

Do not write a cache inside a database transaction.

- **Labels:** reliability, persistence
- **Printed as:** `eslint-lint/nitpicker/no-cache-write-in-transaction`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-cache-write-in-transaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This writes the cache with `{{write}}` inside the transaction opened by `{{opener}}`: a rollback undoes the database change but not the cache write, so other requests and nodes keep reading a value or an eviction that never happened until it expires. Move the cache write after the transaction commits: after `await {{opener}}` returns (a TypeORM `afterTransactionCommit` subscriber also runs after the commit).
  - This stores a value written by `{{written}}` in the in-memory `{{write}}` inside the transaction opened by `{{opener}}`: a rollback undoes the database change but not the cache write, so the map keeps a row or generated id that was never committed. Fill the map after the transaction commits (after `await {{opener}}` returns) from the returned value.

<a id="eslint-nitpicker-no-cached-rejection"></a>

### `eslint/nitpicker/no-cached-rejection`

Require a cached promise to be cleared when its attempt rejects, and only if it still holds that attempt.

- **Labels:** bug, async
- **Printed as:** `eslint-lint/nitpicker/no-cached-rejection`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-cached-rejection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{name}} caches a promise and returns it on later calls, but nothing clears it when the attempt rejects, so every later call replays the first failure instead of trying again. Clear it in a catch, only while it still holds this attempt: `const attempt = start(); {{name}} = attempt; try { return await attempt; } catch (error) { if ({{name}} === attempt) { {{name}} = undefined; } throw error; }`. An exception fits only when keeping the first failure is intended (a startup-only cache).
  - {{name}} is cleared after a rejection without checking that it still holds the failed attempt, so a late failure of an old attempt wipes the newer attempt. Keep the attempt in a variable and clear only if it matches: `if ({{name}} === attempt) { {{name}} = undefined; }`. An exception fits only when keeping the first failure is intended (a startup-only cache).
  - {{name}} keeps one promise per key and returns it on later calls, but nothing removes the entry when the attempt rejects, so every later call for that key gets the first failure instead of trying again. Remove the entry in a catch: `const attempt = start(key); {{name}}.set(key, attempt); try { return await attempt; } catch (error) { {{name}}.delete(key); throw error; }`. An exception fits only when a failure is meant to be remembered.

<a id="eslint-nitpicker-no-case-mismatched-lookup"></a>

### `eslint/nitpicker/no-case-mismatched-lookup`

Look a case-normalized key up in a collection that is normalized the same way.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-case-mismatched-lookup`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-case-mismatched-lookup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The key is {{casing}}-cased but `{{collection}}` holds values in their original case, so a value that is not already {{casing}}-case never matches. Normalize both sides where the collection is built, or compare case-insensitively.
  - `{{collection}}` is filled with the {{casing}}-cased `{{key}}` but looked up as written, so a value with other capitals misses. Normalize the key on both sides.
- **See also:** [Java and Kotlin counterpart `CaseMismatchedLookup`](java-nitpicker.md#pmd-casemismatchedlookup), [Python counterpart `case-mismatched-lookup`](python-nitpicker.md#python-rules-case-mismatched-lookup), [Go counterpart `go-rules/case-mismatched-lookup`](go-nitpicker.md#go-rules-case-mismatched-lookup)

<a id="eslint-nitpicker-no-case-mixed-header-merge"></a>

### `eslint/nitpicker/no-case-mixed-header-merge`

Report request headers merged in a plain object where a caller key in another case is kept next to the default.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-case-mixed-header-merge`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-case-mixed-header-merge","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Object keys are case-sensitive but header names are not: a caller header spread next to a literal header name in another case is sent twice and the override does not happen. Merge with `new Headers(headers)` and `merged.set(name, value)`, or lowercase every key first.

<a id="eslint-nitpicker-no-case-sensitive-path-compare"></a>

### `eslint/nitpicker/no-case-sensitive-path-compare`

Require file paths and URI authorities to be compared with case folding.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-case-sensitive-path-compare`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-case-sensitive-path-compare","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - These file system paths are compared as plain strings, but Windows and macOS ignore case. Compare `path.relative(a, b) === ""`, or normalize both sides with one helper that lowercases on win32 and darwin.
  - Host names and URI authorities are case-insensitive. Lowercase both sides (`a.toLowerCase() === b.toLowerCase()`) before comparing them.

<a id="eslint-nitpicker-no-check-then-write"></a>

### `eslint/nitpicker/no-check-then-write`

Do not let a read decide a write to the same table without a lock or an atomic statement.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-check-then-write`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-check-then-write","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This writes after `{{read}}` decided it with no transaction or lock, so two concurrent callers can both pass the check (a limit is exceeded, a version is overwritten). Take a row lock inside a transaction (`FOR UPDATE`, a pessimistic lock option), or use an atomic statement (`upsert`, `insert ... on conflict`, `update ... where version = ?`). An exception fits only when a concurrent caller cannot reach this code.

<a id="eslint-nitpicker-no-child-exit-event"></a>

### `eslint/nitpicker/no-child-exit-event`

Require waiting for a child process on 'close' when its output or exit code is used.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-child-exit-event`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-child-exit-event","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - 'exit' can fire before the child's stdout and stderr are drained, so the last chunk of output is lost, and a child killed by a signal passes code null, which a default such as `code ?? 0` turns into success. Wait on 'close' with (code, signal) and treat a signal or a missing code as failure, or use `events.once(child, 'close')`. An 'exit' listener that only logs or cleans up and reads no output is fine.

<a id="eslint-nitpicker-no-child-wait-after-local-work"></a>

### `eslint/nitpicker/no-child-wait-after-local-work`

Disallow waiting on a child process after in-process work it does not depend on.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-child-wait-after-local-work`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-child-wait-after-local-work","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This waits for a child process after in-process work that the child does not read, and the two results are only combined later. The parent keeps the memory that work grew (V8 does not give the pages back) while the child runs, so the machine holds both peaks at once. Run the child step first and the in-process step after it; the result keeps its order.

<a id="eslint-nitpicker-no-chunkwise-stream-text"></a>

### `eslint/nitpicker/no-chunkwise-stream-text`

Report stream chunks that are decoded or matched one at a time.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-chunkwise-stream-text`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-chunkwise-stream-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{target}}` collects stream chunks as text one at a time, so a multibyte character split across two chunks is corrupted. Keep the chunks (`parts.push(chunk)`) and decode once at the end (`Buffer.concat(parts).toString("utf8")`), or call `setEncoding("utf8")` on the stream first.
  - This `decode` call decodes one chunk on its own, so a multibyte character split across two chunks is corrupted. Pass `{ stream: true }` as the second argument for every chunk and call `decode()` once more at the end, or collect the chunks and decode them together.
  - `{{method}}` looks for text inside a single chunk, so a match split across two chunks is missed. Search the new chunk together with the end of the one before (a rolling tail of the length of the match), and keep the parts in a list to join them once.

<a id="eslint-nitpicker-no-cleanup-skipped-on-failure"></a>

### `eslint/nitpicker/no-cleanup-skipped-on-failure`

Disallow cleanup that stops at the first failed release, so later releases and the state reset are skipped.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-cleanup-skipped-on-failure`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-cleanup-skipped-on-failure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{release}} can reject, so {{skipped}} never run. Release with Promise.allSettled and rethrow the first failure, or reset state in try { ... } finally { ... }. An exception fits only when a failed release should abort the remaining ones.
  - Promise.all over releases rejects at the first failure and the other releases are no longer awaited, so their errors are lost. Use Promise.allSettled and rethrow the first failure. An exception fits only when a failed release should abort the remaining ones.

<a id="eslint-nitpicker-no-collected-stream-rows"></a>

### `eslint/nitpicker/no-collected-stream-rows`

Disallow collecting every item of a stream, generator or cursor into one array that is used only after the loop.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-collected-stream-rows`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-collected-stream-rows","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` collects every item of this stream, generator or cursor and is used only after the loop, so the whole result is held in memory at once, which is what streaming avoids and what runs out of memory on a large input. Flush a fixed-size batch inside the loop (`if (batch.length >= 500) { await save(batch.splice(0)); }`) and the rest once after it. An exception fits only for a source that always stays small.

<a id="eslint-nitpicker-no-comments"></a>

### `eslint/nitpicker/no-comments`

Allow only non-suppression tool directives as comments, plus doc comments on exported API.

- **Labels:** style
- **Printed as:** `eslint-lint/nitpicker/no-comments`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-comments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Fix the type error or narrow the value; TypeScript suppression comments ({{directive}}) are not allowed. To test that a type rejects a value, assert `expectTypeOf(fn).parameter(0).not.toExtend<Value>()`.
  - Fix the violation; inline ESLint disables are not allowed.
  - Test this code instead; coverage and mutation ignore comments ({{directive}}) hide untested code. An exception fits only when it truly cannot be tested.
  - Remove the comment and put the intent in code: a descriptive identifier, a named function, or a type. Only non-suppression tool directives may be comments.
  - JSDoc holds types only: remove the description text and put the intent in a descriptive identifier or a named function.
  - Remove the JSDoc tag @{{tag}}: JSDoc holds types only (@param, @returns, @type, @typedef, @template, @import).
  - Write the JSDoc tag as `{{usage}}`.
  - Do not use `any`, `*` or a bare `?` in a JSDoc type. Use `unknown` and parse it into a specific type at the boundary with {{validation}}, or write the specific type.
  - Use `undefined` for an absent value; `null` and the `?T` and `T?` forms are not allowed in a JSDoc type. Type it as optional with `undefined`.
  - Do not assert with a JSDoc cast (`/** @type {T} */ (value)`). Narrow the value (a discriminated union check or a {{validation}} parse) or give it the correct type at its source. `/** @type {const} */` is allowed.
  - This doc comment only restates {{name}}. Delete it, or say what the name cannot: a unit, a limit, an edge case or why.
  - This doc comment's description is {{lines}} lines (limit {{limit}}). Keep the non-obvious point, a unit, a limit or an edge case, and put the rest in names and types.
  - Doc comments are allowed only on exported declarations and the members of exported types. Remove this one and put the intent in code: a descriptive identifier, a named function, or a type.

<a id="eslint-nitpicker-no-compatibility-shim"></a>

### `eslint/nitpicker/no-compatibility-shim`

Disallow deprecated declarations and second names for an exported API.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-compatibility-shim`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-compatibility-shim`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-compatibility-shim","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A `@deprecated` declaration keeps the old API next to its replacement. Delete it and update its callers to the replacement in the same change.
  - `{{ alias }}` is a second exported name for `{{ target }}`. Delete `{{ alias }}` and update its callers to import `{{ target }}`.

<a id="eslint-nitpicker-no-constant-lookup-in-loop"></a>

### `eslint/nitpicker/no-constant-lookup-in-loop`

Disallow looking up the same element or parsing the same URL by a constant on every pass of a loop.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-constant-lookup-in-loop`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-constant-lookup-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` looks up the same element on every pass of this loop or callback: its arguments are constants and nothing in the loop changes the page. Look it up once before the loop and reuse the element.
  - `new URL({{argument}})` parses the same constant URL on every pass of this loop or callback, and only its parts are read. Parse it once at module scope or before the loop and read the parts from that object.
- **See also:** [Java and Kotlin counterpart `ConstantLookupInLoop`](java-pmd-nitpicker.md#pmd-constantlookupinloop), [Python counterpart `constant-lookup-in-loop`](python-nitpicker.md#python-rules-constant-lookup-in-loop)

<a id="eslint-nitpicker-no-copied-constant"></a>

### `eslint/nitpicker/no-copied-constant`

Disallow a literal in a test that copies the value of a production constant the test imports.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-copied-constant`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-copied-constant","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This literal copies {{name}}{{also}} from {{owner}}: when {{name}} changes, the test keeps checking the old value or stops testing the case it was written for. Use {{name}} (or an expression on it, such as {{name}} + 1). If the value is a contract the test pins on purpose, assert it next to the constant: expect({{name}}).toBe({{value}}).
  - This literal copies {{name}}{{also}} from {{owner}}: when {{name}} changes, the test keeps checking the old value or stops testing the case it was written for. Use {{name}} (or build the text from it). If the value is a contract the test pins on purpose, assert it next to the constant: expect({{name}}).toBe({{value}}).
- **See also:** [Java and Kotlin counterpart `CopiedConstantInTest`](java-nitpicker.md#pmd-copiedconstantintest), [Python counterpart `copied-constant-in-test`](python-nitpicker.md#python-rules-copied-constant-in-test), [Go counterpart `go-rules/copied-constant-in-test`](go-nitpicker.md#go-rules-copied-constant-in-test)

<a id="eslint-nitpicker-no-copy-pasted-tests"></a>

### `eslint/nitpicker/no-copy-pasted-tests`

Require one table of cases instead of copies of a test.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-copy-pasted-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-copy-pasted-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This test repeats the body of {{count}} others and differs only in its literals. Put the cases in one table and {{eachCase}}.
- **See also:** [Java and Kotlin counterpart `CopyPastedTest`](java-nitpicker.md#pmd-copypastedtest), [Python counterpart `copy-pasted-tests`](python-nitpicker.md#python-rules-copy-pasted-tests), [Go counterpart `go-rules/copy-pasted-tests`](go-nitpicker.md#go-rules-copy-pasted-tests)

<a id="eslint-nitpicker-no-costly-collection-form"></a>

### `eslint/nitpicker/no-costly-collection-form`

Disallow collection forms that have a cheaper equivalent: an array used as a set, a keyed find, filter or membership scan in a loop, a table built again for every item, and a sort to take one end.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-costly-collection-form`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-costly-collection-form`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-costly-collection-form","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` is appended to and searched with `{{method}}`, so every search scans the whole array. Keep it in a `Set`: `add` to append and `has` to test (`[...set]` gives the items back in insertion order). An exception fits only for a list that always stays a handful of items.
  - `{{name}}.filter` compares `{{key}}` against every item, once per iteration, item or event. Group the items once, outside the loop, with `Map.groupBy` on what is compared (for two values, one key made of both, as `JSON.stringify([item.a, item.b])`), and use `get` with `?? []`. An exception fits only for a list that always stays a handful of items.
  - `{{name}}.{{method}}({{value}})` scans the whole array once per iteration or item, and the array does not change in between. Build a `Set` of its items once, before the loop, and use `has` (for `indexOf`, a `Map` from item to position). The cost matters when both lists can be large. An exception fits only for a list that always stays a handful of items.
  - `{{name}}` is appended to and searched by `{{key}}`, so every search scans everything collected so far. Keep the items in a `Map` keyed by `{{key}}`: `get` to find and `set` to add (`[...map.values()]` gives the items back in insertion order). An exception fits only for a list that always stays a handful of items.
  - This loop walks all of `{{name}}` for every element only to find the items whose `{{key}}` matches. Build a `Map` keyed by `{{key}}` once, before the outer loop (`Map.groupBy` when several items can match), and use `get`. An exception fits only for a list that always stays a handful of items.
  - `{{name}}.{{method}}` compares `{{key}}` against every item, once per iteration, item or event. Build a `Map` keyed by `{{key}}` once, outside the loop or handler, and use `get` (for `some`, a `Set` of keys and `has`). An exception fits only for a list that always stays a handful of items.
  - `{{table}}` is built again for every item although `{{list}}` stays the same, so every item walks the whole list. Build it once, before the loop, and pass it to the code that searches it. An exception fits only for a list that always stays a handful of items.
  - Build a `Map` by the key once before the loop and use `get` (a `Set` of keys and `has` for `some`).
  - Take the first or last in one `reduce` pass, starting from `undefined`, instead of sorting the whole array.
  - Keep the items in a `Set`: `new Set<T>()`, `add`, `has` and `size`.
  - `{{method}}` sorts the whole array only to take its first or last element. Take the smallest or largest in one pass: `xs.reduce((best, x) => (compare(x, best) < 0 ? x : best))`, or `Math.min`/`Math.max` for a few numbers. An exception fits only for a list that always stays a handful of items.

<a id="eslint-nitpicker-no-dataloader-batch-mismatch"></a>

### `eslint/nitpicker/no-dataloader-batch-mismatch`

Require a DataLoader batch function to return one entry per key, in key order.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-dataloader-batch-mismatch`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dataloader-batch-mismatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This batch function returns an empty array: a DataLoader needs exactly one entry per key, so callers get nothing (or the batch fails) when no row matched. Build the result by mapping over the keys with one entry per key in the same order: `const byId = new Map(rows.map((row) => [row.id, row])); return keys.map((key) => byId.get(key) ?? null);` (or an `Error` for a key with no row).
  - This batch function asserts that a lookup for each key succeeds: a key with no row (a deleted record) gives `undefined` that reaches the caller as a value, or throws and fails every caller of the batch. Build the result by mapping over the keys with one entry per key in the same order: `const byId = new Map(rows.map((row) => [row.id, row])); return keys.map((key) => byId.get(key) ?? null);` (or an `Error` for a key with no row).
  - This batch function returns the rows of a query as they come instead of one entry per key in the order of the keys: values reach the wrong callers and a missing row shifts every entry after it. Build the result by mapping over the keys with one entry per key in the same order: `const byId = new Map(rows.map((row) => [row.id, row])); return keys.map((key) => byId.get(key) ?? null);` (or an `Error` for a key with no row).

<a id="eslint-nitpicker-no-decided-condition"></a>

### `eslint/nitpicker/no-decided-condition`

Disallow conditions that earlier guards in the same function already decide.

- **Labels:** simplification
- **Printed as:** `eslint-lint/nitpicker/no-decided-condition`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-decided-condition","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{condition}}` is always true here: {{reason}}. Remove the check, or fix the condition that was meant.
  - `{{condition}}` is always false here: {{reason}}, so the code it guards never runs. Remove it, or fix the condition that was meant.
  - `{{condition}}` is always true here: {{reason}}. Use the value itself, or fix the test that was meant.
  - `{{condition}}` is always false here: {{reason}}. Use `false`, or fix the test that was meant.

<a id="eslint-nitpicker-no-default-export"></a>

### `eslint/nitpicker/no-default-export`

Disallow default exports outside config files.

- **Labels:** style
- **Printed as:** `eslint-lint/nitpicker/no-default-export`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-default-export`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-default-export","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Use a named export (`export function name() {}` or `export const name = ...`). Default exports are only allowed in config files, `declare module` blocks and the framework files that need one (Next.js routes, Storybook stories, Expo Router screens). An exception fits only when a framework or library requires it.
  - Use a named export (`export { name }`). Default exports are only allowed in config files and in the framework files that need one (Next.js routes, Storybook stories, Expo Router screens). An exception fits only when a framework or library requires it.

<a id="eslint-nitpicker-no-depth-only-worklist"></a>

### `eslint/nitpicker/no-depth-only-worklist`

Disallow a worklist loop bounded only by a depth limit, with no set of visited items.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-depth-only-worklist`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-depth-only-worklist","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This worklist is bounded only by a depth limit and remembers nothing it has expanded. A depth limit bounds how long one path is, not how many paths there are: when items share children (a graph, not a tree), each item is expanded once per path that reaches it, so the work grows as the fan-out to the power of the depth and can run out of memory. Keep a Set of the items already expanded and skip an item that is in it.
- **See also:** [Java and Kotlin counterpart `DepthOnlyWorklist`](java-pmd-nitpicker.md#pmd-depthonlyworklist)

<a id="eslint-nitpicker-no-dev-dependency-in-production"></a>

### `eslint/nitpicker/no-dev-dependency-in-production`

Production code imports only packages listed in dependencies.

- **Labels:** bug, maintainability
- **Printed as:** `eslint-lint/nitpicker/no-dev-dependency-in-production`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-dev-dependency-in-production`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dev-dependency-in-production","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{name}} is only a devDependency, but production code imports it. Move it to "dependencies" in package.json. {{hint}}
  - {{manifest}} is not a JSON object, so imports cannot be checked against its dependencies. Fix the file.

<a id="eslint-nitpicker-no-directory-passing-existence-check"></a>

### `eslint/nitpicker/no-directory-passing-existence-check`

Require a file read guarded by an existence check to check that the path is a file.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-directory-passing-existence-check`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-directory-passing-existence-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - An existence check is true for a directory, so this read throws EISDIR when a folder has the expected name. Check `statSync(path, { throwIfNoEntry: false })?.isFile()` instead, or read inside a `try` that handles `ENOENT` and `EISDIR`.

<a id="eslint-nitpicker-no-disabled-tls-verification"></a>

### `eslint/nitpicker/no-disabled-tls-verification`

Disallow turning off TLS certificate verification.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-disabled-tls-verification`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-disabled-tls-verification`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-disabled-tls-verification","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Turning off TLS certificate verification lets anyone on the network pose as the server, and turning it off by environment ships the switch to production. Keep verification on in every environment and trust the certificate authority instead: `new https.Agent({ ca: readFileSync(caPath) })`, `tlsCAFile` for MongoDB, or set NODE_EXTRA_CA_CERTS for a private CA; for browser automation against a local certificate pin it with `--ignore-certificate-errors-spki-list=<hash>`. A server that asks for optional client certificates sets `requestCert: true` and checks `socket.authorized`. An exception fits only when a contained case cannot do that.
  - Remove the option that turns verification off, so the default (on) applies.

<a id="eslint-nitpicker-no-double-decode"></a>

### `eslint/nitpicker/no-double-decode`

Report decodeURIComponent applied to a query or route value that is already decoded.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-double-decode`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-double-decode","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This value is already percent-decoded by the framework. Decoding it again changes text with a literal `%41` and throws a URIError on a bare `%`. Use the value as it is; decode only raw text such as `location.search` or `request.url`.

<a id="eslint-nitpicker-no-dropped-delegate-result"></a>

### `eslint/nitpicker/no-dropped-delegate-result`

Disallow a method that delegates to a same-named method and drops its result.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-dropped-delegate-result`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dropped-delegate-result","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` delegates to `{{callee}}` but drops its result; return it.

<a id="eslint-nitpicker-no-dropped-log-arguments"></a>

### `eslint/nitpicker/no-dropped-log-arguments`

Report pino, bunyan and winston calls that drop or leave log arguments.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-dropped-log-arguments`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dropped-log-arguments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{library}} drops {{values}}: no placeholder in the message takes it. Pass the values in the fields object first: log.info({ value }, 'message'), or add a placeholder per value.
  - The message has {{placeholders}} placeholder(s) but {{given}} value(s) follow it, so {{library}} logs the rest as written. Add a value per placeholder, or remove the placeholder.
  - winston drops {{values}}: it fills % placeholders only when the logger's format includes format.splat(). Add format.splat() to the logger's format, or pass an object as metadata.
  - winston drops {{values}}: only an object after the message is kept, as metadata. Pass the values in an object, or add format.splat() and a placeholder per value.

<a id="eslint-nitpicker-no-dropped-subscription-handle"></a>

### `eslint/nitpicker/no-dropped-subscription-handle`

Disallow dropping the disposable or unsubscribe handle returned by an event subscription in a long-lived object.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-dropped-subscription-handle`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dropped-subscription-handle","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The handle returned by {{name}}(...) is dropped, so this listener is never removed and keeps the object alive and firing after its owner is gone. Keep the handle and release it on dispose: register it with the disposable store (`this._register(...)`, `store.add(...)`), assign it to a field that dispose() releases, or use `once`. An exception fits only when the emitter is owned by and dies with this object.

<a id="eslint-nitpicker-no-dropped-test-callback"></a>

### `eslint/nitpicker/no-dropped-test-callback`

Disallow dropping the function a call returns in a test.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-dropped-test-callback`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dropped-test-callback","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This call returns a function that is dropped, so it never runs and the check inside it never happens. Call it (`check(ctx)()`), pass it on (`run(check(ctx))`) or assign it. An exception fits only a function that returns a callback on purpose.

<a id="eslint-nitpicker-no-dual-write"></a>

### `eslint/nitpicker/no-dual-write`

Do not write to the database and publish a message in the same function.

- **Labels:** reliability, persistence
- **Printed as:** `eslint-lint/nitpicker/no-dual-write`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dual-write","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This publishes {{message}} in the same function that writes {{write}}: if the write rolls back after the publish, consumers act on a change that never happened, and if the write commits and the process stops before the publish, the message is lost. Write the message to an outbox table in the same transaction and let a relay publish it (or use change data capture or a database-backed queue); a relay loop that reads rows from the database, publishes each and then updates that row is fine. An exception fits only when a lost or phantom message is acceptable.
  - This publishes {{message}} after the transaction that writes {{write}} commits: a rolled-back change is no longer published, but a crash between the commit and the publish loses the message. Write the message to an outbox table in the same transaction and let a relay publish it (or use change data capture or a database-backed queue); a relay loop that reads rows from the database, publishes each and then updates that row is fine. An exception fits only when a lost message is acceptable.
  - This publishes {{message}} inside the open transaction that writes {{write}}: a consumer that starts before the commit does not find the change, and after a rollback it acts on one that never happened. Write the message to an outbox table in the same transaction and let a relay publish it (or use change data capture or a database-backed queue); a relay loop that reads rows from the database, publishes each and then updates that row is fine. Where a lost message is acceptable, publish after the transaction commits.

<a id="eslint-nitpicker-no-dynamic-import-of-path"></a>

### `eslint/nitpicker/no-dynamic-import-of-path`

Require a dynamic import of a filesystem path to go through a file URL.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-dynamic-import-of-path`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-dynamic-import-of-path","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Import a filesystem path as a file URL: `await import(pathToFileURL(file).href)`. On Windows a drive letter reads as a URL scheme and the import fails with ERR_UNSUPPORTED_ESM_URL_SCHEME.

<a id="eslint-nitpicker-no-eager-relation"></a>

### `eslint/nitpicker/no-eager-relation`

Disallow relations mapped to load on every query (TypeORM and MikroORM eager, a Sequelize defaultScope include).

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-eager-relation`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-eager-relation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - eager: true makes TypeORM load this relation with every find of the entity, whether the caller needs it or not. Leave it out and load the relation on the queries that need it: relations: { customer: true } in that find, or leftJoinAndSelect in a query builder. An exception fits only for a small lookup relation that every read needs.
  - eager makes MikroORM populate this relation on every load of the entity, whether the caller needs it or not. Leave it out and populate the relation on the queries that need it: em.find(Order, where, { populate: ['customer'] }). An exception fits only for a small lookup relation that every read needs.
  - An include in the defaultScope joins these associations into every query of the model, whether the caller needs them or not. Put the include in a named scope (Order.scope('withCustomer')) or pass include on the queries that need it. An exception fits only for a small lookup relation that every read needs.

<a id="eslint-nitpicker-no-early-wait-on-started-work"></a>

### `eslint/nitpicker/no-early-wait-on-started-work`

Wait for work started earlier where its result is first used, not before independent work.

- **Labels:** performance
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/no-early-wait-on-started-work`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-early-wait-on-started-work","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `await {{task}}` waits here for work started earlier, but its result is first used after independent work that starts at `{{next}}`. While this waits, nothing else runs. Move the wait to where the result is first used, so that the independent work overlaps with the task. An exception fits only when the later work relies on the task having finished (shared state, a file or row the task writes, a required order).
- **See also:** [Java and Kotlin counterpart `EarlyWaitOnStartedWork`](java-pmd-nitpicker.md#pmd-earlywaitonstartedwork), [Python counterpart `early-wait-on-started-work`](python-nitpicker.md#python-rules-early-wait-on-started-work)

<a id="eslint-nitpicker-no-empty-every-signal"></a>

### `eslint/nitpicker/no-empty-every-signal`

Report every() over a list that can be empty used as an all-done signal.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-empty-every-signal`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-empty-every-signal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{list}}.every(...)` is true when `{{list}}` is empty, so this all-done signal fires when there are no items. Guard it with `{{list}}.length > 0 && {{list}}.every(...)`.

<a id="eslint-nitpicker-no-error-response-without-status"></a>

### `eslint/nitpicker/no-error-response-without-status`

Report a catch block of a request handler that answers with an error body and no status, which is sent as 200 OK.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-error-response-without-status`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-error-response-without-status","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This `catch` answers with an error body but gives no status, so the response is `200 OK`: the caller sees `response.ok`, a scheduler records the run as succeeded and nothing retries. Give the failure its status (`{ status: 500 }`, `res.status(500).json(...)`). When 200 is meant, for example so that a webhook sender stops retrying, write the status out (`{ status: 200 }`). An exception fits only when every caller reads the body and never the status.

<a id="eslint-nitpicker-no-expanding-replacement-string"></a>

### `eslint/nitpicker/no-expanding-replacement-string`

Disallow a non-constant replacement string in String replace and replaceAll, which expands $ patterns.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-expanding-replacement-string`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-expanding-replacement-string","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ method }}` reads `$&`, `$1`, `$$` and similar sequences in a replacement string, so a `$` in `{{ value }}` is expanded instead of inserted. Pass a function (`{{ method }}(pattern, () => {{ value }})`), or escape the dollars (`value.replace(/\$/g, '$$$$')`). A constant replacement that uses `$1` on purpose is fine.
- **See also:** [Java and Kotlin counterpart `ExpandingReplacement`](java-nitpicker.md#pmd-expandingreplacement), [Python counterpart `expanding-replacement`](python-nitpicker.md#python-rules-expanding-replacement), [Go counterpart `go-rules/expanding-replacement`](go-nitpicker.md#go-rules-expanding-replacement)

<a id="eslint-nitpicker-no-external-executables-in-unit-tests"></a>

### `eslint/nitpicker/no-external-executables-in-unit-tests`

Tests requiring external executables belong in the integration project.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-external-executables-in-unit-tests` and `coding-standards/nitpicker/no-external-executables-in-unit-tests`
- **Presets:** TypeScript
- **Analyzers:** `eslint-lint` and `coding-standards`
- **Scope:** The TypeScript preset only.
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-external-executables-in-unit-tests`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-external-executables-in-unit-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Tests requiring external executables belong in the integration project.

<a id="eslint-nitpicker-no-falsy-default"></a>

### `eslint/nitpicker/no-falsy-default`

Disallow replacing a falsy parameter with a default through || or a ternary.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/no-falsy-default`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-falsy-default`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-falsy-default","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ name }}` is replaced by the default whenever it is falsy, so `0`, `''` and `false` count as not given. Default only `undefined` with `??` (`limit ?? DEFAULT_LIMIT`), or test `limit === undefined`.
  - Default only `undefined` and `null` with `??`. Zero, the empty string and `false` then count as given.

<a id="eslint-nitpicker-no-falsy-error-check"></a>

### `eslint/nitpicker/no-falsy-error-check`

Report a caught error, rejection reason or error property tested by truthiness, or by typeof object without a null check.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-falsy-error-check`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-falsy-error-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` is a thrown or rejected value, and code can throw `undefined`, `null`, `0` or `''`, so testing it by truthiness treats that failure as no error. Track presence separately (a flag), test `!== undefined` when undefined means no error by contract, or use `'cause' in error`. An exception fits only when a falsy value must count as no error.
  - `typeof {{name}} === 'object'` is also true for `null`, so a thrown `null` passes as an object. Add `{{name}} !== null` to the test.

<a id="eslint-nitpicker-no-filtered-positional-pairing"></a>

### `eslint/nitpicker/no-filtered-positional-pairing`

Disallow pairing a filtered list by position with a list that was not filtered the same way.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-filtered-positional-pairing`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-filtered-positional-pairing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{filtered}}` leaves out entries (by a filter, or by a loop that skips some) before it is paired by position with another list that does not leave out the same ones, so after the first of them the positions no longer line up. Pair first and filter the pairs, or keep a placeholder for what is left out.
- **See also:** [Java and Kotlin counterpart `FilteredPositionalPairing`](java-pmd-nitpicker.md#pmd-filteredpositionalpairing), [Rust counterpart `no-filtered-positional-pairing`](rust-nitpicker.md#rust-rules-no-filtered-positional-pairing)

<a id="eslint-nitpicker-no-first-test-charged-setup"></a>

### `eslint/nitpicker/no-first-test-charged-setup`

"{{name}}" is memoized lazily at module level and filled by a call, so whichever test runs first pays for its setup, reports show that test as slow, and test order starts to matter. Compute it once in {{sharedSetupHook}} and let tests read it. An exception fits only when the setup is cheap or the lazy memo is intended.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-first-test-charged-setup`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-first-test-charged-setup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - "{{name}}" is memoized lazily at module level and filled by a call, so whichever test runs first pays for its setup, reports show that test as slow, and test order starts to matter. Compute it once in {{sharedSetupHook}} and let tests read it. An exception fits only when the setup is cheap or the lazy memo is intended.

<a id="eslint-nitpicker-no-fixed-port-in-tests"></a>

### `eslint/nitpicker/no-fixed-port-in-tests`

Start test servers on port 0 instead of a fixed port.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/no-fixed-port-in-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-fixed-port-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This test starts a server on port {{port}}, so it fails when that port is taken: by parallel test workers, a second run of the suite, a running app or a socket of the previous test still closing. Listen on port 0 and read the port the server got (`server.address().port`).

<a id="eslint-nitpicker-no-fixed-sleep-synchronization"></a>

### `eslint/nitpicker/no-fixed-sleep-synchronization`

Fixed sleeps are non-deterministic; wait on a condition with {{waitOnCondition}}. An exception fits only when a real wait is unavoidable.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-fixed-sleep-synchronization`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-fixed-sleep-synchronization","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Fixed sleeps are non-deterministic; wait on a condition with {{waitOnCondition}}. An exception fits only when a real wait is unavoidable.
  - Do not assert absence by letting a wait time out: `.rejects` passes only after the full timeout, so the test is slow and depends on the delay. Advance fake timers past the delay (`{{advanceFakeTime}}`) and assert absence at once, such as `expect(screen.queryByRole('tooltip')).toBeNull()`. An exception fits only when a real wait is unavoidable.
  - `waitForTimeout` sleeps on wall-clock time. Wait on a condition instead, such as `await expect(locator).toBeVisible()`. An exception fits only when a real wait is unavoidable.
  - `cy.wait(<number>)` sleeps on wall-clock time. Wait on a request alias (`cy.wait('@request')`) or retry an assertion (`cy.get(selector).should('be.visible')`). An exception fits only when a real wait is unavoidable.
- **See also:** [Java and Kotlin counterpart `FixedSleepInTest`](java-pmd-nitpicker.md#pmd-fixedsleepintest), [Python counterpart `sleep-in-test`](python-nitpicker.md#python-rules-sleep-in-test), [Go counterpart `go-rules/sleep-in-test`](go-nitpicker.md#go-rules-sleep-in-test), [Rust counterpart `no-sleep-before-assertion-in-tests`](rust-nitpicker.md#rust-rules-no-sleep-before-assertion-in-tests)

<a id="eslint-nitpicker-no-float-equality-in-tests"></a>

### `eslint/nitpicker/no-float-equality-in-tests`

Ban exact equality assertions against a non-integral float literal.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-float-equality-in-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-float-equality-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A float literal compared for exact equality fails on rounding error. Use `toBeCloseTo(0.1)`, `expect.closeTo(0.1)` inside the expected value, chai `closeTo`, or `assert.ok(Math.abs(actual - 0.1) < tolerance)`. An exception fits only when the value is exact by construction.

<a id="eslint-nitpicker-no-forwarding-method-alias"></a>

### `eslint/nitpicker/no-forwarding-method-alias`

Disallow a method that only forwards its parameters to another method of its class.

- **Labels:** simplification
- **Printed as:** `eslint-lint/nitpicker/no-forwarding-method-alias`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-forwarding-method-alias","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ name }}` only forwards its parameters to `{{ target }}` and has the same parameter and return types. Call `{{ target }}` directly and delete `{{ name }}`.
  - `{{ name }}` only forwards its parameters to `{{ target }}` and has the same parameter and return types. Rename `{{ target }}` to `{{ name }}` and delete the alias.

<a id="eslint-nitpicker-no-forwarding-wrapper"></a>

### `eslint/nitpicker/no-forwarding-wrapper`

Disallow a function that only forwards its parameters to another function.

- **Labels:** simplification
- **Printed as:** `eslint-lint/nitpicker/no-forwarding-wrapper`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-forwarding-wrapper`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-forwarding-wrapper","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ name }}` only forwards its parameters to `{{ target }}` and has the same parameter and return types. Delete it and export `{{ target }}` in its place with `export { {{ target }} as {{ exported }} }`, or call `{{ target }}` directly.
  - `{{ name }}` only forwards its parameters to `{{ target }}` and has the same parameter and return types. Call `{{ target }}` directly where `{{ name }}` is used and delete the wrapper.

<a id="eslint-nitpicker-no-full-list-for-early-answer"></a>

### `eslint/nitpicker/no-full-list-for-early-answer`

Report a list filtered, mapped or reversed to the end before a question that a few elements answer.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-full-list-for-early-answer`
- **Allowed form:** See the guide: [Strict preset guide](../typescript-strict-preset.md).
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-full-list-for-early-answer","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="eslint-nitpicker-no-generic-name"></a>

### `eslint/nitpicker/no-generic-name`

Disallow files, folders and types named utils, helpers, common, misc or manager.

- **Labels:** style, maintainability
- **Printed as:** `eslint-lint/nitpicker/no-generic-name`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-generic-name","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - File name "{{name}}" says nothing about what the file holds. Name it for what it does (`price-rounding.ts`), not utils, helpers, common, misc or manager. Pure logic shared between features goes in the shared folder under a name that says what it does. An exception fits only for a name a tool or framework requires.
  - Folder "{{name}}" says nothing about what its files hold. Name it for what they do, not utils, helpers, common, misc or manager. Pure logic shared between features goes in the shared folder under a name that says what it does. An exception fits only for a name a tool or framework requires.
  - Type name "{{name}}" says nothing about what it does. Name it for its job (`PriceRounder`, `OrderTotals`), not Utils, Helper, Manager, Common or Misc. Pure logic shared between features goes in the shared folder under a name that says what it does. An exception fits only for a name a tool or framework requires.

<a id="eslint-nitpicker-no-git-repository-per-test"></a>

### `eslint/nitpicker/no-git-repository-per-test`

Do not create a git repository in each test or beforeEach. Build a template repository once in {{sharedSetupHook}} and copy it per test with cpSync.

- **Labels:** tests, performance
- **Printed as:** `eslint-lint/nitpicker/no-git-repository-per-test`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-git-repository-per-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not create a git repository in each test or beforeEach. Build a template repository once in {{sharedSetupHook}} and copy it per test with cpSync.

<a id="eslint-nitpicker-no-growing-process-arguments"></a>

### `eslint/nitpicker/no-growing-process-arguments`

Disallow passing a list that grows with the project as process arguments.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-growing-process-arguments`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-growing-process-arguments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This spreads a file listing or glob result into the arguments of a child process. The operating system limits the command line (a few MiB on Linux, 32,767 characters on Windows), so the process does not start (E2BIG, "Argument list too long") once the project has enough files. Pass the list another way: an argument file (@args.txt for java, javac, tsc and many tools), standard input, a file-list option (--files-from), the CLASSPATH variable for a class path, or the list cut into chunks.
  - This joins a list that grows with the project (a class path, a path list, a file listing) into one argument of a child process. Linux limits a single argument to 128 KiB and Windows the whole command line to 32,767 characters, so the process does not start (E2BIG, "Argument list too long") once the project is large enough. Pass the list another way: an argument file (@args.txt for java, javac, tsc and many tools), standard input, a file-list option (--files-from), the CLASSPATH variable for a class path, or the list cut into chunks.
- **See also:** [Java and Kotlin counterpart `GrowingProcessArguments`](java-pmd-nitpicker.md#pmd-growingprocessarguments), [Python counterpart `growing-process-arguments`](python-nitpicker.md#python-rules-growing-process-arguments)

<a id="eslint-nitpicker-no-hand-quoted-generated-code"></a>

### `eslint/nitpicker/no-hand-quoted-generated-code`

Disallow placing a value between hand-written quotes in generated source code.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-hand-quoted-generated-code`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-hand-quoted-generated-code","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A quote, backslash or newline in a value between hand-written quotes in generated code breaks it. Write the value with `JSON.stringify(value)` in place of the quotes (`const x = ${JSON.stringify(name)}`).

<a id="eslint-nitpicker-no-handwritten-boundary-guard"></a>

### `eslint/nitpicker/no-handwritten-boundary-guard`

Require external data in adapters to be parsed with a schema instead of a hand-written type guard.

- **Labels:** maintainability, reliability
- **Printed as:** `eslint-lint/nitpicker/no-handwritten-boundary-guard`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-handwritten-boundary-guard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not hand-write a type guard for unknown input: parse it once at the boundary with {{phrase}} ({{example}}). A predicate over a union (`(result): result is Ok => result.kind === "ok"`) is fine. An exception fits only when the guard is genuinely needed.
  - Do not hand-narrow an `unknown` value with `typeof x === "object"` or `"key" in x`: parse it once at the boundary with {{phrase}} ({{example}}). A caught error is read with `error instanceof Error`. An exception fits only when the narrowing is genuinely needed.
  - This overload implementation returns unknown or any, which makes its overload signatures a cast. Return a typed value, or split it into separate functions. An exception fits only when it is deliberate.
  - Pass `JSON.parse(text)` straight into `{{call}}(...)` inside the same `try`. An exception fits only when the text is trusted and already typed.
  - Copy a value with `structuredClone(value)`, not `JSON.parse(JSON.stringify(value))`. An exception fits only when it is deliberate.

<a id="eslint-nitpicker-no-hardcoded-secret"></a>

### `eslint/nitpicker/no-hardcoded-secret`

Disallow secrets written into the source.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-hardcoded-secret`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-hardcoded-secret","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Read {{ name }} from the environment or a secrets manager and inject it: this value is a hardcoded secret.
  - Read it from the environment or a secrets manager: this string looks like a credential (access key, token, private key, or a password in a URL).

<a id="eslint-nitpicker-no-head-cut-error-output"></a>

### `eslint/nitpicker/no-head-cut-error-output`

Disallow keeping only the start of tool output in an error.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-head-cut-error-output`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-head-cut-error-output","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This keeps only the start of the output of a tool and puts it into an error. Build tools, compilers and test runners print the cause at the end (the failing task, the last "Caused by:", the summary), so the message keeps the banner and drops the reason. Keep the end (text.slice(-4000)), or the start and the end with a marker between them.
- **See also:** [Java and Kotlin counterpart `HeadCutErrorOutput`](java-pmd-nitpicker.md#pmd-headcuterroroutput), [Python counterpart `head-cut-error-output`](python-nitpicker.md#python-rules-head-cut-error-output)

<a id="eslint-nitpicker-no-host-port-colon-split"></a>

### `eslint/nitpicker/no-host-port-colon-split`

Disallow splitting a host or authority on ":" to get the host and the port.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-host-port-colon-split`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-host-port-colon-split","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not cut a host and port at `:`. An IPv6 literal (`[::1]:3000`) has colons of its own, so the host becomes `[` and the port is lost or wrong. Parse it with `new URL(`http://${host}`)` and read `hostname` and `port`, or cut after the closing bracket. A value that is known not to be an IPv6 address takes an exception.
- **See also:** [Java and Kotlin counterpart `HostPortColonSplit`](java-pmd-nitpicker.md#pmd-hostportcolonsplit), [Python counterpart `host-port-colon-split`](python-nitpicker.md#python-rules-host-port-colon-split), [Go counterpart `go-rules/host-port-colon-split`](go-nitpicker.md#go-rules-host-port-colon-split)

<a id="eslint-nitpicker-no-in-memory-query"></a>

### `eslint/nitpicker/no-in-memory-query`

Disallow loading query rows only to count, filter, sort or aggregate them in memory, when the database could.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-in-memory-query`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-in-memory-query`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-in-memory-query","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - These rows are loaded only to count them or to check that there are none. Ask the database instead: count (TypeORM, Prisma, Sequelize, MikroORM), exists or existsBy (TypeORM), findFirst (Prisma), or select({ value: count() }) in Drizzle. An exception fits only for a small fixed lookup list that is meant to be loaded whole.
  - These rows are loaded and then filtered on their columns in memory. Put the condition in the query: where (TypeORM, Prisma, Sequelize), the filter argument of MikroORM find, or .where() in Drizzle; for some, every or find, an exists, count or findFirst query. An exception fits only for a small fixed lookup list that is meant to be loaded whole.
  - These rows are sorted in memory by their columns. Sort in the query: order (TypeORM, Sequelize), orderBy (Prisma, MikroORM), or .orderBy() in Drizzle. An exception fits only for a small fixed lookup list that is meant to be loaded whole.
  - These rows are loaded only to sum, find the largest or smallest, or group them in memory. Let the database aggregate: sum, maximum or minimum (TypeORM), aggregate or groupBy (Prisma), sum, max, min or group (Sequelize), a query builder with groupBy (MikroORM), or sum(), max() and groupBy() in Drizzle. An exception fits only for a small fixed lookup list that is meant to be loaded whole.
  - Count the rows in the database with {{method}} instead of loading them.
- **See also:** [Java and Kotlin counterpart `SpringDataFilterInQuery`](java-pmd-nitpicker.md#pmd-springdatafilterinquery), [Python counterpart `in-memory-query`](python-nitpicker.md#python-rules-in-memory-query)

<a id="eslint-nitpicker-no-in-presence-check"></a>

### `eslint/nitpicker/no-in-presence-check`

Disallow 'key' in object as a presence check where the key can hold undefined.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-in-presence-check`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-in-presence-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `'{{key}}' in {{object}}` is true when the key exists with the value `undefined`, and this type allows that. Test `{{object}}.{{key}} !== undefined` (or `!= null`), or add `Object.hasOwn({{object}}, '{{key}}') && ...` when both are meant.

<a id="eslint-nitpicker-no-incomplete-cache-key"></a>

### `eslint/nitpicker/no-incomplete-cache-key`

Report a cache or query key that leaves out an input the cached value depends on.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-incomplete-cache-key`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-incomplete-cache-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The queryKey does not name {{names}}, which the queryFn reads, so queries that differ in it share one cache entry and show each other's data. Add {{names}} to the key array, or move it out of the function if it never changes.
  - The cache key does not use {{names}}, but the value stored under it depends on it, so calls that differ in it get each other's result. Add {{names}} to the key, or leave it out of the computation.

<a id="eslint-nitpicker-no-incomplete-escaping"></a>

### `eslint/nitpicker/no-incomplete-escaping`

Disallow replace chains that escape a quote without escaping the backslash itself.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-incomplete-escaping`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-incomplete-escaping","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This `replace` adds a backslash before a character but nothing escapes the backslash itself, so a value holding `\` round-trips wrong. Match both in one pattern: `value.replace(/[\\"]/g, (c) => `\\${c}`)`.
  - This chain unescapes one sequence at a time and handles `\\` in a separate step, so the order decides the result. Decode in one pass: `text.replace(/\\(["'nt\\])/g, (_, c) => table[c])`.

<a id="eslint-nitpicker-no-inconsistent-comparator"></a>

### `eslint/nitpicker/no-inconsistent-comparator`

Report sort comparators that never return 0 or return one value for both orders of two items.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-inconsistent-comparator`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-inconsistent-comparator","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This comparator never returns 0, so equal items swap places and the result depends on the engine. Return `a - b`, `a.localeCompare(b)` or `0` when the keys are equal.
  - This branch returns the same value when `a` is missing and when `b` is missing, so the order depends on which one the engine passes first. Handle each side on its own: `a` missing sorts first, `b` missing sorts last.
  - This comparator can return the same sign for `(a, b)` and for `(b, a)`, so the order depends on which one the engine passes first. Return opposite signs for the two orders, and 0 when the items are equal.

<a id="eslint-nitpicker-no-index-bound-off-by-one"></a>

### `eslint/nitpicker/no-index-bound-off-by-one`

Do not let an index equal to the length pass a bounds check before a read.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-index-bound-off-by-one`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-index-bound-off-by-one","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{text}}` lets `{{index}} == {{owner}}.length` through, and `{{owner}}[{{index}}]` is then past the end; reject with `>=` (`>` is right only for an insertion position).
  - `{{text}}` accepts `{{index}} == {{owner}}.length`, and `{{owner}}[{{index}}]` is then past the end; accept with `<` (`<=` is right only for an insertion position).
- **See also:** [Java and Kotlin counterpart `IndexBoundOffByOne`](java-nitpicker.md#pmd-indexboundoffbyone), [Python counterpart `index-bound-off-by-one`](python-nitpicker.md#python-rules-index-bound-off-by-one), [Go counterpart `go-rules/index-bound-off-by-one`](go-nitpicker.md#go-rules-index-bound-off-by-one)

<a id="eslint-nitpicker-no-inherited-git-environment"></a>

### `eslint/nitpicker/no-inherited-git-environment`

Disallow running git in another folder with the inherited git variables.

- **Labels:** tests, bug
- **Printed as:** `eslint-lint/nitpicker/no-inherited-git-environment`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-inherited-git-environment","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This runs git in another folder with the inherited environment. Under a git hook, or in any shell that sets GIT_DIR or GIT_INDEX_FILE, git ignores the folder and writes to that repository instead. Pass an env without git's variables, for example the environment with every name that starts with GIT\_ removed.
- **See also:** [Java and Kotlin counterpart `GitWithInheritedEnvironmentInTest`](java-pmd-nitpicker.md#pmd-gitwithinheritedenvironmentintest), [Rust counterpart `no-inherited-git-environment-in-tests`](rust-nitpicker.md#rust-rules-no-inherited-git-environment-in-tests)

<a id="eslint-nitpicker-no-internal-module-mocks"></a>

### `eslint/nitpicker/no-internal-module-mocks`

Inject the dependency instead of replacing internal production module {{source}}. An exception fits only when injection is not possible.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-internal-module-mocks` and `coding-standards/nitpicker/no-internal-module-mocks`
- **Analyzers:** `eslint-lint` and `coding-standards`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-internal-module-mocks","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Inject the dependency instead of replacing internal production module {{source}}. An exception fits only when injection is not possible.
  - Inject the dependency instead of replacing a function of internal production module {{source}} with a spy or stub. An exception fits only when injection is not possible.
- **See also:** [Java and Kotlin counterpart `StaticMockOfProjectType`](java-pmd-nitpicker.md#pmd-staticmockofprojecttype), [Python counterpart `internal-module-patch`](python-nitpicker.md#python-rules-internal-module-patch)

<a id="eslint-nitpicker-no-interpolated-log-message"></a>

### `eslint/nitpicker/no-interpolated-log-message`

Report pino, bunyan and winston messages built from runtime values.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-interpolated-log-message`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-interpolated-log-message","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The {{library}} message is built from runtime values, so every message differs and the values cannot be searched. Pass them as fields and keep the message constant: log.info({ orderId }, 'loaded order').
  - The winston message is built from runtime values, so every message differs and the values cannot be searched. Pass them as metadata and keep the message constant: logger.info('loaded order', { orderId }).
- **See also:** [Java and Kotlin counterpart `LogStringConcatenation`](java-pmd-nitpicker.md#pmd-logstringconcatenation)

<a id="eslint-nitpicker-no-interval-polling-in-tests"></a>

### `eslint/nitpicker/no-interval-polling-in-tests`

Prefer {{pollInstead}} over setInterval polling in tests.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-interval-polling-in-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-interval-polling-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Prefer {{pollInstead}} over setInterval polling in tests.

<a id="eslint-nitpicker-no-io-in-loop"></a>

### `eslint/nitpicker/no-io-in-loop`

Do not run a database query or a remote request once per loop item.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-io-in-loop`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-io-in-loop`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-io-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This runs {{callee}} once per item of a loop, one query per item. Fetch or write them in one query: {{form}}, run before the loop. Paging, cursor and retry loops are fine, and so is a call that takes a whole chunk of the items. An exception fits only when a call per item is intended (a store with no batch form).
  - This runs {{callee}} once per item of a loop, and the call already takes a set of keys, so the cost is the number of iterations of the outer loop. Keep that loop small and bounded (a few workspaces or pages), or collect the keys of all its items and run one such call after it. Paging, cursor and retry loops are fine, and so is a call that takes a whole chunk of the items.
  - This runs {{callee}} once per item of a loop, and its key is a foreign key of a row the loop already holds. Load the related rows with the query that loaded those rows (`relations`, `include` or a join), or fetch all the keys at once before the loop. Paging, cursor and retry loops are fine, and so is a call that takes a whole chunk of the items. An exception fits only when a call per item is intended (a store with no batch form).
  - This runs {{callee}} once per item of a loop, and its key comes from the previous iteration: the calls depend on each other and cannot be batched, so a call per item is expected. If the chain is long, look for one recursive query or endpoint that returns it whole.
  - This runs {{callee}} once per item of a loop, one round trip per item. Fetch or write them in one round trip: `mget`/`mset`/`hmget`, or queue the commands on `pipeline()` (or `multi()`) and `exec()` it once after the loop. Paging, cursor and retry loops are fine, and so is a call that takes a whole chunk of the items. An exception fits only when a call per item is intended (a command with no multi-key form).
  - This runs {{callee}} once per item inside a concurrent `Promise.all`: running them concurrently still sends one query per item. Fetch or write them in one query: {{form}}, run before the loop. An exception fits only when a call per item is intended (a store with no batch form).
  - This calls {{callee}} once per item of a loop, one request after another. Use the API's batch endpoint when it has one; otherwise run the requests with bounded concurrency: `p-limit`, `p-map` with `{ concurrency }`, or `Promise.all` over fixed-size chunks. Paging, cursor and retry loops are fine, and so is a call that takes a whole chunk of the items. An exception fits only when a call per item is intended (an API with no batch form and a rate limit).
  - Load the rows with one query per 500 keys before the loop, and read them from a `Map` in it. Keys that repeat share one row object: do not change it. The rows are read before the loop starts, so a row that changes while the loop runs is no longer seen.
  - Load the rows of all the keys with one query per 500 keys before the loop, group them in a `Map`, and read each group from it. Keys that repeat share one array: do not change it. The rows are read before the loop starts, so a row that changes while the loop runs is no longer seen.
  - Read the values with one `mget` per 500 keys before the loop, and look each one up in a `Map` in it. The values are read before the loop starts, so a key that changes while the loop runs is no longer seen. A key that holds a value of another type makes `get` throw, but `mget` returns `null` for it.
  - Run the statement once per 500 keys instead of once per item. A chunk now succeeds or fails as a whole, and a column that the database sets on write (such as an update date) gets one value for the chunk. Entity listeners and subscribers run once per statement instead of once per item.
  - Insert the rows 100 at a time with one statement instead of one statement per item. A row that fails now fails its whole chunk, and the result of each insert is no longer available.

<a id="eslint-nitpicker-no-key-list-lookup"></a>

### `eslint/nitpicker/no-key-list-lookup`

Report every key of an object, map or set listed on each pass to test for one.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-key-list-lookup`
- **Allowed form:** See the guide: [Strict preset guide](../typescript-strict-preset.md).
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-key-list-lookup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="eslint-nitpicker-no-keyword-regex-over-source"></a>

### `eslint/nitpicker/no-keyword-regex-over-source`

Disallow matching a language keyword with a regex over raw source text.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-keyword-regex-over-source`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-keyword-regex-over-source","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This matches a keyword of a programming language with a regular expression over raw source text, so comments, strings and text blocks match as well ("in this case" matches case). Use a parser or a tokenizer, or strip comments and strings first (and add a call such as stripComments to this function).
- **See also:** [Java and Kotlin counterpart `KeywordRegexOverSource`](java-pmd-nitpicker.md#pmd-keywordregexoversource)

<a id="eslint-nitpicker-no-known-value-widening"></a>

### `eslint/nitpicker/no-known-value-widening`

Do not widen a value whose type is known to unknown, object or an open dictionary.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-known-value-widening`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-known-value-widening","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` is annotated `{{annotation}}`, an open dictionary, although every key is written here, so each read loses the known keys and value types. Drop the annotation and let TypeScript infer the type, or check the value with `satisfies {{annotation}}`. An exception fits only when keys are added later.
  - `{{name}}` is annotated `{{annotation}}` although the type of its value is known, so every use needs a cast or a guard to get the type back. Drop the annotation and let TypeScript infer the type, or check the value with `satisfies` against the wider type. An exception fits only when the value is genuinely opaque to this code.
  - `{{argument}}` is already a `{{type}}`, so `{{predicate}}` checks a value whose type TypeScript knows. Call the `unknown` type predicate where the value arrives unparsed (a request body, `JSON.parse`, a message) and pass the typed value on from there.

<a id="eslint-nitpicker-no-lazy-relation-in-loop"></a>

### `eslint/nitpicker/no-lazy-relation-in-loop`

Do not load a lazy relation once per item of a query result.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-lazy-relation-in-loop`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-lazy-relation-in-loop`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-lazy-relation-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{entity}}.{{relation}}` is a lazy relation: awaiting it for each item loaded by `{{origin}}` runs one more query per item. Fetch it in that query: name it in `relations` (`relations: { {{relation}}: true }`) or join it with `leftJoinAndSelect`. An exception fits only when the loop reads it for a few items at most.
  - `{{helper}}` receives each item loaded by `{{origin}}` and awaits `{{access}}`, the lazy relation `{{entity}}.{{relation}}`: one more query per item. Fetch it in that query: name it in `relations` (`relations: { {{relation}}: true }`) or join it with `leftJoinAndSelect`. An exception fits only when the loop passes a few items at most.
  - Load `{{relation}}` in the query that loads the items, with `relations`.

<a id="eslint-nitpicker-no-listen-on-all-interfaces"></a>

### `eslint/nitpicker/no-listen-on-all-interfaces`

Report a local callback or companion server that listens without a host.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-listen-on-all-interfaces`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-listen-on-all-interfaces","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `listen` without a host binds every network interface, so this local server and what it receives (a sign-in code, a local API) is reachable from the network. Pass the loopback host: `server.listen(port, '127.0.0.1', callback)`.

<a id="eslint-nitpicker-no-listing-order-in-assertions"></a>

### `eslint/nitpicker/no-listing-order-in-assertions`

Sort directory listings and glob results before comparing them with an ordered list.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/no-listing-order-in-assertions`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-listing-order-in-assertions","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Directory listings and glob results come in the order the file system returns, which differs between file systems and machines, so this ordered comparison passes on one and fails on another. Sort the result first (`.sort()` or `.toSorted()`), or compare without order (`expect.arrayContaining` with a length check, or a `Set`).

<a id="eslint-nitpicker-no-loaded-rows-saved-back"></a>

### `eslint/nitpicker/no-loaded-rows-saved-back`

Disallow loading query rows only to change or delete every one of them the same way, when one statement would do.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-loaded-rows-saved-back`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-loaded-rows-saved-back","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - These rows are loaded only to be changed the same way and written back. Update them in one statement: update(criteria, values) (TypeORM), updateMany (Prisma), Model.update(values, { where }) (Sequelize), nativeUpdate (MikroORM), or update().set().where() (Drizzle). An exception fits only when the model has hooks, subscribers, a version column or a cascade that a bulk statement skips.
  - These rows are loaded only to be deleted. Delete them in one statement: delete(criteria) (TypeORM), deleteMany (Prisma), destroy({ where }) (Sequelize), nativeDelete (MikroORM), or delete().where() (Drizzle). An exception fits only when the model has hooks, subscribers, a version column or a cascade that a bulk statement skips.

<a id="eslint-nitpicker-no-local-time-zone"></a>

### `eslint/nitpicker/no-local-time-zone`

Disallow dates computed or formatted in the server's local time zone.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/no-local-time-zone`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-local-time-zone","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ name }}()` uses the server's local time zone, so the result changes with the server's `TZ`. Use `{{ utc }}()`, or compute in an explicit zone (luxon `DateTime.fromJSDate(date, { zone })`).
  - `{{ name }}()` is the offset of the server's local time zone, so the result changes with the server's `TZ`. Take the offset of an explicit zone (luxon `DateTime.now().setZone(zone).offset`).
  - `{{ name }}()` prints the date in the server's local time zone, so the result changes with the server's `TZ`. Use `toISOString()`, or `Intl.DateTimeFormat` with a `timeZone`.
  - `{{ name }}` without a `timeZone` option formats in the server's local time zone, so the result changes with the server's `TZ`. Pass the zone: `date.{{ name }}('en-US', { timeZone: 'UTC' })`, or the user's zone.
  - `Intl.DateTimeFormat` without a `timeZone` option formats in the server's local time zone, so the result changes with the server's `TZ`. Pass the zone: `new Intl.DateTimeFormat('en-US', { timeZone: 'UTC' })`, or the user's zone.
  - `Intl.DateTimeFormat().resolvedOptions().timeZone` is the server's own zone, so the result changes with the server's `TZ`. Use a configured zone name or `'UTC'`.
  - `new Date(year, month, ...)` builds the date in the server's local time zone, so the result changes with the server's `TZ`. Use `new Date(Date.UTC(year, month, ...))`.
  - This date-time text has no offset, so it is read in the server's local time zone and the result changes with the server's `TZ`. Add `Z` or an offset (`'2024-01-01T10:00:00Z'`), or parse it in an explicit zone (luxon `DateTime.fromISO(text, { zone })`).
  - luxon `{{ name }}` without a `zone` option uses the server's local time zone, so the result changes with the server's `TZ`. Pass `{ zone: 'utc' }` (or the user's zone), chain `.setZone(zone)`, or use `DateTime.utc()`.
  - date-fns `{{ name }}` works in the server's local time zone, so the result changes with the server's `TZ`. Pass the zone with `{ in: tz('UTC') }` from `@date-fns/tz`, or use `formatInTimeZone` from `date-fns-tz`.
  - `{{ name }}` builds a date in the server's local time zone, so the result changes with the server's `TZ`. Chain `.utc()` or `.tz(zone)` before calendar methods like `format`, `startOf` or `add`, or start from `.utc(...)`.

<a id="eslint-nitpicker-no-log-and-rethrow"></a>

### `eslint/nitpicker/no-log-and-rethrow`

Do not log a caught failure at warn or error level and then throw it again.

- **Labels:** maintainability
- **Printed as:** `eslint-errors/nitpicker/no-log-and-rethrow`
- **Analyzers:** `eslint-errors`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-log-and-rethrow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This catch logs the failure and then throws it, so one failure is reported twice: here and again where it is finally handled, and the log shows an error even when a caller handles it on purpose. Log it once: throw with the cause and let the handler that deals with it log it, or log it here and handle it (a fallback or an error response) without throwing. A debug or trace log is fine.

<a id="eslint-nitpicker-no-lookup-as-presence"></a>

### `eslint/nitpicker/no-lookup-as-presence`

Disallow deciding from a stored Map value or record value whether its key is present.

- **Labels:** bug, performance
- **Printed as:** `eslint-lint/nitpicker/no-lookup-as-presence`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-lookup-as-presence","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{map}}.get({{key}})` is tested by its value to decide whether the key is stored, but this map can hold an empty value, which reads as missing and is computed again. Test the key with `has`, then store with `set` when it is missing.
  - A record whose values are `unknown` can store `undefined`, so `record[key] !== undefined` cannot tell a missing key from a stored `undefined`. Test the key with `key in record` or `Object.hasOwn(record, key)`.

<a id="eslint-nitpicker-no-lookup-per-element"></a>

### `eslint/nitpicker/no-lookup-per-element`

Do not look up a database row or remote resource once per element of an RxJS pipeline.

- **Labels:** performance, async
- **Printed as:** `eslint-lint/nitpicker/no-lookup-per-element`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-lookup-per-element","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{operator}}` runs {{callee}} once for every element of `{{collection}}`: N elements make N queries or requests, with or without a concurrency limit. Fetch them in one batched query (`findByIds`, `WHERE id IN (...)`, a batch endpoint) before the pipeline and join the rows to the elements in memory. An exception fits only when the collection is always tiny.

<a id="eslint-nitpicker-no-loop-invariant-copy"></a>

### `eslint/nitpicker/no-loop-invariant-copy`

Disallow storing a full copy of a value that does not change in a loop on every pass of it.

- **Labels:** performance
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/no-loop-invariant-copy`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-loop-invariant-copy","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{copy}}` stores a new full copy of `{{source}}` on every pass of this loop or callback, although `{{source}}` does not change in it, so memory grows with the number of passes times its size. Share one read-only value (a `readonly` array, one copy made before the loop) instead. The cost only matters when both the loop and `{{source}}` can be large.
- **See also:** [Java and Kotlin counterpart `LoopInvariantCopy`](java-pmd-nitpicker.md#pmd-loopinvariantcopy)

<a id="eslint-nitpicker-no-lossy-json-stringify"></a>

### `eslint/nitpicker/no-lossy-json-stringify`

Report JSON.stringify of a value whose type holds a bigint, Map, Set or RegExp.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-lossy-json-stringify`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-lossy-json-stringify","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - JSON.stringify gets a value whose type holds a {{kind}}: a bigint throws, and a Map, Set or RegExp becomes `{}`. Convert before the call (`String(id)`, `[...map]`, `Object.fromEntries(map)`), add `toJSON`, or pass a replacer.

<a id="eslint-nitpicker-no-lossy-utf8-decode"></a>

### `eslint/nitpicker/no-lossy-utf8-decode`

Disallow decoding bytes to text with silent replacement where the text is parsed, compared or written back.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-lossy-utf8-decode`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-lossy-utf8-decode","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `new TextDecoder()` without `fatal: true` replaces invalid UTF-8 with U+FFFD, so this text is parsed, compared or written from corrupted data with no error. Use `new TextDecoder('utf-8', { fatal: true })`.
  - This file is read as `utf8` and written back to the same path, so invalid UTF-8 becomes U+FFFD and bytes are lost. Decode the `Buffer` with `new TextDecoder('utf-8', { fatal: true })`.

<a id="eslint-nitpicker-no-magic-numbers"></a>

### `eslint/nitpicker/no-magic-numbers`

Disallow magic numbers.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-magic-numbers`
- **Allowed form:** See the tool's documentation: [Rule documentation](https://typescript-eslint.io/rules/no-magic-numbers).
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-magic-numbers","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Number constants declarations must use 'const'.
  - No magic number: {{raw}}. Name it with a module-level constant: `const SECONDS_PER_DAY = 24 * 60 * 60;` (-1, 0, 1, 2, 10, 100 and 1000, an HTTP status code such as `res.status(404)` and the digits of `toFixed(2)` are allowed). An exception fits only when the number is clear where it is.
- **See also:** [Rule documentation](https://typescript-eslint.io/rules/no-magic-numbers)

<a id="eslint-nitpicker-no-malformed-query-text"></a>

### `eslint/nitpicker/no-malformed-query-text`

Report query text that is malformed once its literal parts are joined.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-malformed-query-text`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-malformed-query-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{detail}}
- **See also:** [Java and Kotlin counterpart `MalformedQueryText`](java-nitpicker.md#pmd-malformedquerytext), [Python counterpart `malformed-query-text`](python-nitpicker.md#python-rules-malformed-query-text), [Go counterpart `go-rules/malformed-query-text`](go-nitpicker.md#go-rules-malformed-query-text)

<a id="eslint-nitpicker-no-managed-resource-construction-outside-composition-roots"></a>

### `eslint/nitpicker/no-managed-resource-construction-outside-composition-roots`

Keep managed resource construction in approved composition roots.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-managed-resource-construction-outside-composition-roots`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-managed-resource-construction-outside-composition-roots","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Construct {{name}} only in the composition root (src/main/composition-root.ts, main.ts or server.ts) and pass it in as a parameter. An exception fits only when it is a plain value, not a long-lived resource.
- **See also:** [Python counterpart `managed-resource-outside-composition-root`](python-nitpicker.md#python-rules-managed-resource-outside-composition-root)

<a id="eslint-nitpicker-no-many-to-many-cascade-remove"></a>

### `eslint/nitpicker/no-many-to-many-cascade-remove`

Disallow cascading removes on many-to-many relations (TypeORM and MikroORM).

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-many-to-many-cascade-remove`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-many-to-many-cascade-remove","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A cascade that removes (cascade: true, 'remove' or 'soft-remove') on a many-to-many relation removes the related rows when one owner is removed, although other owners still share them. Cascade only ['insert', 'update']; removing the owner already deletes its join rows (the join table's onDelete: 'CASCADE', the default).
  - Cascade.ALL or Cascade.REMOVE on a many-to-many relation removes the related rows when one owner is removed, although other owners still share them. Cascade only [Cascade.PERSIST]; removing the owner already deletes its pivot rows.

<a id="eslint-nitpicker-no-mapped-copy-for-single-pass"></a>

### `eslint/nitpicker/no-mapped-copy-for-single-pass`

Disallow mapping a list that grows with the input into a new array that is only walked once.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-mapped-copy-for-single-pass`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-mapped-copy-for-single-pass","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This maps or filters a list that grows with the input into a new array only to hand it to a function that walks it once. The new array and every object in it stay alive next to the original until the walk ends, and survive long enough to reach the old generation. Map each item as it is consumed instead: a generator (function\* over the list that yields the mapped item) or the mapping inside the loop.

<a id="eslint-nitpicker-no-mismatched-precondition-message"></a>

### `eslint/nitpicker/no-mismatched-precondition-message`

Name the checked value in a precondition message.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-mismatched-precondition-message`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-mismatched-precondition-message","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The check is on `{{checked}}` but its message names `{{named}}`, so a failure points at the wrong value. Check `{{named}}`, or change the message to name `{{checked}}`.
- **See also:** [Java and Kotlin counterpart `PreconditionMessageNamesOtherValue`](java-nitpicker.md#pmd-preconditionmessagenamesothervalue), [Python counterpart `precondition-message-names-other-value`](python-nitpicker.md#python-rules-precondition-message-names-other-value), [Go counterpart `go-rules/precondition-message-names-other-value`](go-nitpicker.md#go-rules-precondition-message-names-other-value)

<a id="eslint-nitpicker-no-misplaced-middleware"></a>

### `eslint/nitpicker/no-misplaced-middleware`

Register Express middleware where it takes effect.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-misplaced-middleware`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-misplaced-middleware","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Express runs handlers in registration order: what is registered on line {{line}} reads `req.body` before this parser has run, so it sees `undefined`. Register the parser first.
  - This error handler is registered before the routes, so errors from the routes after it never reach it and Express answers them itself. Register it after the routes.
  - Express tells an error handler apart by its four parameters. With three it is ordinary middleware: errors skip it, and the first parameter receives the request. Add `next` as the fourth.

<a id="eslint-nitpicker-no-mocking-subject-under-test"></a>

### `eslint/nitpicker/no-mocking-subject-under-test`

Prevent a test from mocking the production module it imports as its subject.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-mocking-subject-under-test`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-mocking-subject-under-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not mock the production subject {{source}}.

<a id="eslint-nitpicker-no-module-level-let"></a>

### `eslint/nitpicker/no-module-level-let`

Ban module-level let, which is hidden mutable module state.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-module-level-let`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-module-level-let","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Use 'const' instead of module-level 'let'. Keep state in a parameter or in an object constructed in the composition root and passed in.

<a id="eslint-nitpicker-no-module-level-mutable-state"></a>

### `eslint/nitpicker/no-module-level-mutable-state`

Disallow module-level collections and objects that the module mutates.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-module-level-mutable-state`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-module-level-mutable-state","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Module-level '{{name}}' is mutated, which is hidden shared state. Build a lookup table inside a function and return it, create shared state in the composition root and pass it in, or return a new value instead of mutating. An exception fits only when it is a deliberate per-process singleton.
  - Module-level '{{name}}' is an exported mutable collection that any importer can change. If importers only read it, annotate it with a readonly type (`ReadonlySet<T>`, `ReadonlyMap<K, V>`, `readonly number[]`); otherwise build it inside a function and return it, or create it in the composition root and pass it in. An exception fits only when it is a deliberate per-process singleton.

<a id="eslint-nitpicker-no-moving-image-in-tests"></a>

### `eslint/nitpicker/no-moving-image-in-tests`

Pin the version of a container image that a test starts.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/no-moving-image-in-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-moving-image-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This test starts a container image with no fixed version: the name has no tag or ends in :latest, so the registry decides which version runs, and the same commit starts passing or failing when a new one is published. Name the version you test against, such as postgres:17.2, or pin the digest.

<a id="eslint-nitpicker-no-multiple-collection-joins"></a>

### `eslint/nitpicker/no-multiple-collection-joins`

Disallow joining two or more to-many relations into one query (TypeORM relations and joins, Sequelize include, MikroORM joined populate).

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-multiple-collection-joins`
- **Library versions:** `@mikro-orm/core` `>=6.0.0 <7.0.0`: a find without a strategy joins every populated collection into one query (5 and 7 load each collection in its own query).
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-multiple-collection-joins`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-multiple-collection-joins","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{first}} and {{second}} are both to-many relations joined into one query, so the database returns every {{first}} row once for each {{second}} row. Load the collections in separate queries: relationLoadStrategy: 'query' in the find options, or one find per collection in Promise.all. An exception fits only when both relations are known to stay small.
  - {{first}} and {{second}} are both to-many relations joined into one query, so the database returns every {{first}} row once for each {{second}} row. Load the collections in separate queries: separate: true on the hasMany include, or one query per collection in Promise.all. An exception fits only when both relations are known to stay small.
  - {{first}} and {{second}} are both to-many relations joined into one query, so the database returns every {{first}} row once for each {{second}} row. Load the collections in separate queries: strategy: 'select-in' (LoadStrategy.SELECT_IN) on this find, or one populate per collection. An exception fits only when both relations are known to stay small.
  - Load the relations with one query each: set relationLoadStrategy to 'query'. The queries do not share a snapshot unless they run in a transaction.
  - Load the collections with one query each: set strategy to 'select-in'. The queries do not share a snapshot unless they run in a transaction.
  - Load the collections with one query each: set separate: true on the hasMany includes after the first. The queries do not share a snapshot unless they run in a transaction.
- **See also:** [Java and Kotlin counterpart `JpaMultipleCollectionFetch`](java-pmd-nitpicker.md#pmd-jpamultiplecollectionfetch), [Python counterpart `multiple-collection-joins`](python-nitpicker.md#python-rules-multiple-collection-joins)

<a id="eslint-nitpicker-no-mutating-method-in-domain"></a>

### `eslint/nitpicker/no-mutating-method-in-domain`

Disallow mutating methods of arrays, Set, Map, Date, typed arrays, Buffer and URLSearchParams in domain code.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-mutating-method-in-domain`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-mutating-method-in-domain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - domain/ code does not mutate values, and {{owner}}.{{method}} changes the value it is called on: build a new value instead, e.g. new Set([...set, x]), new Map([...map, [key, value]]), new Map(xs.map((x) => [x.id, x] as const)) or new Date(ms + delta).
- **See also:** [Java and Kotlin counterpart `MutatingMethodInDomain`](java-nitpicker.md#pmd-mutatingmethodindomain), [Python counterpart `mutating-method-in-domain`](python-nitpicker.md#python-rules-mutating-method-in-domain), [Go counterpart `go-rules/mutating-method-in-domain`](go-nitpicker.md#go-rules-mutating-method-in-domain)

<a id="eslint-nitpicker-no-nan-only-check"></a>

### `eslint/nitpicker/no-nan-only-check`

Check a parsed or computed number with isFinite, not only isNaN.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-nan-only-check`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-nan-only-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `isNaN` lets `Infinity` and `-Infinity` through (`Number("1e309")`, `x / 0` and `Number("Infinity")` all pass it), so the value goes on as a limit, an amount or `null` in JSON; check `Number.isFinite({{name}})` instead.
- **See also:** [Java and Kotlin counterpart `NanOnlyGuard`](java-nitpicker.md#pmd-nanonlyguard), [Python counterpart `nan-only-guard`](python-nitpicker.md#python-rules-nan-only-guard), [Go counterpart `go-rules/nan-only-guard`](go-nitpicker.md#go-rules-nan-only-guard)

<a id="eslint-nitpicker-no-negative-count"></a>

### `eslint/nitpicker/no-negative-count`

Do not pass a subtraction to repeat or Array without a non-negative guard.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-negative-count`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-negative-count","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{sink}}` throws a `RangeError` for a negative count, and `{{text}}` is negative when the right side is larger; use `Math.max(0, {{text}})`, or guard it with a comparison first.
- **See also:** [Java and Kotlin counterpart `NegativeCountArgument`](java-nitpicker.md#pmd-negativecountargument), [Go counterpart `go-rules/negative-count`](go-nitpicker.md#go-rules-negative-count)

<a id="eslint-nitpicker-no-nested-client-retry"></a>

### `eslint/nitpicker/no-nested-client-retry`

Do not retry a client call that the client already retries.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-nested-client-retry`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-nested-client-retry","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` already retries rate limits, server errors and lost connections by default ({{attempts}}), and {{outer}} repeats failures that are left after those, so a service that is failing gets several times the requests. Let one layer retry: remove the outer retry and set `{{option}}` on the client, which also honours the wait the service asks for, or build the client with `{{off}}` when the outer retry has to stay.

<a id="eslint-nitpicker-no-newline-only-line-split"></a>

### `eslint/nitpicker/no-newline-only-line-split`

Require text read from a file or a comment to be split on every line terminator.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-newline-only-line-split`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-newline-only-line-split","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Split on every line terminator: `text.split(/\r\n|\r|\n/)` (`/\r?\n/` when only CRLF and LF matter), or normalise the line endings once where the file is read. Splitting only on `"\n"` leaves a `\r` on every line of a CRLF file, so comparisons, regular expressions and code frames are off, and text that uses `\r` is not split at all. Text the program generated itself is fine.
- **See also:** [Java and Kotlin counterpart `NewlineOnlyLineSplit`](java-pmd-nitpicker.md#pmd-newlineonlylinesplit), [Go counterpart `go-rules/newline-only-line-split`](go-nitpicker.md#go-rules-newline-only-line-split)

<a id="eslint-nitpicker-no-node-process-per-test"></a>

### `eslint/nitpicker/no-node-process-per-test`

Do not start a Node process (process.execPath, node, npx or a node_modules/.bin script) from a test or beforeEach. Import the function and call it in-process; start the application as a process only through the AppProcess harness in the test fixtures. An exception fits only when this test checks the process boundary itself (exit codes, signals, stdout).

- **Labels:** tests, performance
- **Printed as:** `eslint-lint/nitpicker/no-node-process-per-test`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-node-process-per-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not start a Node process (process.execPath, node, npx or a node_modules/.bin script) from a test or beforeEach. Import the function and call it in-process; start the application as a process only through the AppProcess harness in the test fixtures. An exception fits only when this test checks the process boundary itself (exit codes, signals, stdout).

<a id="eslint-nitpicker-no-non-latin1-header-value"></a>

### `eslint/nitpicker/no-non-latin1-header-value`

Disallow HTTP header values built from paths, user names or serialized data without encoding.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-non-latin1-header-value`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-non-latin1-header-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Header values throw for a character above U+00FF, so a file path, route, user name or JSON with non-English text fails. Encode the value (`encodeURIComponent`, `encodeURI` or base64) and decode it on the other side.

<a id="eslint-nitpicker-no-null"></a>

### `eslint/nitpicker/no-null`

Disallow null outside the allowed library forms.

- **Labels:** style
- **Printed as:** `eslint-lint/nitpicker/no-null`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-null","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Use `undefined` for an absent value, and an optional field or parameter (`value?: T`) where it may be missing. `null` is only for strict comparison with a library value and as a value in the data passed to `JSON.stringify` (an object field, an array element, or its replacer argument), where it is the JSON value for nothing. An exception fits only when a framework or library requires it.
  - Use `undefined` for an absent value, and an optional field or parameter (`value?: T`) where it may be missing. `null` is only for strict comparison with a library value and as a value in the data passed to `JSON.stringify` (an object field, an array element, or its replacer argument), where it is the JSON value for nothing. An exception fits only when a framework or library requires it. Type it as optional with `undefined`.

<a id="eslint-nitpicker-no-null-branch-fall-through"></a>

### `eslint/nitpicker/no-null-branch-fall-through`

Do not let a null branch fall through to code that uses the same value.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-null-branch-fall-through`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-null-branch-fall-through","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The null branch handles `{{name}}` and then falls through to `{{use}}`, which uses `{{name}}`; add `return` (or an `else`) so the null case is handled once.
- **See also:** [Java and Kotlin counterpart `NullBranchFallThrough`](java-nitpicker.md#pmd-nullbranchfallthrough), [Python counterpart `null-branch-fall-through`](python-nitpicker.md#python-rules-null-branch-fall-through), [Go counterpart `go-rules/nil-branch-fall-through`](go-nitpicker.md#go-rules-nil-branch-fall-through)

<a id="eslint-nitpicker-no-operand-depth-recursion"></a>

### `eslint/nitpicker/no-operand-depth-recursion`

Disallow recursion into both operands of a node with no depth limit, whose depth follows the input.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-operand-depth-recursion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-operand-depth-recursion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - '{{name}}' calls itself on both operands of its input expression, so the call stack grows with the length of an operand chain. Generated code (a string of thousands of `+` operands, a long `else if` ladder, a builder chain) nests far deeper than hand-written tests, and the walk ends in a stack overflow that no caller catches. Walk the left-leaning chain in a loop and recurse only into the right operand, use an explicit stack, or pass a depth and stop with an ordinary error past a limit.
- **See also:** [Java and Kotlin counterpart `OperandDepthRecursion`](java-pmd-nitpicker.md#pmd-operanddepthrecursion)

<a id="eslint-nitpicker-no-operand-slip"></a>

### `eslint/nitpicker/no-operand-slip`

Disallow the same operand on both sides of an operator and comparisons that contradict or repeat each other.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-operand-slip`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-operand-slip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{operand}}` is on both sides of `{{operator}}`. One side was probably copied: fix the operand that was meant to differ.
  - `{{operand}}` is compared with itself. To test for NaN, write `Number.isNaN({{operand}})`. One side was probably copied: fix the operand that was meant to differ.
  - `{{operand}}` appears twice in this `{{operator}}` chain. One side was probably copied: fix the operand that was meant to differ.
  - These comparisons of one value cannot both hold, so this `&&` is always false. Fix the constant or operator that was copied.
  - Together these comparisons of one value always hold, so this `||` is always true. Fix the constant or operator that was copied.
  - `{{redundant}}` already follows from `{{deciding}}`, so it checks nothing. Remove it, or fix its constant or operator.
  - `{{redundant}}` adds nothing: `{{deciding}}` holds whenever it does. Remove it, or fix its constant or operator.
  - `{{operator}} 0` erases `{{operand}}`: the result is 0 whatever it holds (or -0 or NaN with `*`). Write the value meant, or fix the operand.
  - `{{target}} {{operator}}=` already applies `{{target}}`, and the right side uses it again. Drop `{{target}}` from the right side, or write `{{target}} = ...` with the whole expression.

<a id="eslint-nitpicker-no-optional-orm-filter"></a>

### `eslint/nitpicker/no-optional-orm-filter`

Give an ORM filter a value that cannot be undefined, so its condition is never dropped.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-optional-orm-filter`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-optional-orm-filter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{value}}` can be `undefined` here. {{client}} then leaves the `{{key}}` condition out, and `{{method}}` {{effect}}. Check the value first and stop when it is missing, so the query always has its condition.

<a id="eslint-nitpicker-no-orm-query-logging"></a>

### `eslint/nitpicker/no-orm-query-logging`

Disallow ORM options that log every SQL query.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-orm-query-logging`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-orm-query-logging`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-orm-query-logging","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{form}}` logs every SQL query: the logs fill with personal data and bound values, and every query pays for the log line. A value guarded by an environment check still logs in every other environment. Turn query logging off (`logging: false`) and log slow queries instead: TypeORM `maxQueryExecutionTime`, Sequelize `benchmark: true` with a logging function that keeps only slow queries, Prisma `log: [{ emit: "event", level: "query" }]` with a handler that filters by duration, or the database's own slow-query log. An exception fits only for a local debugging script.
  - Turn off query logging and keep the error and warning output.
- **See also:** [Spring counterpart `spring/unsafe-diagnostics`](java-nitpicker.md#spring-unsafe-diagnostics)

<a id="eslint-nitpicker-no-orm-schema-sync"></a>

### `eslint/nitpicker/no-orm-schema-sync`

Disallow the ORM creating or changing the database schema when the application starts.

- **Labels:** reliability, persistence
- **Printed as:** `eslint-lint/nitpicker/no-orm-schema-sync`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-orm-schema-sync","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{form}}` lets the ORM create, alter or drop tables when the application starts: a deploy can drop columns and their data, instances race to change the schema, and the schema drifts from what the migrations record. A value guarded by an environment check still changes the schema in every other environment. Change the schema with migrations instead (TypeORM migrations with `migrationsRun` or `typeorm migration:run`, `sequelize-cli db:migrate`, MikroORM `orm.migrator.up()`, `prisma migrate deploy`). An exception fits only for a local script outside the application, such as a seed or a dev tool.
- **See also:** [Spring counterpart `spring/ddl-auto`](java-nitpicker.md#spring-ddl-auto)

<a id="eslint-nitpicker-no-overflowing-backoff"></a>

### `eslint/nitpicker/no-overflowing-backoff`

Do not compute an exponential backoff delay that overflows for large attempt counts.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-overflowing-backoff`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-overflowing-backoff","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `1 << {{exponent}}` wraps around at 32 bits, so the delay turns negative or small for a large `{{exponent}}`; cap the exponent (`Math.min({{exponent}}, 10)`) before the shift, or use `2 ** {{exponent}}` and clamp the delay with `Math.min`.
  - `2 ** {{exponent}}` grows without limit, so the delay reaches `Infinity` and `setTimeout` treats a delay above 2147483647 ms as 1 ms (retries then spin); clamp it with `Math.min(delay, maxDelay)`, or cap `{{exponent}}` first.
- **See also:** [Java and Kotlin counterpart `BackoffShiftOverflow`](java-nitpicker.md#pmd-backoffshiftoverflow), [Go counterpart `go-rules/backoff-shift-overflow`](go-nitpicker.md#go-rules-backoff-shift-overflow)

<a id="eslint-nitpicker-no-overlapping-typescript-programs"></a>

### `eslint/nitpicker/no-overlapping-typescript-programs`

Disallow building a second TypeScript program while the first is still referenced.

- **Labels:** performance, reliability
- **Printed as:** `eslint-lint/nitpicker/no-overlapping-typescript-programs`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-overlapping-typescript-programs","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This builds a second TypeScript program while the first one (or its type checker) is still read after this point. The first program, its syntax trees, binder symbols and checker caches cannot be collected, so the process needs room for both at once. Read what you need from the first program before building the second, or build each in its own function that returns plain data.

<a id="eslint-nitpicker-no-package-lookup-per-item"></a>

### `eslint/nitpicker/no-package-lookup-per-item`

Disallow looking up an installed package or module file again for every item with inputs that do not change.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-package-lookup-per-item`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-package-lookup-per-item","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{lookup}}` runs again for every item, with the same inputs. Look it up once (per process or per folder) and keep the result.

<a id="eslint-nitpicker-no-pair-generator-per-cell"></a>

### `eslint/nitpicker/no-pair-generator-per-cell`

Disallow a generator that builds a new array or object for every cell of a nested loop to drive a table fill or scan.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-pair-generator-per-cell`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-pair-generator-per-cell","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This generator builds a new `{{pair}}` for every cell of a nested loop. Loop over the two lists directly.

<a id="eslint-nitpicker-no-parameter-mutation"></a>

### `eslint/nitpicker/no-parameter-mutation`

Disallow changing an array, Set, Map, indexed object or project object that a parameter holds in place.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-parameter-mutation`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-parameter-mutation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ name }}` changes the value the caller passed in. Build and return a new value (`[...items, item]`, `{ ...table, [key]: value }`, `items.toSorted()`), or copy the parameter first (`const copy = [...items]`).
  - `{{ name }}` is passed to `{{ callee }}`, which changes it in place, so the caller's value changes. Pass a copy (`[...{{ name }}]` or `{ ...{{ name }} }`), or make `{{ callee }}` return a new value.
  - `{{ name }}` writes to the object the caller passed in, so a frozen or shared object breaks. Build a new object (`{ ...options, timeout: 5000 }`), or copy the parameter first (`const next = { ...options }`).

<a id="eslint-nitpicker-no-parse-held-across-project-read"></a>

### `eslint/nitpicker/no-parse-held-across-project-read`

Disallow a whole-project list of per-file parses kept alive during a second whole-project read.

- **Labels:** performance, reliability
- **Printed as:** `eslint-lint/nitpicker/no-parse-held-across-project-read`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-parse-held-across-project-read","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This per-file parse is still reachable while the same file list is read or parsed again below, and the second read does not use it, so the two peaks add up. Move the parse and the facts taken from it into their own function and run the second read after it returns.

<a id="eslint-nitpicker-no-partial-output-assertion"></a>

### `eslint/nitpicker/no-partial-output-assertion`

Require tests to assert the whole output instead of a fragment of it.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-partial-output-assertion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-partial-output-assertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Assert the whole output with {{wholeOutput}} instead of checking that it contains a fragment ({{fragmentForms}}): a fragment passes even when the rest is wrong. An exception fits only when the output is too large or unordered to pin.
  - Pass the whole expected value to {{wholeValue}} instead of a partial match ({{partialForms}}): the rest of the value goes unchecked. {{variedField}} An exception fits only when the value is too large or unordered to pin.

<a id="eslint-nitpicker-no-pattern-compiled-in-loop"></a>

### `eslint/nitpicker/no-pattern-compiled-in-loop`

Disallow compiling the same glob again on every pass of a loop or iteration callback.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-pattern-compiled-in-loop`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-pattern-compiled-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` compiles the pattern `{{pattern}}` again on every pass of this loop or callback, although the pattern does not change inside it. Compile it once before the loop and reuse the matcher (`picomatch(pattern)`, `new Minimatch(pattern)`, `micromatch.matcher(pattern)`), or test a cheap condition first (a prefix or suffix check) so the matcher runs on few elements.

<a id="eslint-nitpicker-no-per-call-debounce"></a>

### `eslint/nitpicker/no-per-call-debounce`

Disallow creating a debounced or throttled function per call or per render, so that nothing is debounced.

- **Labels:** bug, performance
- **Printed as:** `eslint-lint/nitpicker/no-per-call-debounce`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-per-call-debounce","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{name}}() creates a new {{name}}d function with its own timer on every call or render, so nothing is {{name}}d and each event still fires. Create it once (a class field, module scope, `useMemo` or `useRef`) and call that function. An exception fits only when the function runs once per instance.

<a id="eslint-nitpicker-no-per-call-registration"></a>

### `eslint/nitpicker/no-per-call-registration`

Disallow a per-call method from registering a disposable or process listener that lives as long as its owner.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-per-call-registration`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-per-call-registration","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{store}} runs in {{method}}(), which runs once per event or item, so every call leaves one more disposable in the owner's store until the owner is disposed. Register it once in the constructor or a field initializer, keep a per-call handle in a `MutableDisposable` or a store that is cleared when the work ends, or return the disposable to the caller. An exception fits only when the method is meant to run once.
  - process.on(...) runs in {{method}}(), which runs once per event or item, so every call adds another process listener that nothing removes. Keep the handler in a variable and remove it with process.off() when the work ends, or register it once. An exception fits only when the method is meant to run once.

<a id="eslint-nitpicker-no-per-item-cache-growth"></a>

### `eslint/nitpicker/no-per-item-cache-growth`

Disallow a long-lived map that gets one entry per loop item and never lets it go.

- **Labels:** performance
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/no-per-item-cache-growth`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-per-item-cache-growth","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This adds one entry per loop item to a map that outlives the loop, reads it back only for the same item and never removes it, so memory grows with the number of items instead of staying at the size of one. It matters when the loop is long and the cached value is large. Keep the value in a local of the loop body, or delete the entry once the item is done.
- **See also:** [Java and Kotlin counterpart `PerItemCacheGrowth`](java-pmd-nitpicker.md#pmd-peritemcachegrowth), [Python counterpart `per-item-cache-growth`](python-nitpicker.md#python-rules-per-item-cache-growth)

<a id="eslint-nitpicker-no-pipe-dropping-errors"></a>

### `eslint/nitpicker/no-pipe-dropping-errors`

Disallow .pipe() chains that drop the errors of the earlier streams.

- **Labels:** reliability, bug
- **Printed as:** `eslint-lint/nitpicker/no-pipe-dropping-errors`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-pipe-dropping-errors","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `.pipe()` does not forward errors or destroy the other streams, so a failure of the source or of a middle stream is never reported, the awaiting code never settles and descriptors stay open. Use `pipeline(a, b, c)` from 'node:stream/promises' (or 'node:stream' with a callback), or listen for 'error' on every stream before the last. An exception fits only a CLI entry point where the default crash is intended.

<a id="eslint-nitpicker-no-placeholder-implementation"></a>

### `eslint/nitpicker/no-placeholder-implementation`

Report code that a comment calls a stand-in for the real work and that is one by its shape.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-placeholder-implementation`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-placeholder-implementation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The comment here calls this a stand-in ("{{phrase}}"), and the code is one: {{shape}}. Do the real work, or throw an error that says it is not implemented, so that no caller takes the stand-in for a result. Deleting the comment alone leaves the stand-in in place. An exception fits only for demonstration code that never ships.

<a id="eslint-nitpicker-no-prefix-without-boundary"></a>

### `eslint/nitpicker/no-prefix-without-boundary`

Require a separator boundary when a path, route, package or host is matched by text.

- **Labels:** bug, security
- **Printed as:** `eslint-lint/nitpicker/no-prefix-without-boundary`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-prefix-without-boundary","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A text prefix check also accepts siblings that only share the text (`/foo` matches `/foobar`). Compare whole segments: `x === base || x.startsWith(`${base}/`)`, or use `path.relative`.
  - A host suffix check also accepts `evilexample.com` for `example.com`. Compare `host === domain || host.endsWith(`.${domain}`)`.
  - A URL prefix without a boundary also accepts `http://localhost.attacker.example`. Parse the value and compare `new URL(x).origin` or `hostname`.
- **See also:** [Java and Kotlin counterpart `AffixWithoutBoundary`](java-nitpicker.md#pmd-affixwithoutboundary), [Python counterpart `prefix-without-boundary`](python-nitpicker.md#python-rules-prefix-without-boundary), [Go counterpart `go-rules/prefix-without-boundary`](go-nitpicker.md#go-rules-prefix-without-boundary)

<a id="eslint-nitpicker-no-presence-truthiness"></a>

### `eslint/nitpicker/no-presence-truthiness`

Report testing an optional string, boolean or type-parameter value for truthiness as a presence check, when the project shows an empty string, 0 or false is valid there.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/no-presence-truthiness`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-presence-truthiness","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{value}}` may be an empty string or `false`, which this test treats as missing ({{evidence}}). Test presence with `!== undefined` or `!= null`, or default with `??`. An exception fits only when an empty string or `false` must take the same path as a missing value.
  - `{{value}} || {{fallback}}` replaces an empty string or `false` too. Test presence with `!== undefined` or `!= null`, or default with `??`. An exception fits only when an empty string or `false` must take the same path as a missing value.
  - `.filter({{predicate}})` drops empty strings and `false` along with missing values ({{evidence}}). Filter with `value !== undefined` or `value != null`; an exception fits only when they must be dropped too.
- **See also:** [Python counterpart `presence-truthiness`](python-nitpicker.md#python-rules-presence-truthiness)

<a id="eslint-nitpicker-no-process-access-outside-composition-root"></a>

### `eslint/nitpicker/no-process-access-outside-composition-root`

Read environment variables and exit the process only in the composition root.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-process-access-outside-composition-root`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-process-access-outside-composition-root","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Read environment variables only in the composition root: parse the environment once with a zod schema there and pass the typed config down as a parameter. An exception fits only when this module is a config loader or a script.
  - process.exit stops the whole process from inside library code. Return a result or throw an Error subclass, and call process.exit only in the composition root or a main guard (`if (import.meta.main)`). An exception fits only when this module is an entry script.

<a id="eslint-nitpicker-no-process-globals-outside-main-guard"></a>

### `eslint/nitpicker/no-process-globals-outside-main-guard`

A test helper or fixture script may use process.{{member}} only inside a main guard such as `if (import.meta.main)`. Export a function that takes the arguments and returns the exit code, and call it from the main guard, so tests can import it instead of spawning it.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-process-globals-outside-main-guard`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-process-globals-outside-main-guard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A test helper or fixture script may use process.{{member}} only inside a main guard such as `if (import.meta.main)`. Export a function that takes the arguments and returns the exit code, and call it from the main guard, so tests can import it instead of spawning it.

<a id="eslint-nitpicker-no-production-console"></a>

### `eslint/nitpicker/no-production-console`

Keep production logging on the application logger path.

- **Labels:** maintainability
- **Printed as:** `eslint-logging/nitpicker/no-production-console`
- **Analyzers:** `eslint-logging`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-production-console","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Use the application logger instead of {{reference}}. Program output goes through a `{ write(text: string): void }` parameter that the composition root fills with process.stdout or process.stderr. An exception fits only when this module is a script that prints the program output.
  - Reach process.{{stream}} only in the composition root or an entry point: take a `{ write(text: string): void }` parameter and write through it, and let the entry pass process.stdout or process.stderr (and any isTTY or columns value) as an argument. An exception fits only when this module is a script that prints the program output.

<a id="eslint-nitpicker-no-production-imports-in-setup-files"></a>

### `eslint/nitpicker/no-production-imports-in-setup-files`

Keep production code out of test setup files.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-production-imports-in-setup-files`
- **Presets:** TypeScript
- **Scope:** The TypeScript preset only.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-production-imports-in-setup-files","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A setup file runs before every test file, so production code imported here is covered without a test. Import {{source}} in the tests that need it.

<a id="eslint-nitpicker-no-promise-chain"></a>

### `eslint/nitpicker/no-promise-chain`

Disallow then, catch and finally promise chains.

- **Labels:** style, async
- **Printed as:** `eslint-lint/nitpicker/no-promise-chain`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-promise-chain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Use async/await (with try/catch) instead of promise chains, and Promise.all with a limiter for concurrent work. An exception fits only when a framework or library requires it.

<a id="eslint-nitpicker-no-prototype-key-access"></a>

### `eslint/nitpicker/no-prototype-key-access`

Report merges written by input keys and in-lookups on plain objects that treat \_\_proto\_\_, constructor and prototype as keys.

- **Labels:** bug, security
- **Printed as:** `eslint-lint/nitpicker/no-prototype-key-access`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-prototype-key-access","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This loop writes `target[key]` for every input key, so `__proto__`, `constructor` or `prototype` reaches `Object.prototype`. Skip those keys, check `Object.hasOwn(target, key)`, or merge into a `Map` or an `Object.create(null)` object.
  - This `in` check on a plain object also matches inherited members such as `constructor`. Use `Object.hasOwn(table, key)`, a `Map`, or an `Object.create(null)` table.

<a id="eslint-nitpicker-no-query-per-parent"></a>

### `eslint/nitpicker/no-query-per-parent`

Do not query the database or call a service once per parent in a GraphQL field resolver.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-query-per-parent`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-query-per-parent","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This field resolver runs {{callee}} once per `{{parent}}` object, and `{{parent}}` is returned as a list: N parents cost N queries. Batch it with a DataLoader created per request (`loaders.owner.load(parent.ownerId)`), read data already on the parent, or read a request-scoped cache. An exception fits only when the list of `{{parent}}` objects is always tiny.

<a id="eslint-nitpicker-no-raised-test-timeout"></a>

### `eslint/nitpicker/no-raised-test-timeout`

Keep the {{kind}} timeout between 1 and {{ceiling}} ms for this test project. Make the test faster or configure its named project timeout in tools.tests.timeouts.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-raised-test-timeout`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-raised-test-timeout`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-raised-test-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Keep the {{kind}} timeout between 1 and {{ceiling}} ms for this test project. Make the test faster or configure its named project timeout in tools.tests.timeouts.
  - Give the {{kind}} timeout as a number between 1 and {{ceiling}} ms written in this file, or keep the default.
  - Remove the timeout and keep the default.

<a id="eslint-nitpicker-no-raw-http-value"></a>

### `eslint/nitpicker/no-raw-http-value`

Disallow comparing header values, cookie prefixes and file extensions by exact case, and splitting structured headers by hand.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-raw-http-value`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-raw-http-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The `{{ header }}` header value is compared as exact text, but media types, charsets, encodings and schemes are case-insensitive, so `Application/JSON` or `HTTPS` is missed. Lowercase it first (`value.toLowerCase()`), or use a parser: the `content-type`, `negotiator`, `accepts` or `cookie` package, or the framework helper (`req.accepts`, `req.is`, `c.req.parseBody`).
  - `headers['{{ name }}']` looks the header up by exact text, but Node lowercases the names of the request's `headers` object, so this finds nothing. Read `headers['{{ lower }}']`, or use `Headers` and `.get()`, which ignore case.
  - The `{{ header }}` header is split or matched by hand, which breaks on quoted values, whitespace around separators and quality weights. Use a parser: the `content-type`, `negotiator`, `accepts` or `cookie` package, or the framework helper (`req.accepts`, `req.is`, `c.req.parseBody`). An exception fits only the library that is itself the parser.
  - Cookie name prefixes are case-insensitive, so this exact-case check misses `__host-id`. Lowercase the name first (`name.toLowerCase().startsWith("__host-")`), or use the cookie helper of the framework.
  - The `{{ part }}` of a `URL` is already lower case, so a literal with capitals never matches. Compare with the lower-case text (`url.protocol === "https:"`).
  - File extensions are case-insensitive, so `PHOTO.PNG` misses this MIME table. Lowercase the extension first (`extname(file).toLowerCase()`), or look it up with the `mime` package.
- **See also:** [Java and Kotlin counterpart `HttpValueCase`](java-pmd-nitpicker.md#pmd-httpvaluecase), [Python counterpart `http-value-case`](python-nitpicker.md#python-rules-http-value-case), [Go counterpart `go-rules/http-value-case`](go-nitpicker.md#go-rules-http-value-case), [Java and Kotlin counterpart `HandSplitHttpHeader`](java-pmd-nitpicker.md#pmd-handsplithttpheader), [Python counterpart `hand-split-http-header`](python-nitpicker.md#python-rules-hand-split-http-header), [Go counterpart `go-rules/hand-split-http-header`](go-nitpicker.md#go-rules-hand-split-http-header)

<a id="eslint-nitpicker-no-read-all-before-pass"></a>

### `eslint/nitpicker/no-read-all-before-pass`

Disallow reading every input into memory before a single pass over them.

- **Labels:** performance, reliability
- **Printed as:** `eslint-lint/nitpicker/no-read-all-before-pass`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-read-all-before-pass","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Every input is read into `{{name}}` before the one pass over it, so all of them sit in memory at once and peak memory grows with the number of inputs. Read and handle one input at a time (read, handle and drop each in one loop), use a bounded pool for parallel reads, or keep only what the pass needs from each input.
- **See also:** [Java and Kotlin counterpart `ReadAllBeforePass`](java-pmd-nitpicker.md#pmd-readallbeforepass), [Python counterpart `read-all-before-pass`](python-nitpicker.md#python-rules-read-all-before-pass)

<a id="eslint-nitpicker-no-real-time-random-or-network"></a>

### `eslint/nitpicker/no-real-time-random-or-network`

Keep the real clock, randomness and network out of tests.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-real-time-random-or-network`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-real-time-random-or-network","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The real clock makes the test depend on when it runs. Pass the time in, or fake it with {{fakeClock}}.
  - Real randomness makes the test fail on some runs. Pass a seeded or fixed value in, or fix it with {{fixRandom}}.
  - A unit test must not reach the network. Inject the client and fake it.

<a id="eslint-nitpicker-no-recursive-walk-per-visited-node"></a>

### `eslint/nitpicker/no-recursive-walk-per-visited-node`

Disallow walking the whole subtree or every ancestor from a function that runs for every node of a tree.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-recursive-walk-per-visited-node`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-recursive-walk-per-visited-node","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This function runs for every node of the tree and calls `{{helper}}`, which walks the whole subtree under the node again, so every level repeats the work of the levels below it: the cost grows with the square of the depth and one deep chain (a long `a + b + c + ...`) can take minutes. Act only at the outermost node (check whether the parent is part of the same chain), keep the answer per node in a map, or pass what the walk already knows down to the children.
  - This loop climbs from the node to the root, and its function runs for every node of the tree, so every level repeats the climb of the levels above it: the cost grows with the square of the depth. Stop at the first ancestor that answers, pass the depth or the enclosing node down the walk, or keep the answer per node.
- **See also:** [Java and Kotlin counterpart `RecursiveWalkPerVisitedNode`](java-pmd-nitpicker.md#pmd-recursivewalkpervisitednode)

<a id="eslint-nitpicker-no-release-outside-finally"></a>

### `eslint/nitpicker/no-release-outside-finally`

Require a pooled connection, query runner, session or lock to be released in finally.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-release-outside-finally`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-release-outside-finally","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{resource}}.{{method}}()` runs after code that can throw or return early, so a failure skips it and the resource stays checked out until the pool runs dry or the process exits. Put the work in `try { ... } finally { {{resource}}.{{method}}(); }` or declare the resource with `await using`. An exception fits only when nothing between acquiring and releasing can fail or exit.

<a id="eslint-nitpicker-no-remote-call-in-transaction"></a>

### `eslint/nitpicker/no-remote-call-in-transaction`

Do not make a remote call while a database transaction is open.

- **Labels:** reliability, persistence
- **Printed as:** `eslint-lint/nitpicker/no-remote-call-in-transaction`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-remote-call-in-transaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This calls {{callee}} inside the transaction of `{{scope}}`, so a database connection stays held for the remote call's latency and the pool runs dry under load. Make the remote call before the transaction starts or after it commits; when its side effect must match the transaction's outcome, write an outbox row inside the transaction and send it from a worker. An exception fits only when the remote call must see uncommitted state and has a short timeout.

<a id="eslint-nitpicker-no-remote-call-under-lock"></a>

### `eslint/nitpicker/no-remote-call-under-lock`

Do not make a remote call while holding a lock.

- **Labels:** reliability, async
- **Printed as:** `eslint-lint/nitpicker/no-remote-call-under-lock`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-remote-call-under-lock","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This calls {{callee}} while `{{scope}}` holds a lock, so every waiter queues behind the remote call's latency (lock exhaustion under load). Make the remote call before taking the lock or after releasing it, and keep only the shared-state change under the lock; when the remote side effect must match it, record it in an outbox row and send it from a worker. A fill-once block stays allowed: the call under an `if` that tests the state the block then sets (a token refresh, a cached download), so callers wait for one request instead of each sending their own. An exception fits only when the lock exists to serialize that remote call.

<a id="eslint-nitpicker-no-repeated-call"></a>

### `eslint/nitpicker/no-repeated-call`

Disallow calling the same function with the same arguments to test a result and again to use it, and recursion that repeats a sub-result.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-repeated-call`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-repeated-call","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` runs twice: once to test the result and once more to use it, with nothing in between that could change the answer. Keep the first result in a local and use that (`const found = {{call}}; if (found !== undefined) ...`).
  - `{{call}}` is called twice with the same arguments in one run of `{{name}}`, so every level of the recursion doubles the work and the cost grows exponentially with depth. Call it once and keep the result, or remember the answers per argument in a `Map`.
- **See also:** [Java and Kotlin counterpart `RepeatedCall`](java-pmd-nitpicker.md#pmd-repeatedcall), [Python counterpart `repeated-call`](python-nitpicker.md#python-rules-repeated-call)

<a id="eslint-nitpicker-no-repeated-keyed-scan"></a>

### `eslint/nitpicker/no-repeated-keyed-scan`

Disallow repeating the same scan of a collection looked up by key for every element sharing the key.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-repeated-keyed-scan`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-repeated-keyed-scan","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{scan}}` scans the collection of `{{key}}` with a test that reads nothing of the current element, so every element with the same key repeats the same scan. Work the answer out once per key (before the loop, or kept in a `Map` by key) and read it here.
- **See also:** [Java and Kotlin counterpart `RepeatedKeyedScan`](java-pmd-nitpicker.md#pmd-repeatedkeyedscan), [Rust counterpart `no-repeated-keyed-scan`](rust-nitpicker.md#rust-rules-no-repeated-keyed-scan)

<a id="eslint-nitpicker-no-repeated-parse-per-item"></a>

### `eslint/nitpicker/no-repeated-parse-per-item`

Disallow parsing the same text field again for every item of a list instead of once per value.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-repeated-parse-per-item`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-repeated-parse-per-item","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` parses the `{{field}}` of every item again, although items usually share a handful of values of `{{field}}`, and each item keeps its own copy of the result. Parse each distinct value once and share the result: keep a `Map` from the value to its parse for the length of the loop.

<a id="eslint-nitpicker-no-repeated-string-literal"></a>

### `eslint/nitpicker/no-repeated-string-literal`

Disallow a string literal used three times or more in one file.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/no-repeated-string-literal`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-repeated-string-literal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The string {{text}} is used three times or more in this file. Name it once as a constant (`const NAME = "..."`) and use the constant. An exception fits only for text that must stay inline.

<a id="eslint-nitpicker-no-replacing-collection-merge"></a>

### `eslint/nitpicker/no-replacing-collection-merge`

Disallow merging maps of collections by replacing the collection of a key that is already there.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-replacing-collection-merge`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-replacing-collection-merge","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` merges into `{{target}}`, whose values are collections, by replacing the whole collection of a key that an earlier source already filled, so the values of a key seen twice are lost and the result depends on the order of the sources. Merge the values instead: get the collection of the key and add to it, creating it when it is missing.
- **See also:** [Java and Kotlin counterpart `ReplacingCollectionMerge`](java-pmd-nitpicker.md#pmd-replacingcollectionmerge), [Rust counterpart `no-replacing-collection-merge`](rust-nitpicker.md#rust-rules-no-replacing-collection-merge)

<a id="eslint-nitpicker-no-retry-without-idempotency"></a>

### `eslint/nitpicker/no-retry-without-idempotency`

Do not retry a write that has no idempotency contract.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-retry-without-idempotency`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-retry-without-idempotency","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This retries {{callee}} inside {{scope}}: when a timeout hits after the server accepted the write, the retry runs it twice. Give the write a stable idempotency key derived from the request (Stripe `{ idempotencyKey }`), a provider deduplication id (SQS or SNS FIFO `MessageDeduplicationId`, BullMQ `jobId`), an upsert (`ON CONFLICT`), or retry only the read. An exception fits only when running the write twice is harmless.

<a id="eslint-nitpicker-no-route-without-auth"></a>

### `eslint/nitpicker/no-route-without-auth`

Declare the project's auth requirement on every route handler.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-route-without-auth`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-route-without-auth","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This route does not declare {{shape}}, the auth requirement that almost every route in this project declares, so callers it was not meant for can reach it. Add {{shape}}, or mark the route public with the marker the project uses. An exception fits a route that is open on purpose (a health check, a login, a webhook).
  - This route has no guard at method or class level and no public marker, while other routes in this project declare one, so every caller can reach it. Add a guard (`@UseGuards(...)` or the project auth decorator), or mark the route public. An exception fits a route that is open on purpose (a health check, a login, a webhook).
  - This route is registered without `{{middleware}}`, the auth middleware that almost every route in this project uses, so callers it was not meant for can reach it. Add `{{middleware}}` to the route, or to the router before it. An exception fits a route that is open on purpose (a health check, a login, a webhook).

<a id="eslint-nitpicker-no-runtime-exclusive-props-check"></a>

### `eslint/nitpicker/no-runtime-exclusive-props-check`

Disallow a runtime check that rejects a combination of props.

- **Labels:** maintainability, react
- **Printed as:** `eslint-lint/nitpicker/no-runtime-exclusive-props-check`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-runtime-exclusive-props-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Props {{ props }} are checked together at runtime. Make the props a discriminated union (`{ icon: Icon; image?: never } | { image: string; icon?: never }`) so the compiler rejects the combination.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-no-scan-per-call-over-fixed-collection"></a>

### `eslint/nitpicker/no-scan-per-call-over-fixed-collection`

Disallow scanning an unchanging collection for a parameter in a function called from a loop or many places.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-scan-per-call-over-fixed-collection`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-scan-per-call-over-fixed-collection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This function scans every element of a collection that does not change after it is set up, looking for one that matches its parameter, and it runs from a loop or from many call sites, so each call repeats the whole scan. Build an index once (a Map from the compared value to the element, filled where the collection is filled) and look the parameter up in it.
- **See also:** [Java and Kotlin counterpart `ScanPerCallOverFixedCollection`](java-pmd-nitpicker.md#pmd-scanpercalloverfixedcollection)

<a id="eslint-nitpicker-no-secret-in-log"></a>

### `eslint/nitpicker/no-secret-in-log`

Disallow secrets passed to a log call or an error message.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-secret-in-log`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-secret-in-log","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Log that {{ name }} is set, or a masked tail, instead of the secret itself.

<a id="eslint-nitpicker-no-self-recursion"></a>

### `eslint/nitpicker/no-self-recursion`

Disallow a function that calls itself, directly or through another function.

- **Labels:** reliability, maintainability
- **Printed as:** `eslint-lint/nitpicker/no-self-recursion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-self-recursion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - '{{name}}' calls itself. Retry or poll: loop with for...of over attempt numbers. Tree walk (directories, AST, JSON): for...of over a worklist, pushing each node's children onto it (for (const node of pending) { pending.push(...children) }). Flat data: map, filter, flatMap or Object.fromEntries. A component that renders itself in JSX is not reported. An exception fits only when the recursion is bounded and deliberate.
  - '{{name}}' calls itself. domain/ has no loops and no recursion, so a walk over data of unknown depth (a tree) belongs in adapters/: for...of over a worklist, pushing each node's children onto it. Pass domain/ the flat result; flat data uses map, filter, flatMap or Object.fromEntries. An exception fits only when the recursion is bounded and deliberate.
  - '{{name}}' and '{{other}}' call each other. Replace the cycle with a for...of loop over a worklist, or merge them into one function that loops. An exception fits only when the recursion is bounded and deliberate.
- **See also:** [Java and Kotlin counterpart `SelfRecursion`](java-nitpicker.md#pmd-selfrecursion), [Python counterpart `self-recursion`](python-nitpicker.md#python-rules-self-recursion), [Go counterpart `go-rules/self-recursion`](go-nitpicker.md#go-rules-self-recursion)

<a id="eslint-nitpicker-no-send-without-return"></a>

### `eslint/nitpicker/no-send-without-return`

Report a branch, catch or awaited .catch callback that answers a request, calls back or rejects without returning, so work meant for the other runs follows.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-send-without-return`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-send-without-return","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This branch hands off the request ({{text}}) but does not return, so the code after the `if` runs too: it can send a second response or do the work the branch meant to refuse. Return after it (`return next();`, `return res.status(400).json(...)`, or a `return;` on the next line), or put the rest in an `else`. An exception fits only when the code after the branch must run for this case too.
  - This `catch` hands off the request ({{text}}) but does not return, so the code after the `try` runs too: it can send a second response or carry on without the result that failed. Return after it (`return next(error);`, `return res.status(500).json(...)`, or a `return;` on the next line), or move the rest into the `try`. An exception fits only when the code after the `try` must run for this case too.
  - This `.catch` callback hands off the request ({{text}}), but it can only leave itself: the function that awaits it goes on, so it can send a second response or carry on without the result that failed. Use `try` and `catch` and return in the `catch`, or check the result and return. An exception fits only when the code after the call must run for this case too.
  - This branch rejects the promise ({{text}}) but does not return, so the code after the `if` runs too: it works with a result that is missing, and an error thrown there no longer reaches the promise. Return after it (`return reject(error);`, or a `return;` on the next line), or put the rest in an `else`. An exception fits only when the code after the branch must run for this case too.
  - This `catch` rejects the promise ({{text}}) but does not return, so the code after the `try` runs too: it works with a result that is missing, and an error thrown there no longer reaches the promise. Return after it (`return reject(error);`, or a `return;` on the next line), or move the rest into the `try`. An exception fits only when the code after the `try` must run for this case too.

<a id="eslint-nitpicker-no-sequential-independent-reads"></a>

### `eslint/nitpicker/no-sequential-independent-reads`

Start independent reads together instead of awaiting them one after another.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-sequential-independent-reads`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-sequential-independent-reads","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - These {{count}} reads do not use each other's results but are awaited one after another, so the caller waits for the sum of their times instead of the longest one. Start them together: `const [{{names}}] = await Promise.all([...])`. An exception fits only when the order matters in a way the code does not show (a rate limit, a read that must see an earlier one's side effect, one shared connection).

<a id="eslint-nitpicker-no-server-or-worker-per-test"></a>

### `eslint/nitpicker/no-server-or-worker-per-test`

Do not start a server or worker thread in each test or beforeEach. Start it once in {{sharedSetupHook}} and reset its state between tests, or test the logic against an in-memory implementation and keep the real transport for transport tests. An exception fits only when each test needs a fresh server.

- **Labels:** tests, performance
- **Printed as:** `eslint-lint/nitpicker/no-server-or-worker-per-test`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-server-or-worker-per-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not start a server or worker thread in each test or beforeEach. Start it once in {{sharedSetupHook}} and reset its state between tests, or test the logic against an in-memory implementation and keep the real transport for transport tests. An exception fits only when each test needs a fresh server.

<a id="eslint-nitpicker-no-service-locator"></a>

### `eslint/nitpicker/no-service-locator`

Disallow service lookups in a DI container (inversify, tsyringe, typedi, awilix, NestJS ModuleRef and application context), direct or through project helpers, outside the composition root.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-service-locator`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-service-locator","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Take the dependency as a constructor parameter typed with the narrow interface the code needs, or build it in a factory provider (`useFactory`, `toDynamicValue`), and look it up only where the app is composed (the composition root: main, server, or a file listed in "layout.entryPoints"). `{{ api }}` is a service lookup. A lookup hides what this code needs from its signature and fails only when it runs, if the registration is missing.
  - `{{ name }}()` looks up the token it is given in a container (it calls `{{ api }}` in {{ file }}), so this call is a service lookup. Take the dependency as a constructor parameter typed with the narrow interface the code needs, or build it in a factory provider (`useFactory`, `toDynamicValue`), instead of asking a helper for it. A lookup hides what this code needs from its signature and fails only when it runs, if the registration is missing.

<a id="eslint-nitpicker-no-shadowed-spread-key"></a>

### `eslint/nitpicker/no-shadowed-spread-key`

Disallow an explicit key and a spread of the same key where the wrong one wins.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-shadowed-spread-key`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-shadowed-spread-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{key}}` is written before a spread whose type can carry `{{key}}`, so the spread value replaces this one. Write the spread first (`{ ...data, {{key}} }`).
  - `{{key}}` is set after a spread of caller options whose type allows `{{key}}`, so the caller value is ignored. Put the default before the spread, or use `options.{{key}} ?? value`.

<a id="eslint-nitpicker-no-shared-stateful-regex"></a>

### `eslint/nitpicker/no-shared-stateful-regex`

Disallow reusing a regex with the g or y flag across calls through test(), exec() or a sticky match().

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-shared-stateful-regex`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-shared-stateful-regex","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Create the regex where it is used, drop `{{ flag }}` when one match is enough, or walk every match with `text.matchAll(pattern)`, which leaves `pattern` untouched. `{{ name }}` has the `{{ flag }}` flag and is reused across calls, so `{{ method }}()` starts at the `lastIndex` the previous call left and the result depends on call order.

<a id="eslint-nitpicker-no-shared-temp-path-in-tests"></a>

### `eslint/nitpicker/no-shared-temp-path-in-tests`

Report a test temp path that is the same for every test, or unique only per process.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/no-shared-temp-path-in-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-shared-temp-path-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This temp path is the same in every test run, so tests that run at the same time (concurrent tests, or other test files on other workers) write the same file and one overwrites or deletes the other's. Create a directory per test with `fs.mkdtemp(path.join(os.tmpdir(), "prefix-"))` and write inside it.
  - This temp path is unique only per process (`process.pid`), so tests in the same process or worker threads build the same name and one overwrites or deletes the other's file. Create a directory per test with `fs.mkdtemp(path.join(os.tmpdir(), "prefix-"))` and write inside it.

<a id="eslint-nitpicker-no-shared-test-state"></a>

### `eslint/nitpicker/no-shared-test-state`

Ban state shared and changed by the tests of a file.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-shared-test-state`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-shared-test-state","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Shared mutable state makes tests depend on their order. Keep `{{name}}` inside the test, or declare it without a value and set it in `beforeEach`.
  - Shared mutable state makes tests depend on their order, and a constant can still be changed. Keep `{{name}}` inside the test, or create it again in `beforeEach`.

<a id="eslint-nitpicker-no-shell-string-command"></a>

### `eslint/nitpicker/no-shell-string-command`

Disallow running a shell command built from a string.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-shell-string-command`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-shell-string-command`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-shell-string-command","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A shell command built from a variable or template is a command injection risk. Run the program with `execFile(program, [args])` or `spawn(program, [args])`, one argument per array entry. If the command is fixed and trusted, write it as a plain string literal.
  - `{{program}} {{flag}}` runs a command built from a variable or template through a shell, a command injection risk like `exec`. Run the program itself with `execFile(program, [args])`, one argument per array entry. If the command is fixed and trusted, write it as a plain string literal.
  - Run the program with its arguments as an array, without a shell.
  - Remove the `shell` option so each argument reaches the program as it is.

<a id="eslint-nitpicker-no-shrinking-worklist-join"></a>

### `eslint/nitpicker/no-shrinking-worklist-join`

Disallow a worklist pass that joins into a stored state while the transfer can take facts back.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-shrinking-worklist-join`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-shrinking-worklist-join","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This worklist pass joins each block's output into the stored input of its successor, but the transfer removes facts depending on the facts it was given. A join never takes back what an earlier pass sent along the same edge, so the successor keeps an old, stronger fact after the loop comes round with a weaker one, and the pass reports results that are not true. Store the last output per edge and recompute a block's input from all of them whenever one changes, or make the transfer only add facts.
- **See also:** [Java and Kotlin counterpart `ShrinkingWorklistJoin`](java-pmd-nitpicker.md#pmd-shrinkingworklistjoin), [Rust counterpart `no-shrinking-worklist-join`](rust-nitpicker.md#rust-rules-no-shrinking-worklist-join)

<a id="eslint-nitpicker-no-silent-catch"></a>

### `eslint/nitpicker/no-silent-catch`

Require a catch clause to throw, return a failure result or answer with an error, not only log or discard the failure.

- **Labels:** reliability
- **Printed as:** `eslint-errors/nitpicker/no-silent-catch`
- **Analyzers:** `eslint-errors`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-silent-catch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This catch discards the failure: logging it, voiding it or returning a default is not handling it. Rethrow an Error subclass with `{ cause: error }`, return a failure result (`return { kind: 'malformed-json' }`), or answer with an error response. An exception fits only when dropping it is intended.

<a id="eslint-nitpicker-no-single-folder-config-lookup"></a>

### `eslint/nitpicker/no-single-folder-config-lookup`

Disallow looking for a tool config file in one folder and falling back to a default.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-single-folder-config-lookup`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-single-folder-config-lookup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This looks for a config file the tool itself searches the parent folders for, in one folder only, and falls back to a default. A package covered by a config higher up (a workspace root) gets the default here. Look in the parent folders, up to the repository root, before falling back to the default.

<a id="eslint-nitpicker-no-single-shape-manifest-field"></a>

### `eslint/nitpicker/no-single-shape-manifest-field`

Disallow reading a package.json field that has several shapes as only one of them.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-single-shape-manifest-field`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-single-shape-manifest-field","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - npm accepts "{{field}}" of a package.json in more than one shape (a list or a boolean for bundleDependencies, a list or an object for workspaces, a string or a list for man), and "{{member}}" exists on only one of them, so a manifest in the other shape throws or reads undefined. Check Array.isArray(...) or typeof first and handle each shape.

<a id="eslint-nitpicker-no-singular-and-plural-prop"></a>

### `eslint/nitpicker/no-singular-and-plural-prop`

Disallow optional alternative inputs (props, parameters, options properties, schema entries) that take one item or a list of the same item.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-singular-and-plural-prop`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-singular-and-plural-prop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Optional `{{ singular }}` and `{{ plural }}` are two ways to pass the same data. Keep `{{ plural }}` and pass a single item as a one-element array.

<a id="eslint-nitpicker-no-slash-only-redirect-guard"></a>

### `eslint/nitpicker/no-slash-only-redirect-guard`

Report a redirect target accepted as same-site only because it starts with a slash.

- **Labels:** security, bug
- **Printed as:** `eslint-lint/nitpicker/no-slash-only-redirect-guard`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-slash-only-redirect-guard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A target that starts with `/` can still be `//host` or `/\host`, which browsers treat as another site. Resolve it against a fixed origin and compare the origin back (`new URL(value, base).origin === base`), or allow only exact paths.
  - A same-origin pathname can still be `//host`, so redirecting to `pathname + search` can leave the site. Reject a pathname that starts with `//` or a backslash, or redirect to the resolved `URL` after comparing its origin.

<a id="eslint-nitpicker-no-sql-string-building"></a>

### `eslint/nitpicker/no-sql-string-building`

Disallow SQL text built from runtime values.

- **Labels:** security, persistence
- **Printed as:** `eslint-lint/nitpicker/no-sql-string-building`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-sql-string-building","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - SQL text built by {{kind}} lets a runtime value change the statement (SQL injection). Use {{tagged}}bind parameters: `pool.query("SELECT * FROM users WHERE id = $1", [id])` (pg), `?` with an array (mysql2, sqlite, knex.raw, knex.whereRaw), `:name` (sequelize, typeorm `.where("user.id = :id", { id })`). Placeholder lists are built from placeholders alone: `ids.map(() => "?").join(",")`, rows as `rows.map(() => "(?, ?)").join(", ")`, `$${i + 1}`, and optional filters as `conditions.push("name = ?")` joined with `" AND "`. A table or column name comes from a fixed lookup (`const COLUMNS = { name: "name" } as const; COLUMNS[key]`) or a value typed as a union of literal names (`table: "users" | "orders"`). An exception fits only when the value is trusted and cannot be written that way.

<a id="eslint-nitpicker-no-stale-retry-after-conflict"></a>

### `eslint/nitpicker/no-stale-retry-after-conflict`

Do not retry an optimistic-lock conflict with a stale or unchanged entity.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-stale-retry-after-conflict`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-stale-retry-after-conflict","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This retry after an optimistic-lock conflict saves `{{entity}}`, which was loaded before the retried scope and carries the old version: every attempt fails the same way. Retry the whole read-modify-write: re-read the row by id and re-apply the change inside the retried scope (`retry(async () => { const row = await repo.findOneByOrFail({ id }); row.status = next; return repo.save(row); })`). An exception fits only when the retry is not meant for a version conflict.
  - This retry after an optimistic-lock conflict saves `{{entity}}` as it was re-read, without re-applying the change: the update is lost. Retry the whole read-modify-write: re-read the row by id and re-apply the change inside the retried scope (`retry(async () => { const row = await repo.findOneByOrFail({ id }); row.status = next; return repo.save(row); })`). An exception fits only when the retry is not meant for a version conflict.

<a id="eslint-nitpicker-no-stat-per-listed-entry"></a>

### `eslint/nitpicker/no-stat-per-listed-entry`

Disallow asking the file system for the kind of every entry a directory listing returned.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-stat-per-listed-entry`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-stat-per-listed-entry","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` asks the file system about every entry of this directory listing, one system call per entry, only to learn its kind. List with `{ withFileTypes: true }` and ask the entry itself (`entry.isDirectory()`, `entry.isFile()`); keep a stat only for a symbolic link you follow on purpose.
- **See also:** [Java and Kotlin counterpart `StatPerListedEntry`](java-pmd-nitpicker.md#pmd-statperlistedentry)

<a id="eslint-nitpicker-no-status-only-spawn-check"></a>

### `eslint/nitpicker/no-status-only-spawn-check`

Disallow judging a spawnSync result by its exit status alone.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-status-only-spawn-check`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-status-only-spawn-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A child that could not start, ran past its timeout, wrote more than maxBuffer or was killed by a signal (the out-of-memory killer included) gives {{status}}: null with error or signal set, and this code reads neither. process.exit(null) and process.exitCode = null exit with code 0, so this program reports success for a child that never finished. Handle result.error and result.signal first, then exit with the status (result.status ?? 1).
  - A child that could not start, ran past its timeout, wrote more than maxBuffer or was killed by a signal (the out-of-memory killer included) gives {{status}}: null with error or signal set, and this code reads neither. The message then says "exited with null" and gives no cause. Handle result.error and result.signal first and put them in the message.
  - A child that could not start, ran past its timeout, wrote more than maxBuffer or was killed by a signal (the out-of-memory killer included) gives {{status}}: null with error or signal set, and this code reads neither. This test puts null on the same side as exit code 0, so a child that never finished is taken as a success. Handle result.error and result.signal first, or compare with !== 0 / === 0 so null counts as a failure.
- **See also:** [Python counterpart `status-only-spawn-check`](python-nitpicker.md#python-rules-status-only-spawn-check)

<a id="eslint-nitpicker-no-stderr-as-failure"></a>

### `eslint/nitpicker/no-stderr-as-failure`

Disallow treating any output on standard error as a failed subprocess.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-stderr-as-failure`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-stderr-as-failure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This treats any text on the standard error of a finished child process as a failure. Standard error also carries warnings, notices and progress: a JVM prints "Picked up JAVA_TOOL_OPTIONS" whenever that variable is set, Node.js prints deprecation warnings, package managers print update notices, so the check passes on one machine and fails in a container or CI image. Decide by the exit status (status !== 0, exitCode, the error of the callback) and keep standard error for the message.
- **See also:** [Java and Kotlin counterpart `StderrAsFailure`](java-pmd-nitpicker.md#pmd-stderrasfailure), [Python counterpart `stderr-as-failure`](python-nitpicker.md#python-rules-stderr-as-failure)

<a id="eslint-nitpicker-no-string-as-regex"></a>

### `eslint/nitpicker/no-string-as-regex`

Disallow passing a string to match(), matchAll() or search(), and building a regex from an unescaped runtime string.

- **Labels:** bug, security
- **Printed as:** `eslint-lint/nitpicker/no-string-as-regex`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-string-as-regex","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Use `includes`, `startsWith`, `indexOf` or `===` for plain text, or pass a RegExp (`/…/` or `new RegExp(pattern)`) when the string is meant as a pattern. `{{ method }}()` compiles a string argument as a regex, so `.`, `*`, `?`, `(` and the other metacharacters in it change what matches.
  - Escape `{{ value }}` with the project's escape helper (`escapeRegExp({{ value }})`, or `RegExp.escape` on a runtime that has it), interpolate a RegExp's `.source` when the value is meant as a pattern, or compare plain text with `includes` or `startsWith`. Built into this regex unescaped, the metacharacters in it change the pattern.

<a id="eslint-nitpicker-no-string-length-as-byte-count"></a>

### `eslint/nitpicker/no-string-length-as-byte-count`

Disallow comparing or stepping string length against a limit named in bytes.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-string-length-as-byte-count`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-string-length-as-byte-count","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `string.length` counts UTF-16 code units, not bytes, so non-ASCII text passes this byte limit or a chunk splits a multi-byte character. Measure with `Buffer.byteLength(text, "utf8")` and slice the encoded bytes instead of the string.

<a id="eslint-nitpicker-no-subtree-search-per-ancestor"></a>

### `eslint/nitpicker/no-subtree-search-per-ancestor`

Disallow searching every child or the whole subtree at each step of a walk up a parent chain.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-subtree-search-per-ancestor`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-subtree-search-per-ancestor","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This loop climbs from `{{name}}` towards the root and runs `{{search}}` at every level, so one lookup costs depth times width, and near the root that is the whole document or file. Check the kind of the level first and search only the levels that can answer (`closest(selector)` for an element), or keep the answer per level.
- **See also:** [Java and Kotlin counterpart `SubtreeSearchPerAncestor`](java-pmd-nitpicker.md#pmd-subtreesearchperancestor), [Python counterpart `subtree-search-per-ancestor`](python-nitpicker.md#python-rules-subtree-search-per-ancestor)

<a id="eslint-nitpicker-no-surrogate-splitting-cut"></a>

### `eslint/nitpicker/no-surrogate-splitting-cut`

Disallow truncating text by UTF-16 code units where the cut can split a surrogate pair.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-surrogate-splitting-cut`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-surrogate-splitting-cut","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This cuts text at a length counted in UTF-16 code units, so a cut between the two halves of a surrogate pair (an emoji, many CJK characters) leaves a lone surrogate that renders as a replacement character and fails strict UTF-8 encoding. Cut on code points (`Array.from(text).slice(0, max).join("")`) or on grapheme clusters with `Intl.Segmenter`, or step back over a high surrogate before cutting. Text that is ASCII by construction (ids, hashes, base64) is fine.
- **See also:** [Java and Kotlin counterpart `SurrogateSplittingCut`](java-pmd-nitpicker.md#pmd-surrogatesplittingcut), [Go counterpart `go-rules/byte-cut-splits-rune`](go-nitpicker.md#go-rules-byte-cut-splits-rune)

<a id="eslint-nitpicker-no-swapped-arguments"></a>

### `eslint/nitpicker/no-swapped-arguments`

Disallow an argument named like a different parameter of the called function.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-swapped-arguments`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-swapped-arguments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ passed }}` is passed as `{{ slot }}` and `{{ other }}` as `{{ otherSlot }}`; did you swap them? Pass the arguments in the order of the parameters.

<a id="eslint-nitpicker-no-switched-off-tests"></a>

### `eslint/nitpicker/no-switched-off-tests`

Ban test forms that switch a test off.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-switched-off-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-switched-off-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not leave a `todo` test: write the test, or delete the stub.
  - A literal condition switches the test off for good. Delete the test or make it run; a real platform condition such as `process.platform === "win32"` is allowed.
  - A fixed `skip` or `todo` option switches the test off for good. Delete the test or make it run; a real condition such as `{ skip: process.platform === "win32" }` is allowed.
  - An unconditional `skip()` or `todo()` in the test body switches the test off for good. Delete the test or make it run; a skip under a real condition such as `if (process.platform === "win32") { t.skip(); }` is allowed.

<a id="eslint-nitpicker-no-sync-node-api-in-async"></a>

### `eslint/nitpicker/no-sync-node-api-in-async`

Disallow synchronous Node APIs inside async functions and request handlers.

- **Labels:** performance, async
- **Printed as:** `eslint-lint/nitpicker/no-sync-node-api-in-async`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-sync-node-api-in-async`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-sync-node-api-in-async","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{api}}` blocks the event loop inside {{context}}, so every other request and task waits until it returns. Use {{alternative}}.
  - Await the promise version of this call. It yields to other work, so code that relied on the call finishing before anything else ran can now interleave.
  - Await an `access` check instead. It yields to other work, so the path can change between the check and its use, as it could before.

<a id="eslint-nitpicker-no-task-outliving-resource"></a>

### `eslint/nitpicker/no-task-outliving-resource`

Disallow starting a task that uses a resource without waiting for it before the block that disposes the resource ends.

- **Labels:** bug, reliability, async
- **Printed as:** `eslint-lint/nitpicker/no-task-outliving-resource`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-task-outliving-resource","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This task is detached with void, but the {{owner}} disposes {{name}} when the block ends, so the task can run on a closed resource. await the task before the block ends (await Promise.all([...]) for several), or open and close the resource inside the task. An exception fits only when the task owns the resource or the resource lives as long as the process.
  - This timer or microtask runs after the block ends, but the {{owner}} has disposed {{name}} by then. Resolve a promise from the callback and await it inside the block, or open and close the resource inside the callback. An exception fits only when the task owns the resource or the resource lives as long as the process.
  - This promise is never awaited, but the {{owner}} disposes {{name}} when the block ends, so the task can run on a closed resource. await the task before the block ends (await Promise.all([...]) for several), or open and close the resource inside the task. An exception fits only when the task owns the resource or the resource lives as long as the process.
  - This returns the promise without awaiting it, so the {{owner}} disposes {{name}} before the task finishes. Write return await ..., or await the task before the block ends (await Promise.all([...]) for several), or open and close the resource inside the task. An exception fits only when the task owns the resource or the resource lives as long as the process.

<a id="eslint-nitpicker-no-test-helpers-in-source"></a>

### `eslint/nitpicker/no-test-helpers-in-source`

Keep test helpers and fixtures out of production source roots.

- **Labels:** maintainability, tests
- **Printed as:** `eslint-lint/nitpicker/no-test-helpers-in-source`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-test-helpers-in-source`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-test-helpers-in-source","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This looks like a test helper ({{name}}), but it sits in production source, so it is mutation-tested and shipped. Tests in this project live under {{testRoot}}/, so move it to a test-support/ folder there ({{testRoot}}/test-support/). An exception fits only when it is real production code.
  - This looks like a test helper ({{name}}), but it sits in production source outside a test-support/ folder. Tests in this project sit next to the code, and test-only modules go in a test-support/ folder beside the code they serve: move it there. An exception fits only when it is real production code.

<a id="eslint-nitpicker-no-test-retry"></a>

### `eslint/nitpicker/no-test-retry`

Remove the retry: a test that passes on a later attempt hides a flaky or racy test. Fix the cause, such as waiting on the condition instead of a delay or isolating shared state.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-test-retry`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-test-retry","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Remove the retry: a test that passes on a later attempt hides a flaky or racy test. Fix the cause, such as waiting on the condition instead of a delay or isolating shared state.

<a id="eslint-nitpicker-no-throw"></a>

### `eslint/nitpicker/no-throw`

Disallow throw so expected failures are returned as discriminated unions.

- **Labels:** style
- **Printed as:** `eslint-lint/nitpicker/no-throw`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-throw","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Return a discriminated-union failure result (for example { kind: "failed", reason }) instead of throwing.

<a id="eslint-nitpicker-no-time-only-unique-name"></a>

### `eslint/nitpicker/no-time-only-unique-name`

Report a temp directory, file name or record id made unique only by the current time.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-time-only-unique-name`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-time-only-unique-name","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This temp path is unique only by the current time, so two calls in the same millisecond share one directory. Create it with `fs.mkdtemp(path.join(os.tmpdir(), "prefix-"))`.
  - This file name is unique only by the current time, so two writes in the same millisecond share one file. Add a random part (`crypto.randomUUID()`) or use `mkdtemp`.
  - This id is unique only by the current time, so two records made in the same millisecond share it. Use `crypto.randomUUID()` or add a unique part.

<a id="eslint-nitpicker-no-tri-state-boolean"></a>

### `eslint/nitpicker/no-tri-state-boolean`

Disallow a boolean that can also be undefined or null.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-tri-state-boolean`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-tri-state-boolean","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{ name }} is a boolean that can also be absent, so it has three states: true, false and nothing. Take a required `boolean`, or name each state in a union of string literals (`'on' | 'off' | 'auto'`).

<a id="eslint-nitpicker-no-truncating-pair-split"></a>

### `eslint/nitpicker/no-truncating-pair-split`

Disallow reading a key and a value from a split on ":" or "=" that drops the text after the second separator.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-truncating-pair-split`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-truncating-pair-split","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This reads two parts of a split on `{{separator}}`, so a value that contains `{{separator}}` (a URL, a message, a base64 `=`) loses everything after its second one. Cut at the first separator: `const i = text.indexOf("{{separator}}")` then `text.slice(0, i)` and `text.slice(i + 1)`, or `const [key, ...rest] = text.split("{{separator}}")` with `rest.join("{{separator}}")`. A limit does not help in JavaScript, `split(sep, 2)` also drops the rest. A format that cannot hold the separator twice takes an exception.
- **See also:** [Java and Kotlin counterpart `PairSplitDropsRest`](java-pmd-nitpicker.md#pmd-pairsplitdropsrest), [Python counterpart `pair-split-drops-rest`](python-nitpicker.md#python-rules-pair-split-drops-rest), [Go counterpart `go-rules/pair-split-drops-rest`](go-nitpicker.md#go-rules-pair-split-drops-rest)

<a id="eslint-nitpicker-no-truncating-split-limit"></a>

### `eslint/nitpicker/no-truncating-split-limit`

Report split(separator, limit) whose last part is read, because the rest of the text is dropped.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-truncating-split-limit`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-truncating-split-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - JavaScript `split(separator, limit)` drops the text after the last part, so a value that contains the separator is cut short. Split once at `indexOf(separator)` and `slice` both sides, or use `const [head, ...rest] = text.split(separator)` and `rest.join(separator)`.

<a id="eslint-nitpicker-no-type-lookup-per-node"></a>

### `eslint/nitpicker/no-type-lookup-per-node`

Test a node syntax-only before asking the type checker about it in a tree walk.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-type-lookup-per-node`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-type-lookup-per-node","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{method}}` runs in this {{walk}} before a syntax-only test that can skip the node without using the answer, so every node the test skips is type-checked for nothing. Type lookups are lazy, so asking about every node type-checks most of the program. Move the test before the lookup. An exception fits only when nearly every visited node passes the test.
  - `{{method}}` runs for every node this {{walk}} reaches, and its answer is only looked up in a collection built before the walk, so the wanted names are known up front. Type lookups are lazy, so asking about every node type-checks most of the program. Keep a set of the wanted names and test the node's name against it before the lookup. An exception fits only when nearly every visited node has a wanted name.

<a id="eslint-nitpicker-no-ui-framework-in-domain"></a>

### `eslint/nitpicker/no-ui-framework-in-domain`

Keep UI frameworks and UI state libraries out of domain/.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-ui-framework-in-domain`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-ui-framework-in-domain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - domain/ does not import a UI framework or UI state library (`{{source}}`): components, hooks and stores live in adapters/ (or shared/ui) and call the logic in domain/, which takes and returns plain values. An exception fits only when a framework requires this file in domain/.
  - domain/ does not render: JSX belongs to a component in adapters/ (or shared/ui), which calls the logic in domain/ and renders its plain result. An exception fits only when a framework requires this file in domain/.
  - domain/ does not import a UI framework or UI state library, here `{{framework}}` through `{{source}}`: components, hooks and stores live in adapters/ (or shared/ui) and call the logic in domain/, which takes and returns plain values. An exception fits only when a framework requires this file in domain/.

<a id="eslint-nitpicker-no-unanchored-affix-replace"></a>

### `eslint/nitpicker/no-unanchored-affix-replace`

Remove a suffix or prefix with an anchored check, not a string replace.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unanchored-affix-replace`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unanchored-affix-replace","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A string pattern replaces the first occurrence anywhere, so `blog.git.io` loses its `.git`. Anchor it: `name.replace(/\.git$/, "")`, or `endsWith` and `slice`.
  - A string pattern replaces the first occurrence anywhere, not the leading part. Check `startsWith` and `slice`, use an anchored pattern, or set the field on the parsed URL.
- **See also:** [Java and Kotlin counterpart `AffixRemovedByReplace`](java-nitpicker.md#pmd-affixremovedbyreplace), [Python counterpart `unanchored-affix-replace`](python-nitpicker.md#python-rules-unanchored-affix-replace), [Go counterpart `go-rules/unanchored-affix-replace`](go-nitpicker.md#go-rules-unanchored-affix-replace)

<a id="eslint-nitpicker-no-unatomic-writes"></a>

### `eslint/nitpicker/no-unatomic-writes`

Run related database writes in one transaction and write through the open one.

- **Labels:** reliability, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unatomic-writes`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unatomic-writes","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This writes through `{{client}}` inside the transaction opened by `{{opener}}`, so the write runs outside that transaction and is not rolled back with the others. Write through the callback parameter (or pass it down), not a client or repository from outside. An exception fits only when the write must survive a rollback.
  - This function awaits writes to `{{first}}` and `{{second}}` with no transaction, so a crash or a concurrent request between them leaves half-written state. Run the writes in one transaction and pass its manager down, or use one atomic statement (`upsert`, `insert ... on conflict`). An exception fits only when the writes are independent (an audit log, a best-effort cleanup).

<a id="eslint-nitpicker-no-unbatched-heavy-run"></a>

### `eslint/nitpicker/no-unbatched-heavy-run`

Disallow handing a whole unbounded file list to one memory-heavy type-aware run.

- **Labels:** performance, reliability
- **Printed as:** `eslint-lint/nitpicker/no-unbatched-heavy-run`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unbatched-heavy-run","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This hands a whole file list that grows with the project to one type-aware run (tsc, tsgo, tsgolint, a --type-aware linter). Such a run builds one program over every file it gets, so its memory grows with the project (5.4 GB for 4,400 files). Split the list into bounded batches (for example 500 files, each with the files that change the global scope) and run once per batch. Splitting only to stay under the command line limit does not bound memory.

<a id="eslint-nitpicker-no-unbounded-query-array"></a>

### `eslint/nitpicker/no-unbounded-query-array`

Disallow a runtime array expanded into an SQL in list or multi-row insert with no empty check, size check or chunking.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unbounded-query-array`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unbounded-query-array","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{name}} goes into the query as one bound parameter per element: an empty array renders in (), a syntax error, and PostgreSQL takes at most 65,535 bound parameters in one statement, so the query works in tests and fails on a large account. Return early when it is empty and send the whole array as one parameter (sql`id = any(${ids}::uuid[])`), or split it with the project's chunking helper. An exception fits only an array that its callers bound, such as a request field with a maximum length.
  - {{name}} is inserted as one multi-row statement that spends a bound parameter on every column of every row: an empty array fails, and PostgreSQL takes at most 65,535 bound parameters in one statement, so the query works in tests and fails on a large account. Return early when it is empty and insert in chunks with the project's chunking helper (for (const rows of chunk(items, 1000))). An exception fits only an array that its callers bound, such as a request field with a maximum length.

<a id="eslint-nitpicker-no-unchecked-positional-element"></a>

### `eslint/nitpicker/no-unchecked-positional-element`

Disallow unchecked array elements taken from a parameter in untyped JavaScript.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unchecked-positional-element`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unchecked-positional-element","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The element "{{name}}" is taken from an array of a parameter by position and used without a test. The function does not control the length of that array, so the element can be undefined (a converted parser error node, a missing child) and the failure shows up later, far from the cause. Test it for undefined, give it a default, or skip the item.

<a id="eslint-nitpicker-no-unchecked-response-json"></a>

### `eslint/nitpicker/no-unchecked-response-json`

Check the status of a fetch response before reading its body as JSON.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unchecked-response-json`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unchecked-response-json","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}.json()` runs before `{{name}}.ok` or the status is checked, so an HTML error page from a proxy fails as an opaque `SyntaxError` and the status is lost; check `{{name}}.ok` first, or read `{{name}}.text()` and parse it inside `try`.
- **See also:** [Java and Kotlin counterpart `UncheckedResponseBody`](java-nitpicker.md#pmd-uncheckedresponsebody), [Python counterpart `unchecked-response-json`](python-nitpicker.md#python-rules-unchecked-response-json), [Go counterpart `go-rules/unchecked-response-json`](go-nitpicker.md#go-rules-unchecked-response-json), [Rust counterpart `no-unchecked-response-json`](rust-nitpicker.md#rust-rules-no-unchecked-response-json)

<a id="eslint-nitpicker-no-unchecked-url-sink"></a>

### `eslint/nitpicker/no-unchecked-url-sink`

Require a runtime URL used as a link, frame source or navigation target to be checked for an http(s) scheme.

- **Labels:** security, react
- **Printed as:** `eslint-lint/nitpicker/no-unchecked-url-sink`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unchecked-url-sink","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Check the scheme before this runtime URL becomes a link, frame source or navigation target: a `javascript:` or `data:` value runs script when clicked. Use one helper that parses with `URL.parse` and returns the URL only for `http:` and `https:`.

<a id="eslint-nitpicker-no-uncleared-shared-mock"></a>

### `eslint/nitpicker/no-uncleared-shared-mock`

Report a mock shared by the tests of a file whose calls are counted and never cleared.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-uncleared-shared-mock`
- **Library versions:** `vitest` `<5.0.0`: a mock keeps its calls from one test to the next unless something clears it (from 5 the runner clears every mock before each test (clearMocks is on by default)). `vitest` `>=4.0.0`: vi.restoreAllMocks() and the restoreMocks setting leave the calls of a mock in place (before 4 they reset every mock).
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-uncleared-shared-mock","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` is shared by {{tests}} tests and keeps its calls between them, so `{{form}}` also counts the calls of earlier tests and the result depends on test order. Clear it before each test (`beforeEach(() => { {{reset}}; })`, or `clearMocks: true` in the runner config), or create the mock inside the test.

<a id="eslint-nitpicker-no-uncleared-timeout"></a>

### `eslint/nitpicker/no-uncleared-timeout`

Require a setTimeout started per call or per event to be cleared when its work finishes or its owner goes away.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-uncleared-timeout`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-uncleared-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This setTimeout rejects or aborts the promise after a delay, but its handle is dropped, so the timer stays armed after the promise settles another way and keeps the process and the closure alive. Keep the handle and clear it when the work settles (`finally`), on unmount (effect cleanup) or in dispose, or pass an AbortSignal the owner aborts. An exception fits only when the callback must run after the owner is gone.
  - This setTimeout in an event handler updates state and its handle is dropped, so it runs after the component unmounts and stacks when the handler runs again. Keep the id in a ref, clear it before starting a new one and in an effect cleanup. An exception fits only when the callback must run after the owner is gone.
  - This setTimeout in {{method}}() runs per event, calls back into the instance and its handle is dropped, so it fires after the instance is disposed and stacks when the method runs again. Keep the handle and clear it when the work settles (`finally`), on unmount (effect cleanup) or in dispose, or pass an AbortSignal the owner aborts. An exception fits only when the callback must run after the owner is gone.

<a id="eslint-nitpicker-no-unclosed-file-descriptor"></a>

### `eslint/nitpicker/no-unclosed-file-descriptor`

Require a file descriptor or FileHandle from open to be closed.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-unclosed-file-descriptor`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unclosed-file-descriptor","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The descriptor returned by this open call is dropped, so it stays open until the process exits and each call leaks one. To create or empty a file use writeFileSync(path, '') or await writeFile(path, ''); otherwise keep the descriptor and close it in finally. An exception fits only a descriptor that must stay open for the life of the process.
  - `{{name}}` is opened here and never closed in this function, so every call leaks a descriptor (and a descriptor handed to spawn as stdio stays open in the parent too). Close it in try { ... } finally { closeSync({{name}}); } (or await {{name}}.close()), or use await using for a FileHandle. An exception fits only a descriptor that must stay open for the life of the process.

<a id="eslint-nitpicker-no-uncoerced-request-input"></a>

### `eslint/nitpicker/no-uncoerced-request-input`

Disallow number, bigint, boolean and date fields read from the query string, path, headers or a multipart form without converting the text, and booleans cast from environment or URL text.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-uncoerced-request-input`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-uncoerced-request-input","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{field}} arrives from the {{source}} as text, so {{form}} rejects every request that sets it. Convert the text where the field is declared: {{fix}}.
  - {{field}} arrives from the {{source}} as text, but {{form}} claims otherwise and nothing at the declaration converts it. Convert it there with {{fix}}.
  - {{field}} arrives from the {{source}} as text, and {{form}} turns "false" into true. Compare the text instead: {{fix}}.

<a id="eslint-nitpicker-no-uncollected-tests"></a>

### `eslint/nitpicker/no-uncollected-tests`

Report test calls in a file the test runner never collects.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-uncollected-tests`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-uncollected-tests`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-uncollected-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This file defines tests but the test runner does not collect it, so they never run. {{collectIt}} An exception fits only when another test file runs it on purpose.

<a id="eslint-nitpicker-no-undefined-only-env-check"></a>

### `eslint/nitpicker/no-undefined-only-env-check`

Report environment variables tested only for undefined, which counts an empty value as set.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-undefined-only-env-check`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-undefined-only-env-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Test `{{name}}` for a value, not only for `undefined`: `{{name}}=` gives `''`, which passes this check, so the feature turns on with nothing to use. Write `if (!process.env.{{name}})`, add an `=== ''` test to the same condition, or parse the environment with a schema that rejects empty strings (`z.string().min(1)`). An exception fits only when an empty value is a real setting here.
  - Write `process.env.{{name}} || fallback`: `{{name}}=` gives `''`, which `??` and a destructuring default keep, so the fallback is skipped. A schema that rejects empty strings (`z.string().min(1)`) works too. An exception fits only when an empty value is a real setting here.

<a id="eslint-nitpicker-no-undefined-orm-filter"></a>

### `eslint/nitpicker/no-undefined-orm-filter`

Report a teardown bulk write filtered by a value that is still unset when setup fails.

- **Labels:** tests, bug
- **Printed as:** `eslint-lint/nitpicker/no-undefined-orm-filter`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-undefined-orm-filter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` has no value until a setup step or a test assigns it. If that fails, this teardown still runs, the client drops the `undefined` condition and `{{method}}` matches rows it should leave. Give it its value where it is declared, or return early when it is missing.

<a id="eslint-nitpicker-no-unencoded-url-part"></a>

### `eslint/nitpicker/no-unencoded-url-part`

Require values put into a URL template to be encoded, and bases to be joined with URL.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unencoded-url-part`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unencoded-url-part","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Encode this query value with `encodeURIComponent(value)`, or build the URL with `url.searchParams.set(name, value)`. A value with `&`, `#`, `+` or non-ASCII text changes the URL.
  - Encode this path segment with `encodeURIComponent(value)`: a value with `/`, `?`, `#` or `..` changes the route. Encode a key that keeps its slashes per segment.
  - This appends `?` to a URL that may already carry a query. Build it with `const url = new URL(base); url.searchParams.set(name, value)`.
  - A path that starts with `//` passed to `new URL(path, base)` replaces the host. Reject a path that does not start with a single `/` before building the URL.
  - Encode a user name or password put into a connection URL with `encodeURIComponent(value)`: `@`, `:`, `/` and `#` in it change the host.

<a id="eslint-nitpicker-no-unescaped-css-selector"></a>

### `eslint/nitpicker/no-unescaped-css-selector`

Disallow runtime values in a CSS selector without CSS.escape.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-unescaped-css-selector`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unescaped-css-selector","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A runtime value in a CSS selector can hold quotes, brackets, colons, dots or a leading digit and then throw or match the wrong elements. Write `#${CSS.escape(id)}` or `[data-name="${CSS.escape(name)}"]`.
  - This value is escaped by hand for a CSS selector, which covers only the characters the `replace` names. Use `CSS.escape(value)` instead.

<a id="eslint-nitpicker-no-unescaped-filter-value"></a>

### `eslint/nitpicker/no-unescaped-filter-value`

Disallow passing user text to a LIKE, contains, startsWith or regex filter without escaping its wildcards.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unescaped-filter-value`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unescaped-filter-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Escape `{{ value }}` before it goes into the `{{ operator }}` filter (`escapeSqlLikePattern({{ value }})` with `ESCAPE` where the dialect needs it, or `escapeRegExp` for a regex): `%`, `_`, `\` and regex characters in it match other rows. Use a full-text or equality filter instead, or take an exception when wildcards are an intended feature of the input.

<a id="eslint-nitpicker-no-unescaped-html-interpolation"></a>

### `eslint/nitpicker/no-unescaped-html-interpolation`

Disallow interpolating an unescaped value into an HTML string.

- **Labels:** bug, security
- **Printed as:** `eslint-lint/nitpicker/no-unescaped-html-interpolation`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unescaped-html-interpolation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Escape `{{ value }}` before it goes into this HTML string: a quote, `<` or `&` in it breaks the markup or injects script. Wrap it in an escaping helper (`escapeHtml({{ value }})`), build the markup with a template engine that escapes by default, or set it with DOM APIs (`textContent`, `setAttribute`). A value that is always an id or an enum can take an exception.
- **See also:** [Java and Kotlin counterpart `UnescapedHtmlValue`](java-nitpicker.md#pmd-unescapedhtmlvalue), [Python counterpart `unescaped-html-value`](python-nitpicker.md#python-rules-unescaped-html-value), [Go counterpart `go-rules/unescaped-html-value`](go-nitpicker.md#go-rules-unescaped-html-value)

<a id="eslint-nitpicker-no-unescaped-pattern-translation"></a>

### `eslint/nitpicker/no-unescaped-pattern-translation`

Disallow turning a glob, regex or LIKE pattern into another pattern language with replace calls that leave the target metacharacters unescaped.

- **Labels:** bug, security
- **Printed as:** `eslint-lint/nitpicker/no-unescaped-pattern-translation`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unescaped-pattern-translation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This chain of `replace` calls turns a glob or pattern into a regex without escaping the regex metacharacters first, so a `.`, `+`, `(` or `$` in the value changes what matches. Escape first (`escapeRegExp(value)`) and restore the wildcards from their escaped form (`\*\*` to `.*`), or tokenise the pattern and map each token, or use a glob library.
  - This chain of `replace` calls builds a SQL `LIKE` pattern without escaping `%`, `_` and the escape character first, so those characters in the value act as wildcards. Escape them (`replace(/[\\%_]/g, '\\$&')`) before mapping the wildcards, add `ESCAPE '\\'`, or tokenise the pattern and map each token.
- **See also:** [Java and Kotlin counterpart `PatternTranslation`](java-nitpicker.md#pmd-patterntranslation), [Python counterpart `pattern-translation`](python-nitpicker.md#python-rules-pattern-translation), [Go counterpart `go-rules/pattern-translation`](go-nitpicker.md#go-rules-pattern-translation)

<a id="eslint-nitpicker-no-unfiltered-soft-delete-read"></a>

### `eslint/nitpicker/no-unfiltered-soft-delete-read`

Apply the project's soft-delete or visibility filter to every read of a table that uses one.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unfiltered-soft-delete-read`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unfiltered-soft-delete-read","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This reads `{{table}}` without the soft-delete or visibility filter that most reads of that table apply ({{filter}}), so trashed or hidden rows can reach the result. Add the filter, or call the project helper that adds it. An exception fits a trash, restore, purge or admin query that reads those rows on purpose.

<a id="eslint-nitpicker-no-unguarded-cyclic-recursion"></a>

### `eslint/nitpicker/no-unguarded-cyclic-recursion`

Report a recursive walk over a graph that can contain cycles, with no visited set or depth limit.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-unguarded-cyclic-recursion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unguarded-cyclic-recursion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` recurses into `{{via}}` with no visited set or depth limit, so a cycle (a recursive type, a dependency graph, an error cause chain) overflows the stack. Pass a `Set` of visited values and return when the value is in it, or stop at a depth limit.
- **See also:** [Java and Kotlin counterpart `UnguardedCyclicRecursion`](java-pmd-nitpicker.md#pmd-unguardedcyclicrecursion)

<a id="eslint-nitpicker-no-unguarded-deleted-items"></a>

### `eslint/nitpicker/no-unguarded-deleted-items`

Skip the items the project's deleted or visibility flag marks when iterating a collection.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unguarded-deleted-items`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unguarded-deleted-items","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This `{{kind}}` over `{{type}}` does not skip the items that `{{flag}}` marks, which {{share}}% of the iterations over that type in this project do, so deleted items can reach the result. Skip them with {{allowed}}. An exception fits undo, trash, restore and sync code that reads flagged items on purpose.

<a id="eslint-nitpicker-no-unguarded-json-parse"></a>

### `eslint/nitpicker/no-unguarded-json-parse`

Report JSON.parse of file, storage or message text outside a try with a catch.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-unguarded-json-parse`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unguarded-json-parse","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This `JSON.parse` reads a file, web storage, a response body or a message, and a truncated write or an older value throws a SyntaxError nothing here handles. Parse inside `try { ... } catch { ... }` that returns a failure result or a default, then validate.

<a id="eslint-nitpicker-no-unguarded-option-list"></a>

### `eslint/nitpicker/no-unguarded-option-list`

Disallow building an option from a list that can be empty without checking it.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unguarded-option-list`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unguarded-option-list","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This option takes its value from a list that a filter or a listing in this function can leave empty, and nothing checks its length. With an empty list the tool gets an empty value (--dir '') or takes the next flag as the value, and most tools then fall back to their default (the working directory, every file) or reject the run. Check the list first and skip the option, or the run, when it is empty.
  - This configuration block takes files from a list that a filter or a listing in this function can leave empty, and nothing checks its length. ESLint rejects a block with an empty files array, and the whole configuration fails to load. Leave the block out when the list is empty.
- **See also:** [Java and Kotlin counterpart `UnguardedOptionList`](java-pmd-nitpicker.md#pmd-unguardedoptionlist), [Python counterpart `unguarded-option-list`](python-nitpicker.md#python-rules-unguarded-option-list)

<a id="eslint-nitpicker-no-unguarded-recursion-entry"></a>

### `eslint/nitpicker/no-unguarded-recursion-entry`

Disallow an entry point into a recursion that skips the re-entry guard its sibling uses.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-unguarded-recursion-entry`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unguarded-recursion-entry","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - '{{name}}' enters the same recursion as '{{guarded}}' (both call a function that calls them back), but only '{{guarded}}' checks '{{guard}}' before going on. A turn that comes in through '{{name}}' is never refused, so nested input makes each turn redo the whole recursion and the work grows exponentially. Check the same guard in '{{name}}', or route it through '{{guarded}}'.
- **See also:** [Java and Kotlin counterpart `UnguardedRecursionEntry`](java-pmd-nitpicker.md#pmd-unguardedrecursionentry)

<a id="eslint-nitpicker-no-unguarded-registry-delete"></a>

### `eslint/nitpicker/no-unguarded-registry-delete`

Require a teardown that deletes a registry entry by key to check that the entry is still its own registration.

- **Labels:** bug, reliability
- **Printed as:** `eslint-lint/nitpicker/no-unguarded-registry-delete`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unguarded-registry-delete","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{map}}.delete({{key}}) runs later, in a teardown of the call that did {{map}}.set({{key}}, {{value}}), without checking that the entry is still {{value}}. If a newer registration took the same key in between, this teardown removes it. Check first: `if ({{map}}.get({{key}}) === {{value}}) { {{map}}.delete({{key}}); }`. An exception fits only when the key can never be registered twice.

<a id="eslint-nitpicker-no-unhandled-request-passthrough"></a>

### `eslint/nitpicker/no-unhandled-request-passthrough`

Make a mock server fail on a request that no handler matches.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/no-unhandled-request-passthrough`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unhandled-request-passthrough","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This mock server sends a request that no handler matches to the real network, so a test can depend on a live service and pass or fail with it. Listen with `onUnhandledRequest: 'error'`.

<a id="eslint-nitpicker-no-unhandled-url-parse"></a>

### `eslint/nitpicker/no-unhandled-url-parse`

Require new URL(text) and decodeURI(Component)(text) on runtime text to be checked, parsed without throwing, or wrapped in a try.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-unhandled-url-parse`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unhandled-url-parse","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Handle the failure of this decode: `decodeURIComponent(text)` and `decodeURI(text)` throw `URIError: URI malformed` on a `%` that does not start a valid escape (`100%.png`, a stray `%` in a cookie, query value or path), so one odd request or file crashes the middleware or fails the build. Wrap the call in a `try` with a `catch` that keeps the raw text or answers 400, or call a helper that does (`safeDecode`, `tryDecode`). Constant text and text built by `encodeURIComponent` in the same call are fine.
  - Parse this text with `URL.parse(text)` (null when it is not a URL), check `URL.canParse(text)` first, or build the URL in a `try` whose catch handles the failure. `new URL(text)` throws a TypeError on text that is not an absolute URL (no scheme, a bad host, `//` against a base), so one odd stored, user or header value turns this call into an error response. Constant text and a base are fine, and so are a `URL` value, an already parsed `.href`, `.url` or `.origin`, and `new URL(path, import.meta.url)`.

<a id="eslint-nitpicker-no-unhandled-void-promise"></a>

### `eslint/nitpicker/no-unhandled-void-promise`

Disallow `void` on a promise whose rejection nothing handles.

- **Labels:** reliability, async
- **Printed as:** `eslint-lint/nitpicker/no-unhandled-void-promise`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unhandled-void-promise","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `void` discards this promise, so nothing handles its rejection and Node.js exits on an unhandled rejection by default. Await it, or call an async function whose whole body is a `try` with a `catch` that logs and does not rethrow: `void sendReport(id);` with `async function sendReport(id) { try { await report(id); } catch (error) { logger.error({ error }, "report failed"); } }`. A detached-work runner the project already has can be named in nitpicker.config.json under `conventions` as `"typescript.detachedWorkRunners": ["runDetached"]`.

<a id="eslint-nitpicker-no-unindexed-foreign-key"></a>

### `eslint/nitpicker/no-unindexed-foreign-key`

Disallow a many-to-one relation or a Drizzle foreign key with no index that starts with its column, when the schema is not built from migrations.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unindexed-foreign-key`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-unindexed-foreign-key`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unindexed-foreign-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Add an index on the foreign-key column. With schema sync this creates the index on the next start, so check the table size first.
  - The many-to-one relation {{property}} has no index on its join column. Add @Index() to the relation, or a class @Index whose first column is it. Only MySQL indexes a foreign-key column by itself; PostgreSQL, SQL Server and SQLite do not, so every delete of a referenced row, and every join or lookup by the column, scans the whole table once it grows. An exception fits only when the table is known to stay small.
  - The many-to-one relation {{property}} has no index on its foreign-key column. Add index: true to @ManyToOne, @Index() or @Unique() on the property, or a class @Index or @Unique whose first property is it. Only MySQL indexes a foreign-key column by itself; PostgreSQL, SQL Server and SQLite do not, so every delete of a referenced row, and every join or lookup by the column, scans the whole table once it grows. An exception fits only when the table is known to stay small.
  - The foreign key on {{property}} has no index that starts with it. Add index().on({{columns}}) to the table's extra config, or .unique() on a single column. Only MySQL indexes a foreign-key column by itself; PostgreSQL, SQL Server and SQLite do not, so every delete of a referenced row, and every join or lookup by the column, scans the whole table once it grows. An exception fits only when the table is known to stay small.
- **See also:** [Java and Kotlin counterpart `JpaUnindexedForeignKey`](java-pmd-nitpicker.md#pmd-jpaunindexedforeignkey), [Python counterpart `unindexed-foreign-key`](python-nitpicker.md#python-rules-unindexed-foreign-key), [Go counterpart `go-rules/unindexed-foreign-key`](go-nitpicker.md#go-rules-unindexed-foreign-key)

<a id="eslint-nitpicker-no-uninjectable-delay"></a>

### `eslint/nitpicker/no-uninjectable-delay`

{{timer}} waits {{name}} ({{value}} ms), a module constant that exported "{{owner}}" cannot override, so a test must wait it out or fake timers. Accept the delay as an option with {{name}} as its default, for example "{ delayMs = {{name}} } = {}". An exception fits only when the delay is deliberately fixed.

- **Labels:** tests, maintainability
- **Printed as:** `eslint-lint/nitpicker/no-uninjectable-delay`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-uninjectable-delay","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{timer}} waits {{name}} ({{value}} ms), a module constant that exported "{{owner}}" cannot override, so a test must wait it out or fake timers. Accept the delay as an option with {{name}} as its default, for example "{ delayMs = {{name}} } = {}". An exception fits only when the delay is deliberately fixed.
- **See also:** [Java and Kotlin counterpart `UninjectableDelay`](java-nitpicker.md#pmd-uninjectabledelay), [Python counterpart `uninjectable-delay`](python-nitpicker.md#python-rules-uninjectable-delay), [Go counterpart `go-rules/uninjectable-delay`](go-nitpicker.md#go-rules-uninjectable-delay)

<a id="eslint-nitpicker-no-union-order-dependence"></a>

### `eslint/nitpicker/no-union-order-dependence`

Do not let a result depend on the order the type checker lists union or intersection members in.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-union-order-dependence`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-union-order-dependence","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{form}} picks a union or intersection member by its place in the list (for a map, the last entry with the same key wins), and the compiler does not promise that order: TypeScript 6 lists members in the order their types were created, TypeScript 7 sorts them, so the same source gives a different result. Choose by something the source decides (the declaration's file and position, or a name), or compare all members. An exception fits only when every member that can be picked gives the same result.
  - Comparing `typeToString` text with union text depends on the order the compiler prints union members in, which differs between compiler versions (`A | B` or `B | A`). Compare the types with `checker.isTypeAssignableTo` or by symbol instead.

<a id="eslint-nitpicker-no-unisolated-job-loop"></a>

### `eslint/nitpicker/no-unisolated-job-loop`

Isolate each item of a scheduled or queue job so one failing item does not stop the rest.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-unisolated-job-loop`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unisolated-job-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This loop in the {{job}} awaits {{work}} for each item with no per-item `try`/`catch` or `.catch(...)`, so the first item that throws skips every item after it until the next run, and an item that keeps failing blocks the rest for good. Catch and record the failure per item (`try { ... } catch (error) { logger.error(...) }` or `.catch((error) => logger.error(error))`), enqueue one job per item, or use `Promise.allSettled` and report the failures. An exception fits only when the whole run must fail so that it is retried.

<a id="eslint-nitpicker-no-unknown-in-domain"></a>

### `eslint/nitpicker/no-unknown-in-domain`

Disallow the unknown type in parameter and property types of domain code.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-unknown-in-domain`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unknown-in-domain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - domain/ code takes typed values, not unknown (also through a type alias). Write a readonly type for this value in domain/; adapters/ parses the input with {{phrase}} and passes the result in (the parsed value is assignable to a readonly type; do not import the schema type from adapters/). A caught error may be typed unknown as `cause` or `error`. An exception fits only when the value is genuinely opaque.

<a id="eslint-nitpicker-no-unknown-main-folder"></a>

### `eslint/nitpicker/no-unknown-main-folder`

Allow only features, shared and the composition root under src/main.

- **Labels:** maintainability
- **Printed as:** `eslint-lint/nitpicker/no-unknown-main-folder`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unknown-main-folder","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - '{{folder}}' sits directly in src/main/, which holds only features/, shared/ and the composition root (composition-root.ts, main.ts, server.ts) and index.ts. Move it into the feature that uses it, or into shared/ when several features need it. An exception fits only when the file is deliberate.
  - '{{folder}}/' is not a layer of this layout. Under src/main/ put code in features/\<name>/ (domain/ for pure logic, adapters/ for I/O), in shared/ when several features need it, or in the composition root. An exception fits only when this folder is deliberate.
  - '{{folder}}/' is not a layer of a feature. A feature holds domain/ for pure logic and adapters/ for I/O (and ui/ for components in a React project), and its public index.ts. An exception fits only when this folder is deliberate.
  - '{{folder}}' sits directly in a feature folder, which holds only its public index.ts besides domain/ and adapters/ (and ui/ for components in a React project). Move it into domain/ if it is pure logic or adapters/ if it does I/O. An exception fits only when the file is deliberate.

<a id="eslint-nitpicker-no-unknown-tree-sitter-field"></a>

### `eslint/nitpicker/no-unknown-tree-sitter-field`

Disallow tree-sitter field names that the grammar does not define.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unknown-tree-sitter-field`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unknown-tree-sitter-field","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The grammar does not define a field "{{field}}"{{where}}, so this lookup always comes back empty and nothing fails. Check the field name against node-types.json of the grammar (the node type may have no fields at all, like a pattern without a name field), or read the child by position or type.

<a id="eslint-nitpicker-no-unmapped-exception"></a>

### `eslint/nitpicker/no-unmapped-exception`

Require every exception a NestJS handler can throw to map to a client status.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/no-unmapped-exception`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unmapped-exception","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{handler}}` can throw `{{error}}`{{path}}, which no exception filter in scope maps, so the client gets a 500 and the error tracker is paged. Give the class a status once: extend `HttpException` or one of its subclasses (`NotFoundException`, `ForbiddenException`, `BadRequestException`), or catch it in the shared filter with `@Catch({{error}})` registered through `APP_FILTER`. An exception fits only when this class is a server error.

<a id="eslint-nitpicker-no-unordered-query"></a>

### `eslint/nitpicker/no-unordered-query`

Disallow a page of rows (limit, offset, take, skip or a cursor) or an array_agg/json_agg list with no ORDER BY, whose order is undefined.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unordered-query`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unordered-query","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{form}} picks a page of rows that has no ORDER BY, so which rows come back, and in which order, is up to the database and can change between runs. Order on a unique key before the page, or add a tie-breaker after a non-unique key: .orderBy('createdAt', 'desc').orderBy('id'). An exception fits only a query whose rows are known to come back in one order anyway, such as a primary-key lookup.
  - {{form}} builds a list with no ORDER BY, so its elements come back in whatever order the database reads them, and a test that compares the whole list can fail at random. Order inside the aggregate (json_agg(t ORDER BY t.name), eb.fn.jsonAgg('t').orderBy('t.name')) or give jsonArrayFrom a subquery with orderBy. An exception fits only a nested list that is a set, whose callers never depend on its order; add the path to "exceptions" with that reason.

<a id="eslint-nitpicker-no-unowned-async-assertion"></a>

### `eslint/nitpicker/no-unowned-async-assertion`

Require tests to wait for the callbacks that hold their assertions.

- **Labels:** tests, async
- **Printed as:** `eslint-lint/nitpicker/no-unowned-async-assertion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unowned-async-assertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This assertion runs in a `{{host}}` callback the test does not wait for: the test function returns first, so a failure is lost or blamed on another test. Await a promise the callback resolves, or fake the timers and advance them past it in the test. An exception fits only when the test waits for the callback in a way nitpicker cannot see.
  - This assertion runs in a `{{host}}` callback the test does not wait for: the test function returns first, so a failure is lost or blamed on another test. Await a promise the callback resolves, or `await` after scheduling it so it runs before the test ends. An exception fits only when the test waits for the callback in a way nitpicker cannot see.
  - This assertion runs in a `{{host}}` handler, and nothing after it in the test triggers the event or waits for it, so the event can arrive after the test has finished and a failure is lost or blamed on another test. Trigger the event in the test after adding the handler, or await it (`await once(emitter, 'ready')`, or a promise the handler resolves). An exception fits only when the test waits for the callback in a way nitpicker cannot see.
  - This assertion runs in the callback of `{{host}}`, which Node calls after the test function returns, so a failure is lost or blamed on another test. Await the promise form of the API (`node:fs/promises`, `util.promisify`) instead. An exception fits only when the test waits for the callback in a way nitpicker cannot see.

<a id="eslint-nitpicker-no-unpaged-listing"></a>

### `eslint/nitpicker/no-unpaged-listing`

Follow the page marker of an object-store or search listing.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unpaged-listing`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unpaged-listing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - An object-store listing returns one page (1000 keys) and the rest is ignored. Use the paginator (`paginateListObjectsV2`), or loop on `NextContinuationToken` and `IsTruncated`. An existence check passes `MaxKeys: 1`.
  - RediSearch `FT.SEARCH` returns 10 documents by default, so the rest is ignored. Pass `LIMIT: { from: 0, size: n }` and loop on the offset until a page comes back short.
- **See also:** [Java and Kotlin counterpart `UnpagedListing`](java-nitpicker.md#pmd-unpagedlisting), [Python counterpart `unpaged-listing`](python-nitpicker.md#python-rules-unpaged-listing), [Go counterpart `go-rules/unpaged-listing`](go-nitpicker.md#go-rules-unpaged-listing)

<a id="eslint-nitpicker-no-unpinned-assertion"></a>

### `eslint/nitpicker/no-unpinned-assertion`

Require node:assert, Chai and Sinon assertions to pin the value.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-unpinned-assertion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unpinned-assertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{form}}` passes for many values. Assert the exact value with {{exact}}. An exception fits only when the value cannot be pinned.
  - `{{form}}` without the expected error passes for any failure. Pass the error class or message: `assert.throws(run, { message: '...' })`, `expect(run).to.throw(SpecificError, '...')` or `.rejectedWith(SpecificError, '...')`. An exception fits only when the value cannot be pinned.
  - A literal passed as the value under test can never fail. Pass the value the code under test returns as the first argument of `{{form}}`. An exception fits only when the value cannot be pinned.
  - A bare `{{form}}` check passes for a call with any arguments. Assert them with `calledWith(...)`: `sinon.assert.calledWith(spy, ...)` or `expect(spy).to.have.been.calledWith(...)`. An exception fits only when the arguments cannot be pinned.

<a id="eslint-nitpicker-no-unreleased-solver"></a>

### `eslint/nitpicker/no-unreleased-solver`

Disallow a z3 Solver, Optimize or Fixedpoint created per check and not released on every path.

- **Labels:** reliability, performance
- **Printed as:** `eslint-lint/nitpicker/no-unreleased-solver`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unreleased-solver","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This solver is created for one check in code that runs many times, and release() is not called on every path. Its native (WebAssembly) memory is freed only when the JavaScript object is garbage collected, which a small worker heap rarely does, so repeated checks pile up native memory that never shrinks. Call release() in a finally after the check.

<a id="eslint-nitpicker-no-unresolved-relative-url"></a>

### `eslint/nitpicker/no-unresolved-relative-url`

Require a Location header or a path to be resolved against a base before use.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-unresolved-relative-url`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unresolved-relative-url","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A `Location` header may be a path (`/v2/file`). Resolve it against the request URL first: `new URL(location, requestUrl)`.
  - `Response.redirect` needs an absolute URL, and this value is a path. Resolve it against the request URL: `Response.redirect(new URL(path, request.url))`.
  - `new URL(path)` with one argument throws `Invalid URL` for a path. Pass the base: `new URL(path, base)`.

<a id="eslint-nitpicker-no-unsafe-deserialization"></a>

### `eslint/nitpicker/no-unsafe-deserialization`

Disallow rebuilding code or objects from untrusted data.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-unsafe-deserialization`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unsafe-deserialization","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` rebuilds functions from the data it reads, so a crafted payload runs code. Read the data as JSON, `JSON.parse(text)`, and check it against a schema (zod, valibot) into a typed value. An exception fits only when this process alone writes and reads the data.
  - `v8.deserialize(v8.serialize(value))` copies a value through the structured-clone bytes. Copy it with `structuredClone(value)`, which keeps `Map`, `Set`, `Date` and cycles and parses no bytes. An exception fits only when you need the v8 wire format here.
  - `yaml.{{name}}` in js-yaml 3 loads with `DEFAULT_FULL_SCHEMA`, so `!!js/function` tags build functions from the text. Use `yaml.safeLoad(text)` (or pass `{ schema: yaml.JSON_SCHEMA }`), or upgrade to js-yaml 4 where `load` is safe, and check the result against a schema. An exception fits only when you need custom tags.
  - `v8.{{name}}` trusts its bytes as a structured clone of the writer. Read untrusted input as JSON, `JSON.parse(text)`, and check it against a schema (zod, valibot). An exception fits only when this process alone writes and reads the bytes.
  - `{{name}}` runs text as code, and a vm context is not a security boundary. Do not execute data: look the behavior up in a table keyed by name, or read the data as JSON and check it against a schema. A fixed string literal is allowed. An exception fits only when the text is trusted and cannot be a literal.
  - `{{name}}` lets YAML tags build arbitrary objects and call functions. Load YAML with the default safe schema, `yaml.load(text)` in js-yaml 4 (`JSON_SCHEMA` or `CORE_SCHEMA` for plain data), and check the result against a schema. An exception fits only when you need custom tags.
  - `{{name}}: true` compiles functions stored in the document, so a crafted document runs code. Leave it off and store plain data. An exception fits only when you must read stored functions.
  - `noent: true` expands external XML entities, so a crafted document can read local files (XXE). Leave it off, which is the default, and parse the XML as data. An exception fits only when the XML is produced by this process.

<a id="eslint-nitpicker-no-unsafe-path-join"></a>

### `eslint/nitpicker/no-unsafe-path-join`

Require a containment check when a file path is built from a parameter.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-unsafe-path-join`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unsafe-path-join","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A path built from a parameter can leave the base directory with `../`. Resolve it into a variable and check containment on that variable in an `if` that returns or throws: `const full = path.resolve(base, name); if (!full.startsWith(base + path.sep)) { return { kind: 'outside-base' }; }`. An exception fits only when the parameter is a fixed file name.

<a id="eslint-nitpicker-no-unscoped-record-access"></a>

### `eslint/nitpicker/no-unscoped-record-access`

Scope a record read or change by a request id with the owner field the project's other queries use.

- **Labels:** security, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unscoped-record-access`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unscoped-record-access","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This query on `{{model}}` takes `{{id}}` from the request but its filter has no `{{fields}}`, which {{share}}% of the project's queries on it carry, so a caller who knows or guesses an id reaches another owner's record. Add the field from the authenticated caller to the filter, or check the record's owner or the caller's access before using it. An exception fits admin and internal code that reads across owners on purpose.

<a id="eslint-nitpicker-no-unstripped-remote-text"></a>

### `eslint/nitpicker/no-unstripped-remote-text`

Disallow printing socket or network text to the terminal without stripping control sequences.

- **Labels:** bug, security
- **Printed as:** `eslint-lint/nitpicker/no-unstripped-remote-text`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unstripped-remote-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Text from a socket message or network response can hold ANSI or control sequences that rewrite earlier terminal lines or hide output. Strip them first with `util.stripVTControlCharacters(text)` or print `JSON.stringify(text)`.

<a id="eslint-nitpicker-no-untrimmed-request-text"></a>

### `eslint/nitpicker/no-untrimmed-request-text`

Disallow request text that reaches a search, filter or lookup without being trimmed, unless the application trims request text in one place.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-untrimmed-request-text`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-untrimmed-request-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{name}} comes from the request untrimmed and reaches a lookup, so a padded value finds nothing. Call .trim() on it, or trim in one place: a global pipe, interceptor or middleware, a zod schema that trims (z.string().trim()), or a @Transform that trims the DTO field.
- **See also:** [Spring counterpart `untrimmed-request-text`](java-nitpicker.md#spring-untrimmed-request-text), [Python counterpart `untrimmed-request-text`](python-nitpicker.md#python-rules-untrimmed-request-text), [Go counterpart `go-rules/untrimmed-request-text`](go-nitpicker.md#go-rules-untrimmed-request-text)

<a id="eslint-nitpicker-no-unused-dom-environment"></a>

### `eslint/nitpicker/no-unused-dom-environment`

This test file declares {{environment}} but never uses the DOM. Change the directive to `{{directive}} node` or remove it. An exception fits only when the file uses the DOM in a way nitpicker cannot see.

- **Labels:** tests, performance
- **Printed as:** `eslint-lint/nitpicker/no-unused-dom-environment`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unused-dom-environment","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This test file declares {{environment}} but never uses the DOM. Change the directive to `{{directive}} node` or remove it. An exception fits only when the file uses the DOM in a way nitpicker cannot see.
  - This test file declares {{environment}} but never uses the DOM, and the project default is a DOM environment too. Change the directive to `{{directive}} node`. An exception fits only when the file uses the DOM in a way nitpicker cannot see.
  - This test file runs in {{environment}}, the project default, but never uses the DOM. Add `/** {{directive}} node */` here, or default to node and add `/** {{directive}} {{environment}} */` to DOM tests. An exception fits only when the file uses the DOM in a way nitpicker cannot see.
  - This test file runs with {{environment}}, which {{setupPlace}} registers for every test file through `{{setup}}`, but never uses the DOM. Remove `{{setup}}` from {{setupPlace}}, then import it at the top of the test files that use the DOM, or move those files to {{separateRun}} that registers it. An exception fits only when the file uses the DOM in a way nitpicker cannot see.
  - This test file registers {{environment}} by importing `{{directive}}` but never uses the DOM. Remove the import. An exception fits only when the file uses the DOM in a way nitpicker cannot see.

<a id="eslint-nitpicker-no-unvalidated-schema-field"></a>

### `eslint/nitpicker/no-unvalidated-schema-field`

Disallow unchecked fields (z.unknown(), v.any(), Joi.any(), Type.Unknown() and the like) and objects that keep unknown keys in the schemas of every validation library the preset knows.

- **Labels:** security, maintainability
- **Printed as:** `eslint-lint/nitpicker/no-unvalidated-schema-field`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unvalidated-schema-field","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{factory}} lets any value of this field through unchecked. Validate the field in the schema, e.g. {{example}}. An exception fits only when the field is genuinely opaque.
  - z.custom() without a check function is a cast, not a validator. Pass the check, z.custom\<T>((value) => ...), or build the schema from validating parts. An exception fits only when the value is genuinely opaque.
  - {{form}} lets unknown keys through unvalidated. Use {{allowed}}. An exception fits only when the extra keys are genuinely opaque.

<a id="eslint-nitpicker-no-unversioned-orm-entity"></a>

### `eslint/nitpicker/no-unversioned-orm-entity`

Disallow ORM entities that are loaded and saved again without an optimistic-lock version column.

- **Labels:** bug, persistence
- **Printed as:** `eslint-lint/nitpicker/no-unversioned-orm-entity`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-unversioned-orm-entity","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{entity}}` is loaded and saved again without a version column, so two requests that update the same row both succeed and the later one silently overwrites the earlier one. Add `@VersionColumn() version!: number` to the entity: TypeORM then fails the stale save with an error. An exception fits only when concurrent writers of the table are ruled out another way, such as a pessimistic lock or a single writer.
  - `{{entity}}` is loaded and saved again without a version property, so two requests that update the same row both succeed and the later one silently overwrites the earlier one. Add `@Property({ version: true }) version!: number` to the entity: MikroORM then fails the stale flush with an OptimisticLockError. An exception fits only when concurrent writers of the table are ruled out another way, such as a pessimistic lock or a single writer.
  - `{{entity}}` is loaded and saved again without a version column, so two requests that update the same row both succeed and the later one silently overwrites the earlier one. Set `version: true` in the model options (`Model.init(attributes, { sequelize, version: true })`, or `@Table({ version: true })`): Sequelize then fails the stale save with an OptimisticLockError. An exception fits only when concurrent writers of the table are ruled out another way, such as a pessimistic lock or a single writer.
- **See also:** [Java and Kotlin counterpart `JpaVersion`](java-pmd-nitpicker.md#pmd-jpaversion), [Python counterpart `unversioned-orm-entity`](python-nitpicker.md#python-rules-unversioned-orm-entity)

<a id="eslint-nitpicker-no-use-after-await-when-disposed"></a>

### `eslint/nitpicker/no-use-after-await-when-disposed`

Report an async method of a disposable class that fires an event or starts a resource after an await without checking the disposed flag.

- **Labels:** bug, reliability, async
- **Printed as:** `eslint-lint/nitpicker/no-use-after-await-when-disposed`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-use-after-await-when-disposed","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This async method of a class with `{{flag}}` {{kind}} after an `await` without checking it, so it can run on an object disposed while it waited. Check `if (this.{{flag}}) return;` after the await, before this use. An exception fits only when dispose waits for the method.

<a id="eslint-nitpicker-no-utc-date-as-local-date"></a>

### `eslint/nitpicker/no-utc-date-as-local-date`

Report the UTC date cut out of toISOString() where it is used as the calendar date of the user.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-utc-date-as-local-date`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-utc-date-as-local-date","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `toISOString()` is in UTC, so this is the calendar date in UTC, used here as {{use}}: for part of every day it is yesterday or tomorrow for the person who reads or enters the date (already tomorrow in the evening in the Americas, still yesterday in the morning in Asia). Format the date in their time zone instead: `new Intl.DateTimeFormat("en-CA").format(new Date())` gives the local `YYYY-MM-DD` in a browser or command line tool (pass `timeZone` on a server), or use `format(new Date(), "yyyy-MM-dd")` of the date library in use. An exception fits only when the day is meant to change at midnight UTC.

<a id="eslint-nitpicker-no-wait-for-with-fake-timers"></a>

### `eslint/nitpicker/no-wait-for-with-fake-timers`

Use an explicit completion signal or advanceTimersByTimeAsync and a direct assertion; waitFor advances fake time.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-wait-for-with-fake-timers` and `coding-standards/nitpicker/no-wait-for-with-fake-timers`
- **Analyzers:** `eslint-lint` and `coding-standards`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-wait-for-with-fake-timers","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Use an explicit completion signal or advanceTimersByTimeAsync and a direct assertion; waitFor advances fake time.
  - Use an explicit completion signal or mock.timers.tick and a direct assertion; waitFor polls on timers that mock.timers has replaced, so it never settles.
  - Use an explicit completion signal or `await clock.tickAsync(ms)` and a direct assertion; waitFor polls on timers that the sinon fake clock has replaced, so it never settles.

<a id="eslint-nitpicker-no-wall-clock-bound-in-tests"></a>

### `eslint/nitpicker/no-wall-clock-bound-in-tests`

Keep bounds under one second on measured run time out of tests.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/no-wall-clock-bound-in-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-wall-clock-bound-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This test asserts a limit below one second on measured time: an upper bound fails whenever the machine is slow (a busy CI runner, a garbage collection pause or a cold cache), and a lower bound fails when a timer or a coarse clock fires early. Assert the behaviour instead (the calls made, or the work counted), and keep speed checks in a benchmark.

<a id="eslint-nitpicker-no-wall-clock-elapsed"></a>

### `eslint/nitpicker/no-wall-clock-elapsed`

Measure elapsed time and timeouts with a monotonic clock.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-wall-clock-elapsed`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-wall-clock-elapsed","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` is read from the wall clock and the elapsed time is compared or recorded, but the clock jumps with NTP corrections, so a timeout fires early or never and a duration turns negative; use `performance.now()`.
- **See also:** [Java and Kotlin counterpart `WallClockElapsed`](java-nitpicker.md#pmd-wallclockelapsed), [Python counterpart `wall-clock-elapsed`](python-nitpicker.md#python-rules-wall-clock-elapsed), [Go counterpart `go-rules/wall-clock-elapsed`](go-nitpicker.md#go-rules-wall-clock-elapsed)

<a id="eslint-nitpicker-no-wasted-collection-step"></a>

### `eslint/nitpicker/no-wasted-collection-step`

Disallow collection and promise steps that copy for nothing or walk the data twice, where a single step says the same.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-wasted-collection-step`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-wasted-collection-step","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `filter(...)` builds a whole array here only to take its first item. Use `find(...)`, which stops at the first match.
  - `find(...)` is only tested for a match here. Use `some(...)`, which says so and also counts a match whose value is falsy.
  - `map(...).flat()` walks the items twice and builds an array in between. Use `flatMap(...)`.
  - This spread copies {{what}} into a new array. Drop the spread and use the value itself.
  - Spreading `undefined` or `null` adds nothing, so the `{{operator}} {}` fallback is not needed: spread the value itself.
  - `{{method}}` already answers {{answer}} for an empty array, so this length check adds nothing. Drop it.
  - `Promise.{{method}}` over one promise only waits for that promise. {{advice}}
  - This `await` waits for its promise before `Promise.{{method}}` sees it, so the promises no longer run together. Pass the promise without `await`.
  - Remove the `await` so this promise starts together with the others.
  - Await the promise itself instead of wrapping it.

<a id="eslint-nitpicker-no-weak-assertion"></a>

### `eslint/nitpicker/no-weak-assertion`

Require tests to pin the value, its contents or length, and the call arguments instead of a weak check.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/no-weak-assertion`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-weak-assertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{found}}` passes for any value but {{absent}}, the same weak check as `not.toBeNull`. Assert the value itself with `toBe` or `toEqual`, such as `expect(user).toEqual({ id: 1 })`. An exception fits only when the value cannot be pinned.
  - `{{found}}` passes for any value but {{absent}}. Assert the value itself, such as `assert.deepStrictEqual(user, { id: 1 })` or `assert.strictEqual(user.id, 1)`. An exception fits only when the value cannot be pinned.
  - `{{found}}` passes for any non-empty value. Assert the contents or the exact length, such as `expect(rows).toEqual([...])` or `expect(rows).toHaveLength(3)`. An exception fits only when the value cannot be pinned.
  - `{{found}}` passes for any non-empty value. Assert the contents or the exact length, such as `assert.deepStrictEqual(rows, [...])` or `assert.strictEqual(rows.length, 3)`. An exception fits only when the value cannot be pinned.
  - `{{found}}` passes for a call with any arguments. Pass the values the call should receive, such as `expect(spy).toHaveBeenCalledWith(orderId)`; keep `expect.any(Type)` for an argument that varies and pin the others. An exception fits only when the value cannot be pinned.

<a id="eslint-nitpicker-no-weak-hash"></a>

### `eslint/nitpicker/no-weak-hash`

Disallow MD5 and SHA-1 hashing.

- **Labels:** security
- **Printed as:** `eslint-lint/nitpicker/no-weak-hash`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-weak-hash","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{algorithm}} is a broken hash: collisions are cheap and brute force is fast. Hash with `createHash("sha256")` (or sha384, sha512, sha3-256), sign with `createHmac("sha256", key)`, and hash passwords with `scrypt` from node:crypto, argon2 or bcrypt. An exception fits only when a protocol you do not control requires it (a legacy signature header, an ETag, a git object id).
  - HMAC with {{algorithm}} rests on MD5, which is broken and no longer approved for message authentication. Sign with `createHmac("sha256", key)`; HMAC-SHA1 is accepted where a protocol fixes it (TOTP, OAuth 1.0a). An exception fits only when a protocol you do not control requires HMAC-MD5.
  - `{{name}}` only computes MD5 or SHA-1, which are broken hashes. Use `createHash("sha256")` from node:crypto (or sha384, sha512, sha3-256), and hash passwords with `scrypt`, argon2 or bcrypt. An exception fits only when a protocol you do not control requires it.

<a id="eslint-nitpicker-no-whole-list-json-text"></a>

### `eslint/nitpicker/no-whole-list-json-text`

Disallow turning a list that grows with the input into one JSON or text string.

- **Labels:** performance, reliability
- **Printed as:** `eslint-lint/nitpicker/no-whole-list-json-text`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-whole-list-json-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This turns a list that grows with the input into one string before it is written. A string holds at most about 512 million characters, so the call throws "Invalid string length" and the output is lost exactly when it is largest; below that the process holds the whole text next to the objects. Write the list one element per line (JSON Lines) or in batches, and read it back line by line.
  - This reads a file whole and parses it in one piece to get a list that grows with the input. The process holds the whole text next to the parsed objects, and a file past about 512 million characters cannot be read into one string at all. Write the list one element per line (JSON Lines) or in batches, and read it back line by line.
- **See also:** [Java and Kotlin counterpart `WholeListJsonText`](java-pmd-nitpicker.md#pmd-wholelistjsontext)

<a id="eslint-nitpicker-no-whole-rows-for-one-value"></a>

### `eslint/nitpicker/no-whole-rows-for-one-value`

Disallow loading whole rows only to read one column or to test that a row exists.

- **Labels:** performance, persistence
- **Printed as:** `eslint-lint/nitpicker/no-whole-rows-for-one-value`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/no-whole-rows-for-one-value`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-whole-rows-for-one-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - These rows are loaded only to read their `{{field}}` column. Select the column in the query: select: { {{field}}: true } (TypeORM, Prisma), attributes (Sequelize), fields (MikroORM), or db.select({ {{field}}: table.{{field}} }) (Drizzle). An exception fits only when the rows are used elsewhere too or the model has no cheaper query.
  - This loads or counts rows only to test whether one exists. Ask the database for existence: exists or existsBy (TypeORM), findFirst({ where, select: { id: true } }) (Prisma), findOne with attributes: ['id'] (Sequelize), findOne with fields (MikroORM). An exception fits only when the rows are used elsewhere too or the model has no cheaper query.
  - Select only the {{field}} field so the row is not loaded in full.
  - Ask the database whether a row exists with exists or existsBy.

<a id="eslint-nitpicker-no-work-before-early-exit"></a>

### `eslint/nitpicker/no-work-before-early-exit`

Disallow computing a value right before an early exit that leaves without reading it.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/no-work-before-early-exit`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-work-before-early-exit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` is worked out before the early exit on the next line, which leaves without reading it, so every call that takes the exit pays for it and throws it away. Move the declaration below the exit; keep it here only if its error must be raised on that path too.
- **See also:** [Java and Kotlin counterpart `WorkBeforeEarlyExit`](java-pmd-nitpicker.md#pmd-workbeforeearlyexit), [Python counterpart `work-before-early-exit`](python-nitpicker.md#python-rules-work-before-early-exit), [Rust counterpart `no-work-before-early-exit`](rust-nitpicker.md#rust-rules-no-work-before-early-exit)

<a id="eslint-nitpicker-no-worker-state-in-concurrent-tests"></a>

### `eslint/nitpicker/no-worker-state-in-concurrent-tests`

Report fake timers, spies, stubs, environment writes and shared mock setups in tests that run concurrently.

- **Labels:** tests, async
- **Printed as:** `eslint-lint/nitpicker/no-worker-state-in-concurrent-tests`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-worker-state-in-concurrent-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Concurrent tests interleave in one worker, so {{what}} is also live in the other concurrent tests of this file while they await, and which test sees it depends on timing. Run the tests that change worker-wide state in sequence (`describe.sequential`, or drop `.concurrent`), or keep the state inside the test.

<a id="eslint-nitpicker-no-wrapper-only-timeout"></a>

### `eslint/nitpicker/no-wrapper-only-timeout`

Disallow a subprocess deadline that stops only a shell or launcher and leaves its children running.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/no-wrapper-only-timeout`
- **Exception:** If this is intended, add `{"rule":"nitpicker/no-wrapper-only-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The deadline of this call stops only the process it started, and that process is {{wrapper}}: a shell, a launcher or a script whose real work runs in a child of it. When the time runs out the wrapper dies, the call returns, and the child keeps running, holding CPU, memory, files and ports, and may still write into a folder the caller is deleting. Start the command without the wrapper (the executable and its arguments), or start it with detached: true and kill the whole group on timeout (process.kill(-child.pid) on POSIX, taskkill /T /F on Windows).
- **See also:** [Java and Kotlin counterpart `DestroyLeavesDescendants`](java-pmd-nitpicker.md#pmd-destroyleavesdescendants), [Python counterpart `wrapper-only-timeout`](python-nitpicker.md#python-rules-wrapper-only-timeout)

<a id="eslint-nitpicker-preserve-error-cause"></a>

### `eslint/nitpicker/preserve-error-cause`

Preserve the original cause when wrapping a caught failure: `new AppError(message, { cause: error })`. An exception fits only when the original failure is deliberately dropped.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/preserve-error-cause` and `coding-standards/nitpicker/preserve-error-cause`
- **Analyzers:** `eslint-lint` and `coding-standards`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/preserve-error-cause","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Preserve the original cause when wrapping a caught failure: `new AppError(message, { cause: error })`. An exception fits only when the original failure is deliberately dropped.
  - This catch has no binding, so the new failure loses the original cause. Bind it and pass it on: `catch (error) { throw new AppError(message, { cause: error }); }`. An exception fits only when the original failure is deliberately dropped.

<a id="eslint-nitpicker-promise-wait-deadline"></a>

### `eslint/nitpicker/promise-wait-deadline`

Report a `new Promise` that waits only on network stream or socket events with no deadline.

- **Labels:** reliability, async
- **Printed as:** `eslint-lint/nitpicker/promise-wait-deadline`
- **Exception:** If this is intended, add `{"rule":"nitpicker/promise-wait-deadline","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Add a deadline to this wait, such as a timer that rejects, `AbortSignal.timeout(ms)` passed as `signal`, or the socket's `setTimeout` with a `'timeout'` listener that destroys it: the promise settles only from events on `{{receiver}}`, a network stream or socket, so a peer that stops sending keeps it pending forever. This is a design note for review and does not fail the change.

<a id="eslint-nitpicker-react-controlled-input"></a>

### `eslint/nitpicker/react-controlled-input`

Disallow form fields that are both controlled and uncontrolled, or read-only by accident.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-controlled-input`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-controlled-input","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Pass either `value` (controlled, with `onChange`) or `defaultValue` (uncontrolled), not both. An exception fits only when a form library needs both on this field.
  - A field with `value` or `checked` and no `onChange` cannot be edited. Add `onChange`, use `defaultValue`, or mark it `readOnly`. An exception fits only when a form library handles the change events.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-effect-needs-dependencies"></a>

### `eslint/nitpicker/react-effect-needs-dependencies`

Disallow an effect without a dependency array that sets state.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-effect-needs-dependencies`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-effect-needs-dependencies","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This effect has no dependency array, so it runs after every render, and it calls `{{name}}`, which renders again. List what the effect reads (`}, [filter]);`), or `[]` to run once.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-field-has-label"></a>

### `eslint/nitpicker/react-field-has-label`

Require a label for form fields.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-field-has-label`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-field-has-label","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Label this field: wrap it in `<label>`, give it an `id` that a `<label htmlFor>` points to, or set `aria-label`. An exception fits only when a wrapper labels it elsewhere.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-i18next-escape-value"></a>

### `eslint/nitpicker/react-i18next-escape-value`

Disallow i18next interpolation values that React escapes a second time.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-i18next-escape-value`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-i18next-escape-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - i18next escapes interpolation values and React escapes the rendered text again, so `&`, `<` and quotes in a value show as `&amp;` and `&#39;`. Set `interpolation: { escapeValue: false }` once where i18next is initialised (react-i18next escapes through React) or in this call; keep escaping for `dangerouslySetInnerHTML`.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-mutation-drops-failure"></a>

### `eslint/nitpicker/react-mutation-drops-failure`

Disallow React Query mutations that handle success but drop failure.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-mutation-drops-failure`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-mutation-drops-failure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This mutation reports success but drops failures: pass `onError` (`onError: (error) => toast.error(error.message)`), `throwOnError`, or show `error` / `isError` from the mutation. An exception fits when `MutationCache` `onError` is set for every mutation.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-direct-dom"></a>

### `eslint/nitpicker/react-no-direct-dom`

Disallow changing the DOM directly from a component.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-direct-dom`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-direct-dom","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not query or change the page DOM directly: render the value from state or props, render into another node with `createPortal`, and reach an element through a ref (`ref.current.style`, focus, measuring); `document.documentElement` and `document.body` may change their class, style and attributes. An exception fits only for a third-party widget or a file download.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-dropped-effect-handle"></a>

### `eslint/nitpicker/react-no-dropped-effect-handle`

Require effects to release the unsubscribe function or disposable that a subscription returns.

- **Labels:** reliability, react
- **Printed as:** `eslint-lint/nitpicker/react-no-dropped-effect-handle`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-dropped-effect-handle","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - The handle returned by {{name}}(...) is dropped, so the listener stays registered after the component unmounts and every run of the effect adds another one. The effect returns no cleanup: return the handle as the cleanup (`useEffect(() => {{name}}(...), [...])`) or call it in a cleanup the effect returns. An exception fits only when the source dies with the component.
  - `{{handle}}` keeps the handle returned by {{name}}(...) but the effect returns no cleanup and never calls or closes it, so the listener stays registered after the component unmounts and every run of the effect adds another one. Return a cleanup that releases `{{handle}}`. An exception fits only when the source dies with the component.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-eager-initial-value"></a>

### `eslint/nitpicker/react-no-eager-initial-value`

Disallow state, ref and store initial values built on every render.

- **Labels:** bug, performance, react
- **Printed as:** `eslint-lint/nitpicker/react-no-eager-initial-value`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-eager-initial-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{hook}}` uses only its first value, but this argument is built on every render and thrown away after the first. Pass a function (`useState(() => ...)`) or create it lazily (`useRef<T | null>(null)`, fill it on first use).
  - `{{name}}` runs on every render of this component and the result is thrown away or replaces the last one. Create it once: `useState(() => {{name}}(...))[0]`, `useMemo`, or at module level.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-effect-data-fetching"></a>

### `eslint/nitpicker/react-no-effect-data-fetching`

Disallow fetching data inside useEffect.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-effect-data-fetching`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-effect-data-fetching","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not fetch data in `useEffect`: it races and caches nothing. Use `useQuery` or a route loader. An exception fits only when this request is not data for rendering (an analytics beacon).
  - Do not load state asynchronously in `useEffect` (a state setter after `await` or in a `.then` callback): it races the render and nothing caches the result. Load data with `useQuery` or a route loader; run an action (a save, a clipboard write) in the event handler that causes it; redirect by rendering `<Navigate />`. An exception fits only when this effect only synchronizes with an external system.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-effect-derived-state"></a>

### `eslint/nitpicker/react-no-effect-derived-state`

Disallow setting state from an effect body, which derives state from props or state.

- **Labels:** simplification, react
- **Printed as:** `eslint-lint/nitpicker/react-no-effect-derived-state`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-effect-derived-state","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not set state from an effect to mirror props or state. Compute the value during render (`const total = price * quantity;`). An exception fits only when this effect synchronizes with an external system.
  - Do not reset state from an effect when a prop changes: render the component with that prop as its `key` (`<Form key={userId} />`), so React starts it with fresh state. An exception fits only when this effect synchronizes with an external system.
  - Do not copy browser storage into state from an effect: read it during render with `useSyncExternalStore(subscribe, () => localStorage.getItem(key))`, which also follows changes from other tabs. An exception fits only when this effect synchronizes with an external system.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-effect-event-handling"></a>

### `eslint/nitpicker/react-no-effect-event-handling`

Disallow calling a prop callback from an effect that reacts to a change.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-effect-event-handling`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-effect-event-handling","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not call `{{name}}` from an effect to react to a change: call it in the event handler that causes the change (`onSubmit` calls `onSave(value)`). An exception fits only when this effect synchronizes with an external system.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-hardcoded-colors"></a>

### `eslint/nitpicker/react-no-hardcoded-colors`

Take colors from the theme or palette, not from literals.

- **Labels:** maintainability, react
- **Printed as:** `eslint-lint/nitpicker/react-no-hardcoded-colors`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-hardcoded-colors","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Take the color from the theme or design-system palette (a theme token, a CSS variable, or currentColor) instead of the literal {{color}}. A file that defines the palette, or a theme or palette folder, takes one glob exception (for example `src/theme/**`).
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-hydration-mismatch"></a>

### `eslint/nitpicker/react-no-hydration-mismatch`

Disallow rendered output that branches on browser-only values in a server-rendered app.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-hydration-mismatch`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-hydration-mismatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This renders different markup on the server, where `window`, `document` and `navigator` do not exist, than in the first client render, so React reports a hydration mismatch and renders this part again on the client. Render the same output on both and switch after mounting: read the browser value with `useSyncExternalStore(subscribe, getSnapshot, () => serverValue)`, or set it in an effect. An exception fits only when this component never renders on the server (loaded with `ssr: false`).
  - The initial value of `{{name}}` reads a browser-only value while rendering and `{{name}}` is rendered, so the server renders it with one value and the first client render with another. React reports a hydration mismatch and renders this part again on the client. Start with the value the server has and set the browser value in an effect, or read it with `useSyncExternalStore(subscribe, getSnapshot, () => serverValue)`. An exception fits only when this component never renders on the server (loaded with `ssr: false`).
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-leaked-effect-resource"></a>

### `eslint/nitpicker/react-no-leaked-effect-resource`

Require effects to close the sockets, workers, observers and loops they open.

- **Labels:** reliability, react
- **Printed as:** `eslint-lint/nitpicker/react-no-leaked-effect-resource`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-leaked-effect-resource","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{resource}}` is opened in this effect and never closed: it stays open after the component unmounts and keeps calling into a component that is gone, and every further run of the effect opens another one. Keep the handle and return a cleanup that calls `{{close}}`. An exception fits only when the resource closes itself or must outlive the component.
  - This `requestAnimationFrame` loop schedules itself again on every frame and nothing in the effect cancels it, so it keeps running after the component unmounts. Keep the frame id and return a cleanup that calls `cancelAnimationFrame(id)`.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-literal-id-in-list-component"></a>

### `eslint/nitpicker/react-no-literal-id-in-list-component`

Disallow a literal DOM id in a component rendered once per item.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-literal-id-in-list-component`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-literal-id-in-list-component","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This component is rendered once per item, so the literal id `{{id}}` repeats on the page and its label or `aria-*` reference points at the first copy. Use `useId()` (`const id = useId();`), an id built from the item (`${prefix}-${item.id}`), or an id passed in by the parent.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-out-of-order-response"></a>

### `eslint/nitpicker/react-no-out-of-order-response`

Disallow showing the answer of a request started on each change without checking that it is still the latest one.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-out-of-order-response`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-out-of-order-response","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Each change starts another `{{reader}}`, and answers can arrive in another order than they were asked for: when an older one comes last, `{{setter}}` shows results for an earlier value. Drop answers that are not for the latest value: abort the previous request, or compare a request number kept in a ref before `{{setter}}`.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-random-key"></a>

### `eslint/nitpicker/react-no-random-key`

Disallow keys generated from randomness or the clock.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-random-key`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-random-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not build a `key` from `{{call}}()`: it changes on every render and remounts the row. Use a stable id from the item (`key={todo.id}`) and generate ids when the item is created. An exception fits only when remounting on every render is intended.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-render-side-effect"></a>

### `eslint/nitpicker/react-no-render-side-effect`

Disallow navigation, document listeners and title writes while rendering.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-render-side-effect`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-render-side-effect","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{call}}` navigates while the component renders, which may run more than once, so the router ignores the call or repeats it. Navigate in the event handler or effect that causes it, or render a redirect (`<Navigate to="..." />`, `redirect()`).
  - `{{call}}` adds one more listener on every render and none is removed. Add it in `useEffect` and remove it in the cleanup, or read the value with `useSyncExternalStore`.
  - `document.title` is assigned while the component renders, also for renders React throws away. Set it in `useEffect`, or render `<title>` (React 19).
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-stale-state-update"></a>

### `eslint/nitpicker/react-no-stale-state-update`

Disallow state updates built from a state value that is already out of date.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-stale-state-update`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-stale-state-update","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{state}}` still holds the value from the render that created this function, but the function has waited on an `await` since: an update made in the meantime is overwritten. Pass an updater, which receives the current value: `{{setter}}((current) => ...)`.
  - `{{setter}}` was already called earlier in this block, and `{{state}}` does not change until the next render, so this call overwrites that update. Make one call, or pass an updater that receives the pending value: `{{setter}}((current) => ...)`.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-uncached-use-promise"></a>

### `eslint/nitpicker/react-no-uncached-use-promise`

Disallow passing `use` a promise created during the same render.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-no-uncached-use-promise`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-uncached-use-promise","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{source}} a new promise on every render, so `use` suspends again each time one settles: the component never finishes rendering or repeats the request. Create the promise outside render: pass it in as a prop (from a parent, a loader or a Server Component), wrap the function in `cache`, or read it through a data library.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-unstable-hook-dependency"></a>

### `eslint/nitpicker/react-no-unstable-hook-dependency`

Disallow effect dependencies that a project hook builds anew on every render.

- **Labels:** performance, react
- **Printed as:** `eslint-lint/nitpicker/react-no-unstable-hook-dependency`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-unstable-hook-dependency","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{hook}}` returns a new {{kind}} on every render, so `{{name}}` changes every time and this effect, which calls `{{action}}`, runs after every render. Wrap the value in `{{stabiliser}}` inside `{{hook}}`, or depend on the fields the effect reads.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-unstable-memo-props"></a>

### `eslint/nitpicker/react-no-unstable-memo-props`

Disallow props that are new on every render on a memo component.

- **Labels:** performance, react
- **Printed as:** `eslint-lint/nitpicker/react-no-unstable-memo-props`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-unstable-memo-props","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{component}}` is wrapped in `memo`, but it is given a new value for {{props}} on each render that makes it (a fallback is made whenever the value is missing), so the comparison then fails and `memo` only adds cost. {{advice}} When the component should render every time its parent does, remove `memo` from it.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-unstable-selector-result"></a>

### `eslint/nitpicker/react-no-unstable-selector-result`

Disallow store selectors that return a new object or array on every call.

- **Labels:** bug, performance, react
- **Printed as:** `eslint-lint/nitpicker/react-no-unstable-selector-result`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-unstable-selector-result","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This `useSelector` selector returns {{what}}, made anew on each call that reaches it (a fallback is reached whenever the value is missing), so the component then renders again after every dispatched action, whatever it changed. Select each stored value with its own `useSelector` call, move the work into a `createSelector` selector, or pass `shallowEqual` as the second argument. An exception fits only when the component must render on every action.
  - This store selector returns {{what}}, made anew on each call that reaches it (a fallback is reached whenever the value is missing): Zustand 5 then throws "Maximum update depth exceeded" and Zustand 4 renders the component on every store change. Select each stored value with its own call or wrap the selector in `useShallow(...)`. An exception fits only when the component must render on every store change.
  - `{{prop}}` is {{what}}, made anew on each call of this function for `connect` that reaches it (a fallback is reached whenever the value is missing), so the component then renders again after every dispatched action, whatever it changed. Pick the stored value and work the rest out in the component with `useMemo`, or move the work into a `createSelector` selector made once for each component.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-no-unstable-store-subscribe"></a>

### `eslint/nitpicker/react-no-unstable-store-subscribe`

Require a stable subscribe function and a cached snapshot for useSyncExternalStore.

- **Labels:** bug, performance, react
- **Printed as:** `eslint-lint/nitpicker/react-no-unstable-store-subscribe`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-no-unstable-store-subscribe","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This `subscribe` function is created again on every render, so `useSyncExternalStore` unsubscribes and subscribes again each time. Declare it outside the component, or wrap it in `useCallback` when it depends on props or state. An exception fits only when resubscribing on every render is intended.
  - This snapshot function returns {{what}} on every call. `useSyncExternalStore` compares snapshots with `Object.is`, so a value that is never the same twice renders in a loop ("The result of getSnapshot should be cached"). Return a value the store keeps and replaces only when it changes.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-pure-state-updater"></a>

### `eslint/nitpicker/react-pure-state-updater`

Require state updater functions and reducers to be pure.

- **Labels:** bug, react
- **Printed as:** `eslint-lint/nitpicker/react-pure-state-updater`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-pure-state-updater","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` is called inside {{where}}, which React may run more than once (twice under StrictMode), so the inner update repeats. Compute the next value first, then call each setter in the handler, one after the other.
  - `{{name}}` is a prop callback called inside {{where}}, which React may run more than once (twice under StrictMode) and while it renders. Compute the next value first, then call the setter and `{{name}}` in the handler.
  - This changes `{{name}}`, the previous state, in place inside {{where}}, so React sees the same reference or applies the change twice. Return a new value: `[...{{name}}, item]`, `{ ...{{name}}, key: value }`, `new Set({{name}}).add(item)`.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-single-styling-approach"></a>

### `eslint/nitpicker/react-single-styling-approach`

Allow one styling approach per project.

- **Labels:** maintainability, react
- **Printed as:** `eslint-lint/nitpicker/react-single-styling-approach`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-single-styling-approach","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Style with {{allowed}}, not an inline `style` object of fixed values: {{form}}. A `style` object stays for values computed at runtime, such as `{ width: progress }`. An exception fits only for a one-off.
  - Style with {{allowed}}, not an inline `style` object of fixed values: declare `const styles = StyleSheet.create({ title: { fontSize: 18 } })` at module level and pass `style={styles.title}`. A `style` object stays for values computed at runtime, such as `{ opacity: fade }`. An exception fits only for a one-off.
  - This project styles with {{allowed}}, not with {{found}}. To change the approach set "styling" under "react" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-react-test-no-implementation-details"></a>

### `eslint/nitpicker/react-test-no-implementation-details`

Disallow React component tests that depend on component or hook internals.

- **Labels:** tests, react
- **Printed as:** `eslint-lint/nitpicker/react-test-no-implementation-details`
- **Scope:** A TypeScript or JavaScript project with React: `react` in package.json or `react.enabled`.
- **Exception:** If this is intended, add `{"rule":"nitpicker/react-test-no-implementation-details","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Do not use component state or instances ({{ name }}). Assert what the user sees with `screen.getByRole(...)`.
  - Do not read React internals ({{ name }}). Assert what the user sees with `screen.getByRole(...)`.
  - Do not replace `{{ name }}` with a module mock. Assert what the user sees with `screen.getByRole(...)`, or test a custom hook with `renderHook`.
  - Do not spy on the React hook `{{ name }}`. Assert what the user sees with `screen.getByRole(...)`, or test a custom hook with `renderHook`.
- **See also:** [Strict preset guide](../typescript-strict-preset/react.md)

<a id="eslint-nitpicker-release-listeners-on-close"></a>

### `eslint/nitpicker/release-listeners-on-close`

Require a close function to release the listeners and timers a long-lived scope registers.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/release-listeners-on-close`
- **Exception:** If this is intended, add `{"rule":"nitpicker/release-listeners-on-close","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{target}} adds a listener to a long-lived emitter, but nothing in this scope removes it, so listeners pile up on each call and keep firing after {{closer}}(). Keep the handler in a variable and remove it with off() in {{closer}}, register it with once, or pass { signal } that {{closer}} aborts. An exception fits only when the emitter or timer dies with this scope.
  - {{target}} starts a timer that nothing in this scope clears, so it fires after {{closer}}() and can restart work. Keep the handle (this.timer = {{timer}}(...)) and call {{clearer}}(this.timer) in {{closer}}. An exception fits only when the emitter or timer dies with this scope.

<a id="eslint-nitpicker-report-module-load-effects"></a>

### `eslint/nitpicker/report-module-load-effects`

Report statements that execute observable work while a module is imported.

- **Labels:** maintainability
- **Printed as:** `eslint-module-effects/nitpicker/report-module-load-effects`
- **Analyzers:** `eslint-module-effects`
- **Exception:** If this is intended, add `{"rule":"nitpicker/report-module-load-effects","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Side-effect-only import executes code during module loading. Move the work into a function that the app entry calls. The entry (the module script in Vite's index.html, else src/main.tsx, and the NestJS entry in nest-cli.json) is detected; for another entry file, list it under `layout.entryPoints` in nitpicker.config.json.
  - Static initialization block executes during module loading.
  - Top-level await delays and executes work during module loading. Move the work into a function that the app entry calls. The entry (the module script in Vite's index.html, else src/main.tsx, and the NestJS entry in nest-cli.json) is detected; for another entry file, list it under `layout.entryPoints` in nitpicker.config.json.
  - Top-level {{kind}} executes control flow during module loading. Move the work into a function that the app entry calls. The entry (the module script in Vite's index.html, else src/main.tsx, and the NestJS entry in nest-cli.json) is detected; for another entry file, list it under `layout.entryPoints` in nitpicker.config.json.
  - Top-level expression executes work during module loading. Move the work into a function that the app entry calls. The entry (the module script in Vite's index.html, else src/main.tsx, and the NestJS entry in nest-cli.json) is detected; for another entry file, list it under `layout.entryPoints` in nitpicker.config.json.
  - `{{call}}` runs when the module is imported. Move it into a function and call that from the composition root, passing the result in. An exception fits only when it must run at import.

<a id="eslint-nitpicker-require-abort-signal-forwarding"></a>

### `eslint/nitpicker/require-abort-signal-forwarding`

Report an awaited call that is not given the AbortSignal in scope, and an endless loop that never reads it.

- **Labels:** bug, reliability, async
- **Printed as:** `eslint-lint/nitpicker/require-abort-signal-forwarding`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-abort-signal-forwarding","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This function has an AbortSignal, but `{{callee}}` accepts one (`{{parameter}}`) and does not get it, so the work goes on after cancellation. Pass the signal on: `{{callee}}(..., { signal })`. An exception fits only when the call must finish even after cancellation.
  - This endless loop awaits but never reads the AbortSignal `{{name}}` in scope, so it keeps running after cancellation. Pass the signal to the awaited calls, or test `{{name}}.aborted` in the loop condition (or call `{{name}}.throwIfAborted()`).

<a id="eslint-nitpicker-require-atomic-updates"></a>

### `eslint/nitpicker/require-atomic-updates`

Disallow assignments that can lead to race conditions due to usage of `await` or `yield`.

- **Labels:** bug, async
- **Printed as:** `eslint-lint/nitpicker/require-atomic-updates`
- **Allowed form:** See the tool's documentation: [Rule documentation](https://eslint.org/docs/latest/rules/require-atomic-updates).
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-atomic-updates","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Possible race condition: `{{value}}` might be reassigned based on an outdated value of `{{value}}`.
  - Possible race condition: `{{value}}` might be assigned based on an outdated state of `{{object}}`.
- **See also:** [Rule documentation](https://eslint.org/docs/latest/rules/require-atomic-updates)

<a id="eslint-nitpicker-require-client-timeout"></a>

### `eslint/nitpicker/require-client-timeout`

Require a timeout on database and AWS SDK clients.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/require-client-timeout`
- **Library versions:** `@smithy/node-http-handler` `>=4.4.0`: requestTimeout of NodeHttpHandler only logs a warning unless throwOnRequestTimeout is true (before 4.4.0 it ends the request with a TimeoutError).
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-client-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{client}} has no statement timeout, so a stuck query holds this request and its pool connection for good. Set one where the client is built: `statement_timeout: 30_000` in the pg options, TypeORM `extra`, Sequelize `dialectOptions`, or the Knex and postgres.js `connection`. An exception fits only when this client is meant to wait without a limit, such as a migration runner, or when the database role sets the timeout.
  - {{client}} has no request timeout, so a call that never answers holds this code for good. Set it once for the client: `requestHandler: { connectionTimeout: 5_000, requestTimeout: 30_000, throwOnRequestTimeout: true }`. An exception fits only when this client is meant to wait without a limit.
  - {{client}} sets `requestTimeout`, but in the AWS SDK version of this project that only logs a warning, so a call that never answers still holds this code for good. Add `throwOnRequestTimeout: true` next to it. An exception fits only when this client is meant to wait without a limit.

<a id="eslint-nitpicker-require-compiler-file-name"></a>

### `eslint/nitpicker/require-compiler-file-name`

Require the TypeScript compiler API to be given the real file name of its input.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/require-compiler-file-name`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-compiler-file-name","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This call to the TypeScript compiler leaves the file name out or fixes it to a literal, while the enclosing function has the real name. The compiler then treats every input as the same file: relative imports resolve against it (a file importing "./module" imports itself), and its extension picks TSX or the module format. Pass the real file name.

<a id="eslint-nitpicker-require-error-listener"></a>

### `eslint/nitpicker/require-error-listener`

Require an 'error' listener on streams, sockets, child processes and clients.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/require-error-listener`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-error-listener","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{name}}` emits 'error' when its connection, file or process fails, and Node.js throws an 'error' event that has no listener, which stops the process. Attach one where it is created: `{{name}}.on('error', (error) => ...)`, or hand it to `pipeline(...)` or `finished(...)` from `node:stream/promises`, to `events.once(...)`, or read it with `for await`. An exception fits only when a crash of the process is the intended outcome.

<a id="eslint-nitpicker-require-go-collector-setting"></a>

### `eslint/nitpicker/require-go-collector-setting`

Require GOGC or GOMEMLIMIT when starting a long-running Go-built server or checker.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/require-go-collector-setting`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-go-collector-setting","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This starts a Go-built server or checker (tsgo, the TypeScript 7 API server, tsgolint, gopls) without GOGC or GOMEMLIMIT in its environment. With Go's default GOGC=100 the heap grows to twice its live size before each collection, which is gigabytes for a server that keeps a whole program in memory. Pass `env: { ...process.env, GOGC: process.env.GOGC ?? '50' }` (or a GOMEMLIMIT).

<a id="eslint-nitpicker-require-http-timeout"></a>

### `eslint/nitpicker/require-http-timeout`

Require a timeout on outbound HTTP calls.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/require-http-timeout`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/require-http-timeout`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-http-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{call}} has no timeout, so a server that never answers hangs this code for good. Give it a deadline: `fetch(url, { signal: AbortSignal.timeout(10_000) })`, `axios.get(url, { timeout: 10_000 })` or `{ signal: AbortSignal.timeout(10_000) }`, `https.get(url, { timeout: 10_000 })`, `got(url, { timeout: { request: 10_000 } })`; or set it once for the client: `axios.create({ timeout: 10_000 })`, `axios.defaults.timeout = 10_000`, `got.extend({ timeout: { request: 10_000 } })`, undici `setGlobalDispatcher(new Agent({ headersTimeout: 10_000, bodyTimeout: 10_000 }))`. An exception fits only when this call is meant to wait without a limit.
  - Add a timeout of {{ms}} ms.

<a id="eslint-nitpicker-require-jvm-heap-goal"></a>

### `eslint/nitpicker/require-jvm-heap-goal`

Require a heap goal next to the heap ceiling of JVMs started in a loop or pool.

- **Labels:** reliability, performance
- **Printed as:** `eslint-lint/nitpicker/require-jvm-heap-goal`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-jvm-heap-goal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This starts JVMs in a loop or pool with a heap ceiling (-Xmx or -XX:MaxRAMPercentage) but no goal that keeps the heap near its live data. A ceiling is not a size: with the default throughput goal each JVM grows its heap toward the ceiling instead of collecting, and does not give it back, so JVMs running at once together hold far more than their live data. Add -XX:GCTimeRatio=4 (or -XX:SoftMaxHeapSize with ZGC) next to the ceiling.
- **See also:** [Java and Kotlin counterpart `JvmHeapWithoutGoal`](java-pmd-nitpicker.md#pmd-jvmheapwithoutgoal), [Python counterpart `jvm-heap-without-goal`](python-nitpicker.md#python-rules-jvm-heap-without-goal)

<a id="eslint-nitpicker-require-moved-tsconfig-type-roots"></a>

### `eslint/nitpicker/require-moved-tsconfig-type-roots`

Require a tsconfig that extends another and is written to a temporary folder to set typeRoots.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/require-moved-tsconfig-type-roots`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-moved-tsconfig-type-roots","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This tsconfig extends another config but is written to a temporary folder. TypeScript derives the default typeRoots from the folder of the config it opens (the node_modules/@types folders above it), so from here they are not the project's and global types such as jest are not found. Write the type roots of the original config into compilerOptions.typeRoots.

<a id="eslint-nitpicker-require-process-timeout"></a>

### `eslint/nitpicker/require-process-timeout`

Require a deadline on subprocesses that production code waits for.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/require-process-timeout`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-process-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Give {{method}} a positive timeout, such as { timeout: 30_000 }. This call waits for the child process to exit, so a command that never exits hangs this request, job or command for good. An exception fits only a program whose purpose is to run the child to completion, such as a build wrapper.
  - Give {{method}} a deadline: { timeout: 30_000 } or { signal: AbortSignal.timeout(30_000) }. This code waits for the child process to exit, so a command that never exits hangs this request, job or command for good. An exception fits only a program whose purpose is to run the child to completion, such as a build wrapper.

<a id="eslint-nitpicker-require-promise-reject"></a>

### `eslint/nitpicker/require-promise-reject`

Require a rejection path in a `new Promise` executor that waits on events, streams or callbacks.

- **Labels:** reliability, async
- **Printed as:** `eslint-lint/nitpicker/require-promise-reject`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-promise-reject","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This promise settles only from {{source}}, but its executor never rejects, so when that event source or callback fails the promise stays pending and its caller waits forever. Take `reject` and wire the failure to it: `new Promise((resolve, reject) => { source.once('error', reject); ... })`, or a form that rejects by itself: `once` from `node:events`, `pipeline` or `finished` from `node:stream/promises`, or `util.promisify`.
  - This callback resolves the promise without checking its error argument `{{name}}`, so a failed `{{callee}}` resolves with missing data instead of rejecting. Branch on it first: `if ({{name}}) { reject({{name}}); return; }`, or use `util.promisify`, which rejects on the error by itself.
  - This callback declares no parameters, but `{{callee}}` passes an error first, so a failure resolves the promise with missing data instead of rejecting. Take the error and branch on it: `(error, value) => { if (error) { reject(error); return; } resolve(value); }`, or use `util.promisify`, which rejects on the error by itself.
  - `{{name}}` is passed to `{{callee}}` as a callback whose first argument is an error, so a failure resolves the promise with the error as its value. Pass `(error) => (error ? reject(error) : resolve())`, or use `util.promisify`, which rejects on the error by itself.

<a id="eslint-nitpicker-require-readable-spacing"></a>

### `eslint/nitpicker/require-readable-spacing`

Separate declarations, multi-line bindings, control flow and blocks with a blank line.

- **Labels:** style
- **Printed as:** `eslint-lint/nitpicker/require-readable-spacing`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-readable-spacing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Add a blank line after the block that ends on the line above. A blank line at a structural boundary lets a reader see where one step ends; `--fix` inserts it and never removes a blank line.
  - Add a blank line between the imports and the code after them. A blank line at a structural boundary lets a reader see where one step ends; `--fix` inserts it and never removes a blank line.
  - Add a blank line before this control-flow statement. A blank line at a structural boundary lets a reader see where one step ends; `--fix` inserts it and never removes a blank line.
  - Add a blank line between these top-level declarations. A blank line at a structural boundary lets a reader see where one step ends; `--fix` inserts it and never removes a blank line.
  - Add a blank line around a binding that spans several lines. A blank line at a structural boundary lets a reader see where one step ends; `--fix` inserts it and never removes a blank line.

<a id="eslint-nitpicker-require-staged-parent-node-modules"></a>

### `eslint/nitpicker/require-staged-parent-node-modules`

Require a project staged in a temporary folder to carry the node_modules of its parent folders.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/require-staged-parent-node-modules`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-staged-parent-node-modules","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This links or copies the entries of a folder into a temporary folder and then runs a tool or writes a config there. Module resolution in the copy walks up from the temporary folder, not from the project, so packages installed in a parent node_modules (a hoisted workspace) are not found. Link each parent node_modules at the matching level above the copy, or run the tool in the project.

<a id="eslint-nitpicker-require-test-process-timeout"></a>

### `eslint/nitpicker/require-test-process-timeout`

Require a timeout on synchronous test subprocesses.

- **Labels:** tests, reliability
- **Printed as:** `eslint-lint/nitpicker/require-test-process-timeout`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/require-test-process-timeout`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-test-process-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Give {{method}} a positive subprocess timeout, such as { timeout: 10_000 }. A test runner timeout cannot interrupt a synchronous child process, so a stuck command can hang the suite. An exception fits only when this process must wait without a deadline.
  - Add a timeout of {{ms}} ms.

<a id="eslint-nitpicker-require-tree-sitter-error-check"></a>

### `eslint/nitpicker/require-tree-sitter-error-check`

Require tree-sitter walkers to decide what happens with parser error nodes.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/require-tree-sitter-error-check`
- **Exception:** If this is intended, add `{"rule":"nitpicker/require-tree-sitter-error-check","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Parsers that recover from errors put an ERROR node (or a MISSING one) in place of any expected child, and the rest of the tree looks normal. This reads the children by position or by field without checking hasError, isError, isMissing or the type "ERROR" here or in a caller of this file. Decide: skip the unit that has an error, or read the error node on purpose.

<a id="eslint-nitpicker-reusable-object-per-call"></a>

### `eslint/nitpicker/reusable-object-per-call`

Disallow building an Intl formatter, a validator, a schema or a template again on every call.

- **Labels:** performance
- **Printed as:** `eslint-lint/nitpicker/reusable-object-per-call`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/reusable-object-per-call`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/reusable-object-per-call","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Build `{{ type }}` once and reuse it: with fixed options it is safe to share, and building it loads locale data or compiles schemas on every call. Keep it in a module-level constant or a class field, or cache it by the value that varies.
  - Do not share one `{{ type }}` here: the schema changes per call, so a shared instance would keep every schema it compiles forever and reject a repeated `$id`. Cache the compiled validator by the schema or its key, and build `{{ type }}` once next to that cache.
  - `{{ type }}` is built again on every call from parts that never change. Keep it in a constant of the module.
  - `{{ method }}` with options builds a new `{{ formatter }}` for every element, which costs far more than formatting. Build one `{{ formatter }}` before the loop, or as a constant when the locale is fixed, and use it for every element.
  - Move the formatter to the module constant `{{ name }}`.

<a id="eslint-nitpicker-settle-pending-on-close"></a>

### `eslint/nitpicker/settle-pending-on-close`

Require a close function to settle the pending requests a scope keeps in a map before it clears them.

- **Labels:** reliability
- **Printed as:** `eslint-lint/nitpicker/settle-pending-on-close`
- **Exception:** If this is intended, add `{"rule":"nitpicker/settle-pending-on-close","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{name}} keeps pending requests (callbacks or resolve and reject pairs), but {{closer}}() never settles them, so every caller still waiting hangs forever. Reject each entry with an error before clearing: `for (const entry of {{name}}.values()) { entry.reject(new Error("closed")); } {{name}}.clear();`, or hand {{name}} to a helper that does. An exception fits only when the entries are settled elsewhere before the scope closes.

<a id="eslint-nitpicker-shorter-boolean-logic"></a>

### `eslint/nitpicker/shorter-boolean-logic`

Report a condition that has an exactly equivalent form with fewer operands, print it, and write it.

- **Labels:** simplification
- **Printed as:** `eslint-lint/nitpicker/shorter-boolean-logic`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/shorter-boolean-logic","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ condition }}` can be written as `{{ form }}`: {{ reason }}.

<a id="eslint-nitpicker-simpler-boolean-logic"></a>

### `eslint/nitpicker/simpler-boolean-logic`

Report boolean logic that has a strictly simpler exact form, print that form, and write it when it keeps every effect.

- **Labels:** simplification
- **Printed as:** `eslint-lint/nitpicker/simpler-boolean-logic`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/simpler-boolean-logic","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Write this boolean logic in its simpler exact form: `{{ form }}`.
  - Write this boolean logic in its simpler exact form: `{{ form }}`, with the two branches swapped.

<a id="eslint-nitpicker-strict-boolean-expressions"></a>

### `eslint/nitpicker/strict-boolean-expressions`

Disallow testing a number for truthiness, where 0 reads as false or missing.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `eslint-lint/nitpicker/strict-boolean-expressions`
- **Allowed form:** See the tool's documentation: [Rule documentation](https://typescript-eslint.io/rules/strict-boolean-expressions).
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/strict-boolean-expressions`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/strict-boolean-expressions","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Unexpected any value in {{context}}. An explicit comparison or type conversion is required.
  - Unexpected nullable boolean value in {{context}}. Please handle the nullish case explicitly.
  - Unexpected nullable enum value in {{context}}. Please handle the nullish/zero/NaN cases explicitly. Test the missing case and the number apart: `value !== undefined`, `value !== undefined && value > 0`, or `value ?? fallback` for a default. An exception fits only when 0 must take the same path as a missing value.
  - Unexpected nullable number value in {{context}}: 0 reads as missing. Test the missing case and the number apart: `value !== undefined`, `value !== undefined && value > 0`, or `value ?? fallback` for a default. An exception fits only when 0 must take the same path as a missing value.
  - Unexpected nullable object value in {{context}}. An explicit null check is required.
  - Unexpected nullable string value in {{context}}. Please handle the nullish/empty cases explicitly.
  - Unexpected nullish value in conditional. The condition is always false.
  - Unexpected number value in {{context}}: 0 and NaN read as false. Compare it instead: `count > 0`, `index !== -1`, `items.length > 0`; for a default write `value ?? fallback`. An exception fits only when 0 must take the same path as a missing value.
  - Unexpected object value in {{context}}. The condition is always true.
  - Unexpected value in conditional. A boolean expression is required. Compare the value instead: `value !== undefined`, `count > 0`, `name !== ''`. An exception fits only when every falsy member must take the same path.
  - Unexpected string value in {{context}}. An explicit empty string check is required.
  - Explicitly convert value to a boolean (`Boolean(value)`)
  - Change condition to check array's length (`value.length > 0`)
  - Change condition to check array's length (`value.length === 0`)
  - Change condition to check for empty string (`value !== ""`)
  - Change condition to check if false (`value === false`)
  - Change condition to check for NaN (`!Number.isNaN(value)`)
  - Change condition to check for null/undefined (`value != null`)
  - Change condition to check string's length (`value.length !== 0`)
  - Change condition to check if true (`value === true`)
  - Change condition to check for 0 (`value !== 0`)
  - Explicitly treat nullish value the same as an empty string (`value ?? ""`)
  - Explicitly treat nullish value the same as false (`value ?? false`)
  - Explicitly treat nullish value the same as 0 (`value ?? 0`)
  - Add an explicit `boolean` return type annotation.
  - This rule requires the `strictNullChecks` compiler option to be turned on to function correctly.
  - Predicate function should not be 'async'; expected a boolean return type.
- **See also:** [Rule documentation](https://typescript-eslint.io/rules/strict-boolean-expressions)

<a id="eslint-nitpicker-structured-catch-logging"></a>

### `eslint/nitpicker/structured-catch-logging`

Keep a caught error on the logger call in the shape the project logger reads.

- **Labels:** reliability
- **Printed as:** `eslint-logging/nitpicker/structured-catch-logging` and `coding-standards/nitpicker/structured-catch-logging`
- **Analyzers:** `eslint-logging` and `coding-standards`
- **Exception:** If this is intended, add `{"rule":"nitpicker/structured-catch-logging","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Log a caught value as logger.\<level>({ err: error, ...context }, message).
  - Pass the caught value itself to the logger, for example logger.error('message', error), not its message or a template string.
  - Log a caught value as logger.\<level>({ err: error, ...context }, message), or pass the caught value itself, for example logger.error('message', error).
- **See also:** [Java and Kotlin counterpart `CatchLogWithoutException`](java-pmd-nitpicker.md#pmd-catchlogwithoutexception), [Python counterpart `catch-log-without-exception`](python-nitpicker.md#python-rules-catch-log-without-exception)

<a id="eslint-nitpicker-test-must-use-production-runtime"></a>

### `eslint/nitpicker/test-must-use-production-runtime`

Require tests to execute a production runtime dependency.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/test-must-use-production-runtime`
- **Exception:** If this is intended, add `{"rule":"nitpicker/test-must-use-production-runtime","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - This test imports no production code at runtime (only types, libraries, or helpers that import none). Import the code under test from the source root, directly or through a helper such as a render function that imports it. Shared helpers belong in {{helperFile}}.

<a id="eslint-nitpicker-test-tsconfig-pins-lib-and-types"></a>

### `eslint/nitpicker/test-tsconfig-pins-lib-and-types`

A tsconfig a test writes must set compilerOptions.types and compilerOptions.lib (or noLib), for example types: [] and lib: ['ES2022'], so tsc does not load every @types package and the full default lib.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/test-tsconfig-pins-lib-and-types`
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"nitpicker/test-tsconfig-pins-lib-and-types","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - A tsconfig a test writes must set compilerOptions.types and compilerOptions.lib (or noLib), for example types: [] and lib: ['ES2022'], so tsc does not load every @types package and the full default lib.

<a id="eslint-nitpicker-time-unit-mismatch"></a>

### `eslint/nitpicker/time-unit-mismatch`

Disallow time values in different units mixed without a conversion, and epoch times cut to 32 bits.

- **Labels:** bug
- **Printed as:** `eslint-lint/nitpicker/time-unit-mismatch`
- **Exception:** If this is intended, add `{"rule":"nitpicker/time-unit-mismatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `{{ left }}` is in {{ leftUnit }} and `{{ right }}` is in {{ rightUnit }}, so the result is off by {{ factor }}x. Bring both sides to one unit first: convert the value once where it enters (`{{ example }}`), and name the result with its unit.
  - `{{ target }}` is named in {{ targetUnit }} but gets `{{ value }}`, which is in {{ valueUnit }} (off by {{ factor }}x). Convert the value once where it enters (`{{ example }}`); or, if the name is wrong, rename it to its real unit.
  - `{{ callee }}` takes {{ targetUnit }} for `{{ parameter }}`, but `{{ value }}` is in {{ valueUnit }} (off by {{ factor }}x). Convert the argument once where it enters (`{{ example }}`).
  - `{{ value }}` is an epoch time, and `{{ operator }}` cuts it to a 32-bit integer, which overflows (epoch milliseconds already, epoch seconds in 2038). Keep the full number: `Math.trunc({{ value }})`.

<a id="eslint-nitpicker-timeout-abandons-operation"></a>

### `eslint/nitpicker/timeout-abandons-operation`

Require the operation raced against a timeout to receive its cancellation.

- **Labels:** reliability, async
- **Printed as:** `eslint-lint/nitpicker/timeout-abandons-operation`
- **Exception:** If this is intended, add `{"rule":"nitpicker/timeout-abandons-operation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `Promise.race` with {{timeout}} does not stop `{{operation}}`: when the timeout wins, the call keeps running and repeats its side effects if the caller retries. Create an `AbortController`, abort it from the timeout path and pass `{ signal: controller.signal }` to the operation, or pass `AbortSignal.timeout(ms)` straight to an API that accepts `signal` and drop the race. An exception fits only for background work that is meant to finish after the caller gave up.
  - `Promise.race` with {{timeout}} does not stop `{{operation}}`, and this call leaves out its `{{parameter}}` parameter, so it keeps running after the timeout wins and a retry overlaps it. Create an `AbortController`, abort it from the timeout path and pass `{ signal: controller.signal }` to the operation, or pass `AbortSignal.timeout(ms)` straight to an API that accepts `signal` and drop the race. An exception fits only for background work that is meant to finish after the caller gave up.

<a id="eslint-nitpicker-unbounded-fan-out"></a>

### `eslint/nitpicker/unbounded-fan-out`

Bound the concurrency of remote calls started per element.

- **Labels:** performance, reliability, async
- **Printed as:** `eslint-lint/nitpicker/unbounded-fan-out`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/unbounded-fan-out`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/unbounded-fan-out","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{combinator}} starts {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Run each call through a limiter created once outside the loop (`const limit = pLimit(8)`, then `limit(() => send(item))`), await fixed-size chunks, or make one batch call when the API has one. An exception fits only when the collection is always small.
  - Run the calls through `pMap` with a limit of 8. The results keep their order, and after a failure no new calls start (`Promise.all` starts them all).
  - Create a limiter of 8 in this function and run each call through it. Calls wait for a free slot, so they start later than before, and a callback that throws synchronously now ends up as a rejected result.
  - Add `{ concurrency: 8 }` so that at most 8 calls run at once. The results keep their order.

<a id="eslint-nitpicker-unbounded-reactive-fan-out"></a>

### `eslint/nitpicker/unbounded-reactive-fan-out`

Bound the concurrency of remote calls that RxJS subscribes per element.

- **Labels:** performance, reliability, async
- **Printed as:** `eslint-lint/nitpicker/unbounded-reactive-fan-out`
- **Fix:** With `nitpicker --fix --rule eslint/nitpicker/unbounded-reactive-fan-out`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"nitpicker/unbounded-reactive-fan-out","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - Add a concurrency limit of {{limit}}.
  - `{{operator}}` without a concurrency argument subscribes to {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Pass a concurrency limit (`mergeMap((item) => load(item), 8)`), use `concatMap` for one call at a time, or `bufferCount(20)` and make one batch call per chunk. An exception fits only when the collection is always small.
  - `merge` subscribes to {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Pass a concurrency limit as the last argument (`merge(...items.map((item) => load(item)), 8)`), or make one batch call when the API has one. An exception fits only when the collection is always small.
  - `forkJoin` subscribes to {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Bound it with `from(items).pipe(mergeMap((item, index) => load(item).pipe(last(), map((value) => [index, value])), 8), toArray())` and sort the pairs by index to keep the input order. That form differs from `forkJoin`: an empty collection emits `[]` where `forkJoin([])` completes without a value, and a source that emits nothing errors in `last()` where `forkJoin` completes without a value. Or make one batch call when the API has one. An exception fits only when the collection is always small.

<a id="eslint-nitpicker-untested-round-trip"></a>

### `eslint/nitpicker/untested-round-trip`

Require a test that runs each exported inverse pair on its own output.

- **Labels:** tests
- **Printed as:** `eslint-lint/nitpicker/untested-round-trip`
- **Exception:** If this is intended, add `{"rule":"nitpicker/untested-round-trip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - {{ message }}
