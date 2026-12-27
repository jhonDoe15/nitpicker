# TypeScript and JavaScript: static checks

Prettier, the TypeScript compiler, the dependency-cruiser architecture rules, the entry-point check and the coding-standards checks. This page lists 22 rules. [All pages](README.md).

The guide for these rules: [docs/typescript-strict-preset.md](../typescript-strict-preset.md).

Unless an entry says otherwise:

- **Presets:** TypeScript and JavaScript
- **Analyzers:** `dependency-architecture`
- **Fix:** None: fix it by hand.

<a id="dependency-architecture-domain-does-not-import-adapters"></a>

### `dependency-architecture/domain-does-not-import-adapters`

Domain does not import adapters.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** domain/ stays pure and may not import adapters/. Define the dependency as a type in domain/ and let adapters/ implement it. An exception fits only when it is deliberate; its paths are the importing files.
- **Exception:** If this is intended, add `{"rule":"domain-does-not-import-adapters","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-domain-does-not-import-id-libraries"></a>

### `dependency-architecture/domain-does-not-import-id-libraries`

Domain does not import id libraries.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** domain/ may not import ID or random-data libraries (uuid, nanoid, cuid, ulid, faker). Take the ID as a parameter from adapters/. An exception fits only when it is deliberate; its paths are the importing files.
- **Exception:** If this is intended, add `{"rule":"domain-does-not-import-id-libraries","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-domain-does-not-import-module-state"></a>

### `dependency-architecture/domain-does-not-import-module-state`

Domain does not import module state.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** domain/ may not import module state (state/, \*-state, \*-store files). Receive the state as a parameter and return the new value. An exception fits only when it is deliberate; its paths are the importing files.
- **Exception:** If this is intended, add `{"rule":"domain-does-not-import-module-state","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-domain-does-not-import-network-or-database-clients"></a>

### `dependency-architecture/domain-does-not-import-network-or-database-clients`

Domain does not import network or database clients.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** domain/ may not import network or database clients. Call the client from adapters/ and pass the data into domain/ as a parameter. An exception fits only when it is deliberate; its paths are the importing files.
- **Exception:** If this is intended, add `{"rule":"domain-does-not-import-network-or-database-clients","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-domain-does-not-import-node-io"></a>

### `dependency-architecture/domain-does-not-import-node-io`

Domain does not import node io.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** domain/ may import only pure Node modules (path, url, util, assert, buffer, events, string_decoder, punycode, querystring, and their subpaths such as path/posix). Do the I/O in adapters/ and pass the result in as a parameter. An exception fits only when it is deliberate; its paths are the importing files.
- **Exception:** If this is intended, add `{"rule":"domain-does-not-import-node-io","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-domain-does-not-import-the-logger"></a>

### `dependency-architecture/domain-does-not-import-the-logger`

Domain does not import the logger.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** domain/ may not import the logger. Return a result describing what happened and let adapters/ log it. An exception fits only when it is deliberate; its paths are the importing files.
- **Exception:** If this is intended, add `{"rule":"domain-does-not-import-the-logger","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-domain-does-not-reach-io-through-shared"></a>

### `dependency-architecture/domain-does-not-reach-io-through-shared`

Domain does not reach io through shared.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** domain/ reaches Node I/O or a client through a shared/ module it imports. Move that dependency out of the shared module, or do the work in adapters/ and pass the result into domain/ as a parameter. An exception fits only when it is deliberate; its paths are the importing files.
- **Exception:** If this is intended, add `{"rule":"domain-does-not-reach-io-through-shared","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-feature-internals-only-through-index"></a>

### `dependency-architecture/feature-internals-only-through-index`

Feature internals only through index.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** Import a feature only through its public index.ts (src/main/features/\<name>/index.ts), not its internal files.
- **Fix:** With `nitpicker --fix --rule dependency-architecture/feature-internals-only-through-index`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"feature-internals-only-through-index","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-features-do-not-import-composition-root"></a>

### `dependency-architecture/features-do-not-import-composition-root`

Features do not import composition root.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** Features do not import the composition root. Accept the dependency as a parameter; only the composition root wires features together.
- **Exception:** If this is intended, add `{"rule":"features-do-not-import-composition-root","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-features-do-not-import-other-feature-internals"></a>

### `dependency-architecture/features-do-not-import-other-feature-internals`

Features do not import other feature internals.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** Import another feature only through its public index.ts (src/main/features/\<name>/index.ts), not its internal files.
- **Exception:** If this is intended, add `{"rule":"features-do-not-import-other-feature-internals","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-no-import-outside-roots"></a>

### `dependency-architecture/no-import-outside-roots`

No import outside roots.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** Production code imports only from layout.sourceRoots: move the imported code under a source root, or add its folder to layout.sourceRoots so the gate checks it.
- **Exception:** It has no exception: move the code under a source root, or add its folder to `layout.sourceRoots`.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-no-production-cycles"></a>

### `dependency-architecture/no-production-cycles`

Production modules import each other in a cycle of value imports (unlike dependency-cruiser with `tsPreCompilationDeps`, an import used only as a type does not close a cycle).

- **Labels:** maintainability
- **Why it is on:** A cycle makes modules impossible to load, test or replace one at a time.
- **Allowed form:** Break the cycle: move the shared part to a module both import, or pass the dependency in as a parameter.
- **Exception:** If this is intended, add `{"rule":"no-production-cycles","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-no-production-to-test"></a>

### `dependency-architecture/no-production-to-test`

Production code imports a test file or a file under a test root.

- **Labels:** maintainability
- **Why it is on:** Code that ships must not depend on code that only tests use.
- **Allowed form:** Move what both need to a production module, or keep the import in a test.
- **Exception:** If this is intended, add `{"rule":"no-production-to-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="dependency-architecture-shared-does-not-import-features"></a>

### `dependency-architecture/shared-does-not-import-features`

Shared does not import features.

- **Labels:** maintainability
- **Why it is on:** dependency-cruiser checks the import graph of the production code against the architecture rules of the strict preset.
- **Allowed form:** Shared code does not import features. Move the dependency into the feature, or pass it in as a parameter from the composition root.
- **Exception:** If this is intended, add `{"rule":"shared-does-not-import-features","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Strict preset guide](../typescript-strict-preset/layout-and-boundaries.md)

<a id="prettier-format-prettier-prettier"></a>

### `prettier-format/prettier/prettier`

Lines that Prettier would format differently.

- **Labels:** style
- **Analyzers:** `prettier-format`
- **Why it is on:** One layout for every file, so that reviews are about the code and not its formatting.
- **Allowed form:** Run `nitpicker --fix`: it formats the changed files that were formatted on the base, with the gate's Prettier config.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"prettier/prettier","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="typescript-typecheck-ts-code"></a>

### `typescript-typecheck/TS<code>`

A TypeScript compiler error, with the compiler code (`TS2322`).

- **Labels:** bug
- **Printed as:** `typescript-typecheck/TS<code>`
- **Analyzers:** `typescript-typecheck`
- **Why it is on:** The project type-checks under the strictest compiler options of the preset.
- **Allowed form:** Fix the type error.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** A compiler error has no exception: fix the type error. A config entry for one is rejected.

<a id="typescript-typecheck-ts4111"></a>

### `typescript-typecheck/TS4111`

A property of a type with an index signature read with dot access (`env.NODE_ENV`).

- **Labels:** style
- **Analyzers:** `typescript-typecheck`
- **Why it is on:** The preset turns on `noPropertyAccessFromIndexSignature`, so a read that may be undefined looks different from a declared property.
- **Allowed form:** Read it with brackets (`env['NODE_ENV']`), or declare the property on the type.
- **Exception:** A compiler error has no exception: fix the type error. A config entry for one is rejected.

<a id="typescript-typecheck-ts7005"></a>

### `typescript-typecheck/TS7005`

A variable whose type is implicitly `any`.

- **Labels:** maintainability
- **Analyzers:** `typescript-typecheck`
- **Why it is on:** The preset turns on `noImplicitAny`, so every value has a type the checker can follow.
- **Allowed form:** Give the value a type at its source, or narrow an `unknown` value before using it.
- **Exception:** A compiler error has no exception: fix the type error. A config entry for one is rejected.

<a id="typescript-typecheck-ts7006"></a>

### `typescript-typecheck/TS7006`

A parameter whose type is implicitly `any`.

- **Labels:** maintainability
- **Analyzers:** `typescript-typecheck`
- **Why it is on:** The preset turns on `noImplicitAny`, so every value has a type the checker can follow.
- **Allowed form:** Give the value a type at its source, or narrow an `unknown` value before using it.
- **Exception:** A compiler error has no exception: fix the type error. A config entry for one is rejected.

<a id="typescript-typecheck-ts7031"></a>

### `typescript-typecheck/TS7031`

A destructured binding whose type is implicitly `any`.

- **Labels:** maintainability
- **Analyzers:** `typescript-typecheck`
- **Why it is on:** The preset turns on `noImplicitAny`, so every value has a type the checker can follow.
- **Allowed form:** Give the value a type at its source, or narrow an `unknown` value before using it.
- **Exception:** A compiler error has no exception: fix the type error. A config entry for one is rejected.

<a id="typescript-typecheck-ts7034"></a>

### `typescript-typecheck/TS7034`

A variable whose type is implicitly `any` in some places.

- **Labels:** maintainability
- **Analyzers:** `typescript-typecheck`
- **Why it is on:** The preset turns on `noImplicitAny`, so every value has a type the checker can follow.
- **Allowed form:** Give the value a type at its source, or narrow an `unknown` value before using it.
- **Exception:** A compiler error has no exception: fix the type error. A config entry for one is rejected.

<a id="typescript-typecheck-ts7053"></a>

### `typescript-typecheck/TS7053`

An element access that is implicitly `any`, since the key cannot index the type.

- **Labels:** maintainability
- **Analyzers:** `typescript-typecheck`
- **Why it is on:** The preset turns on `noImplicitAny`, so every value has a type the checker can follow.
- **Allowed form:** Give the value a type at its source, or narrow an `unknown` value before using it.
- **Exception:** A compiler error has no exception: fix the type error. A config entry for one is rejected.
