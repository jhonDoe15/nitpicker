# Async code, I/O and production rules

Part of the [nitpicker-typescript](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- `async`/`await`, never `.then()`. No floating promises.
  Await every task that uses a `using` or `finally`-closed resource before its block ends (no `void` call,
  timer callback or un-awaited async call on it): `nitpicker/no-task-outliving-resource`.
- A close, dispose, stop or `afterAll` function releases every resource even when one release fails:
  `Promise.allSettled` over the releases, then rethrow the first failure, or `try { ... } finally { reset }`;
  never `await a.close(); await b.close();` or `Promise.all` of releases
  (`nitpicker/no-cleanup-skipped-on-failure`).
- A close function that clears a map of pending callbacks or resolve/reject pairs rejects every entry first
  (`for (const entry of pending.values()) entry.reject(new Error('closed'));`), so no caller waits forever
  (`nitpicker/settle-pending-on-close`).
- A scope with a close function releases what it registers: keep the handler and call `off` on the emitter, or
  register with `once` or a `{ signal }` that close aborts, and keep each `setInterval` or retry `setTimeout`
  handle to `clearInterval` or `clearTimeout` it in close (`nitpicker/release-listeners-on-close`).
- A method that runs once per event or item does not add to the owner's disposable store
  (`this._register(...)`, `this._store.add(...)`) or to `process.on(...)`: register once in the constructor or keep
  a per-call handle that is released when the work ends (`nitpicker/no-per-call-registration`).
- A `setTimeout` that rejects or aborts a promise keeps its handle and clears it when the promise settles
  (`.finally(() => clearTimeout(timer))`), and a timer started in an event handler of a component or a disposable
  class keeps its id and clears it on unmount or dispose (`nitpicker/no-uncleared-timeout`).
- Create a `debounce` or `throttle` function once (a class field, module scope, `useMemo` or `useRef`), never per
  call or per render: a new one each time has its own timer, so nothing is debounced
  (`nitpicker/no-per-call-debounce`).
- A teardown that deletes a registry entry by key first checks that the entry is still its own registration:
  `if (map.get(key) === value) { map.delete(key); }`, because a newer registration may have reused the key
  (`nitpicker/no-unguarded-registry-delete`).
- The handle an event subscription returns (a disposable, a `Subscription` or an unsubscribe function) is kept
  and released in dispose, for example `this._register(emitter.onDidChange(...))`, not dropped
  (`nitpicker/no-dropped-subscription-handle`).
- A promise kept in a field or variable and returned on later calls is cleared when it rejects, and only while it
  still holds that attempt: `catch (error) { if (conn === attempt) { conn = undefined; } throw error; }`.
  A promise kept per key in a `Map` is deleted when it rejects: `catch (error) { users.delete(id); throw error; }`
  (`nitpicker/no-cached-rejection`, report-only for the form per key).
- A Map, Set or array in a class field or factory closure that a method adds per request, session or run to is
  removed from when that ends (`finally`, close), bounded by a `size` check, or a `WeakMap`
  (`nitpicker/no-add-only-collection`).
- A timeout does not stop the work it races: `Promise.race([op(), rejectAfter(ms)])` leaves `op` running
  (`timeout-abandons-operation`). Give `op` the `AbortSignal` the timeout aborts (`{ signal: controller.signal }`,
  or `AbortSignal.timeout(ms)` straight to an API that takes `signal`) and drop the race.
- Work behind a timeout does no harm when it is late: stop it with a signal that it checks before each write, or use
  the time limit of the client itself. Never try it again without the same idempotency key, or give back its
  connection, transaction or lock while it still runs (`structure/work-outlives-timeout`, report-only).
- A queue consumer lets the failure of its work reach the queue: throw it, or dead-letter the message. Logging it
  or returning `{ success: false }` marks the job as done (`structure/hidden-job-failure`, report-only).
- Do not update shared state from a value read before an `await` (`state.total += await load()`):
  await into a local first (`const delta = await load(); state.total += delta;`), then read and
  write the shared state with no `await` between them. A lock or queue is not recognized; state
  that is already serialized takes a reviewed exception (`nitpicker/require-atomic-updates`).
- Fan-out: bound concurrent remote or message calls. Run each call through a limiter created outside the loop (`pLimit(8)`, p-queue `concurrency`, Bottleneck `maxConcurrent`) or work through fixed-size chunks. RxJS: `mergeMap(fn, 8)` or `concatMap`, never `forkJoin(items.map(load))`. Never `Promise.all(items.map(send))` over a runtime collection.
- Wire clients, servers, pools and config in the composition root (`src/main/composition-root.ts`,
  `main.ts` or `server.ts`) and pass them into factories; read `process.env` only there.
- Print through a `{ write(text: string): void }` parameter. Only the composition root
  (or a `layout.entryPoints` file) names `process.stdout` / `process.stderr` and passes them in;
  `console.*` is a finding everywhere.
- Parse untrusted input once with zod in `adapters/`; `domain/` takes readonly types it declares.
- A handler never charges an amount the request sends for something that is bought: read the price from storage or
  from a constant table by the item's id, or compare the two before the payment is created
  (`structure/payment-amount-from-request`, report-only).
- A Mongoose document or Sequelize instance keeps its data inside: change `user.toObject()` or `user.toJSON()`, not the
  row, to leave a field out or to add one to an answer (`structure/row-change-without-effect`, report-only).
- Never trust a token that was only decoded (`jwt.decode`, `decodeJwt`, `jwtDecode`, splitting it by hand): verify it
  with the key of whoever signed it and use what the check returns (`structure/unverified-token-trusted`,
  report-only).
- Inside a transaction, send every query to the transaction's own client (`tx`, or `{ transaction }` in Sequelize)
  and pass it to the functions called there (`structure/query-outside-transaction`, report-only).
- Run programs with `execFile(command, [args])`, never a command string.
- In an `async` function or a request handler, use the promise APIs (`readFile` from
  `node:fs/promises`, `access` or `stat` instead of `existsSync`, `promisify(execFile)`,
  `promisify(pbkdf2)`), never `readFileSync`, `execSync`, `pbkdf2Sync` and the other `*Sync` calls of
  `fs`, `child_process`, `crypto` and `zlib`: they block the event loop for every other request
  (`nitpicker/no-sync-node-api-in-async`, entry points included). Module top level, a worker thread
  and a CLI `main` that is only called from startup code stay synchronous. This also holds for an exported handler typed
  with `express`, `fastify` or `next` types, for `bcrypt.hashSync` and `compareSync`, and for a function of the file
  that a handler reaches, also through other functions of the file.
- Split `key:value` text at the first separator (`indexOf` and `slice`, or `[key, ...rest]` with `rest.join(':')`),
  not with `const [key, value] = text.split(':')` or `text.split('=')[1]`, which drop what follows the second
  separator (`nitpicker/no-truncating-pair-split`).
- A `Map`, `Set` or record key made of several runtime strings is not joined with a delimiter
  (`` `${row}-${col}` ``): use `JSON.stringify([row, col])` or a nested `Map`, since `'a-b'` with `'c'` and `'a'`
  with `'b-c'` are the same key (`nitpicker/no-ambiguous-lookup-key`).
- Read a host and port with ``new URL(`http://${host}`)`` (`hostname`, `port`), not `host.split(':')`: an IPv6
  literal `[::1]:3000` has colons of its own (`nitpicker/no-host-port-colon-split`).
- Split text read from a file on every line terminator (`text.split(/\r?\n/)`), not `split('\n')`, which leaves
  a `\r` on each line of a CRLF file (`nitpicker/no-newline-only-line-split`).
- Truncate display text on code points or graphemes (`Array.from(text).slice(0, max).join('')`,
  `Intl.Segmenter`), not `text.slice(0, max)`, which can split an emoji (`nitpicker/no-surrogate-splitting-cut`).
- Parse a URL from runtime text with `URL.parse(text)` or after `URL.canParse(text)`; `new URL(text)`
  throws on text that is not a URL, and `decodeURIComponent(text)` and `decodeURI(text)` throw on a stray `%`:
  wrap them in a `try` with a `catch` that keeps the raw text or answers 400 (`nitpicker/no-unhandled-url-parse`).
- Build an `Intl` formatter or an `Ajv` instance with fixed options once, at module scope or in a
  class field, not per call (`nitpicker/reusable-object-per-call`).
- The same holds for a `zod` object schema made of fixed parts in a handler, loop, component or
  hook, and for `Handlebars.compile`, `ejs.compile`, `_.template` and `MarkdownIt` with fixed
  arguments. In a loop, a callback or a
  comparator, use one `Intl` formatter or collator instead of `toLocaleString` or `localeCompare`
  with options.
- Test an environment variable for a value, not only for `undefined`: `if (!process.env.API_URL)`,
  `process.env.PORT || '3000'`, or a schema with `z.string().min(1)`. `API_URL=` gives `''`, which passes
  `!== undefined`, `in` and `??` (`nitpicker/no-undefined-only-env-check`).
- Regexes: a `g` or `y` regex keeps `lastIndex`, so don't reuse one with `test()` or `exec()`
  across calls; drop the flag or use `text.matchAll(pattern)` (`nitpicker/no-shared-stateful-regex`).
  `match`, `matchAll` and `search` compile a string argument as a regex: use `includes` or
  `startsWith` for text, and escape a parameter before building it into `new RegExp(...)`
  (`nitpicker/no-string-as-regex`).
  A pattern part that never changes the match or does not do what it looks like (an assertion that
  always accepts, a duplicate alternative, `[\w_]`, an empty group) is a `regexp/` finding: remove it
  or fix what was meant; a form with a shorter equivalent (`a{1}`, `(?:ab)c`, `[a]`) takes the
  shorter one.
- A `new Promise` that waits on a listener, a stream or a callback takes `reject` and wires the
  failure to it: `new Promise((resolve, reject) => { source.once('error', reject); ... })`, and a
  node-style callback branches first: `if (error) { reject(error); return; }`. Better, use a form
  that rejects by itself: `once` from `node:events`, `pipeline`/`finished` from
  `node:stream/promises`, or `util.promisify` (`nitpicker/require-promise-reject`). A wait on a
  socket or network stream also gets a deadline: a timer that rejects or `AbortSignal.timeout(ms)`.
- A `sort` comparator returns `0` for equal items and treats a missing `a` and a missing `b` differently: `a - b`,
  `a.localeCompare(b)`, or a nulls-first/nulls-last helper, never `x < y ? 1 : -1`
  (`nitpicker/no-inconsistent-comparator`).
- A merge or lookup keyed by input text skips `__proto__`, `constructor` and `prototype`, or uses
  `Object.hasOwn(table, key)`, a `Map` or an `Object.create(null)` table, never `key in table` on an object literal
  (`nitpicker/no-prototype-key-access`).
- `JSON.stringify` gets values it can write: convert a `bigint`, `Map`, `Set` or `RegExp` first (`String(id)`,
  `[...map]`, `regex.source`) or pass a replacer, never the raw value as a cache key or id
  (`nitpicker/no-lossy-json-stringify`).
- `text.split(separator, limit)` drops everything past `limit` parts: split once at `indexOf(separator)` and `slice`
  both sides, or take `[head, ...rest]` and `rest.join(separator)` when the last field may hold the separator
  (`nitpicker/no-truncating-split-limit`).
- Two optional spreads never set the two halves of one condition under the same key, because only the last is left:
  write `...((from || to) && { at: { ...(from && { gte: from }), ...(to && { lte: to }) } })`
  (`structure/overwritten-optional-spread`, report-only).
- A value made from `options.headers` or `props.className` goes after `...options` or `{...props}`, or the spread
  replaces it with the value of the caller alone (`structure/overwritten-merge`, report-only).
- A value from `.json()` or `JSON.parse` never gets a type with a `Date`, `Map` or `Set` in it: declare the string or
  list that JSON holds and convert it where it is read, `{ ...raw, at: new Date(raw.at) }`
  (`structure/lossy-json-type`, report-only).
- A message that arrives in chunks is searched only in the new chunk: keep the parts in a list and join them once when
  it is complete, and keep arriving bytes in a list until there are enough (`structure/rescanned-stream-text`,
  report-only).
- A search of a graph or tree, such as all folders below one, whose inputs a loop does not change runs once before the
  loop: `const below = foldersBelow(tree, root)`, then `below.has(id)` in it (`structure/unchanged-search-in-loop`,
  report-only).
- A function never changes what another module exports (`settings.verbose = true`, `languages.sort()` on an
  imported list): export a function from the owning module that makes the change, or work on a copy
  (`structure/no-imported-state-change`, report-only).
- A price becomes whole cents with `Math.round(price * 100)`, never with `Math.floor`, `parseInt` or `| 0` and never
  unrounded in a payment request, a stored value or a comparison (`structure/unrounded-cents`, report-only).
- A date is moved by months only from a day every month has: set the day first, `date.setDate(1)`, or go back to the
  last day with `date.setDate(0)` when the day has changed (`structure/skipped-month`, report-only).
- A stored number is changed by the database, `{ increment: 1 }`, `$inc` or `balance = balance - ?`, and not read,
  computed in the code and written back, unless the row is locked first or the write compares a version or the old
  number (`structure/lost-update`, report-only).
- A stored record goes to the client only without its secrets: leave the password hash, reset token, second-factor
  secret and refresh token out of the query, or send only the fields that the client needs
  (`structure/stored-secret-in-response`, report-only).
- A value a caller sends is tested for being missing, `!== undefined` or `??`, never for being truthy, where `0`,
  `false` or empty text can be meant (`structure/ignored-falsy-value`, report-only).
- `JSON.parse` of text read from a file, `localStorage`, a response body or a message runs inside `try { ... } catch {
... }` that returns a failure result or a default, then the value is validated
  (`nitpicker/no-unguarded-json-parse`).
- A temp directory or record id is not made unique by the clock alone: `fs.mkdtemp(path.join(os.tmpdir(), 'prefix-'))`
  and `crypto.randomUUID()`, or a timestamp next to a unique part (`nitpicker/no-time-only-unique-name`).
- A function that receives an `AbortSignal` passes it on to the awaited calls that accept one (`await sleep(1000, { signal })`,
  `fetch(url, { signal })`) and an endless polling loop checks `signal.aborted` or passes the signal on
  (`nitpicker/require-abort-signal-forwarding`).
- An async method of a class with a `dispose`/`close`/`destroy` flag checks the flag after each `await` before it fires an
  event, registers a disposable or starts a timer or process: `if (this._isDisposed) return;`
  (`nitpicker/no-use-after-await-when-disposed`).
- A caught error, rejection reason or `error`/`cause` property of type `unknown` is not tested by truthiness (`if (error)`,
  `props.error || state.error`) or by `typeof e === 'object'` without `e !== null`, because code can throw `undefined`, `0` or
  `''`: keep a presence flag, or compare with `!== undefined` or `'cause' in error` (`nitpicker/no-falsy-error-check`).
- A guard or `catch` that sends a response, calls `next`/`callback` or rejects returns right after it
  (`return res.status(400).json(...)`, `return next()`), so the code below does not run too. A `return` in the callback of
  an awaited `.catch(...)` leaves only the callback: check the result, or use `try`/`catch`
  (`nitpicker/no-send-without-return`).
- A `catch` in a request handler that answers with `{ error }` gives the status too (`NextResponse.json({ error }, {
status: 500 })`, `res.status(500).json({ error })`): without one the failure is sent as `200 OK`. When 200 is meant,
  write `{ status: 200 }` (`nitpicker/no-error-response-without-status`).
- Today's date for a person (the first value of a date field or filter, the value for a date that was not given) is
  formatted in their time zone, `new Intl.DateTimeFormat('en-CA').format(new Date())` or the date library's `format(new
Date(), 'yyyy-MM-dd')`, not cut out of `new Date().toISOString()`, which is the date in UTC and a day off for part of
  every day (`nitpicker/no-utc-date-as-local-date`).
- Code that a comment calls a stand-in ("in a real app ...", "simulate the API call", "mock data for now", "placeholder
  implementation") does the real work or throws a not-implemented error: no fixed return value, fixed data, bare delay,
  unchanged copy or empty function under such a comment (`nitpicker/no-placeholder-implementation`).
- Let TypeScript infer a `const`'s type, or check it with `satisfies`, instead of annotating a known value as
  `unknown`, `object`, `{}` or an open dictionary (`Record<string, Handler>` over an object literal), and call an
  `unknown` type predicate where the value arrives unparsed, not on a value that already has its type
  (`nitpicker/no-known-value-widening`).
- In a project that depends on `effect`: recover from a tagged error with `Effect.catchTag`/`catchTags`, match tags
  with `Match` or `Predicate.isTagged` instead of `_tag ===` or `switch (x._tag)`, build tagged values with their
  `Schema`/`Data` constructors instead of `{ _tag: "..." }`, get a service from its Layer (`yield* UserRepo`) instead
  of importing `makeUserRepo` outside tests, and write `Match.value(x)` for a chain of ternaries over one value
  (`nitpicker/effect-no-manual-error-tag`, `effect-no-manual-tag-comparison`, `effect-no-manual-tagged-construction`,
  `effect-no-service-constructor-imports`, `effect-prefer-match`).
- In a project whose files mostly use them, put a blank line after the imports, between top-level declarations,
  around a binding that spans several lines, before `if`, loops, `switch`, `try` and `return` (a one-line guard `if`
  needs none), and after a block (`nitpicker/require-readable-spacing`; `--fix` inserts them).
- A child process you wait for gets a deadline: `{ timeout: 30_000 }` on `execFileSync`/`spawnSync`, or a
  `timeout` or `signal: AbortSignal.timeout(30_000)` on `execFile` and an awaited `spawn` or `execa`
  (`nitpicker/require-process-timeout`; a build wrapper that only runs a child to completion takes an exception).
- Check a filtered or listed list before turning it into an option (`if (dirs.length === 0) return`), so a tool never
  gets `--dir ''` or ESLint a block with `files: []` (`nitpicker/no-unguarded-option-list`).
- Pass a list that grows with the project (files from a listing or glob, a class path) through an argument file
  (`@args.txt`), standard input, `CLASSPATH` or in chunks, not spread or joined into the arguments of a child process,
  which fails with `E2BIG` on a large project (`nitpicker/no-growing-process-arguments`).
- A deadline on a shell or launcher (`npm run`, `npx`, `gradlew.bat`, `sh -c 'a && b'`, `exec` with `&&`) kills only
  the wrapper: start the executable directly, or start it `detached: true` and kill the group
  (`process.kill(-child.pid)`) on timeout (`nitpicker/no-wrapper-only-timeout`).
- Keep the end of a tool's output when an error message has to shorten it
  (`stderr.slice(-4000)`, or the start and the end with a marker between them): the cause is printed last
  (`nitpicker/no-head-cut-error-output`).
- Pass the real file name to the TypeScript compiler API (`ts.transpileModule(source, { fileName, compilerOptions })`,
  `ts.createSourceFile(fileName, ...)`) when you have it: the default name makes every input the same file and
  relative imports resolve against it (`nitpicker/require-compiler-file-name`).
- A `package.json` field npm accepts in several shapes (`bundleDependencies: true`, `workspaces: { packages }`,
  `man` as a string) is checked with `Array.isArray` or `typeof` before a list member is read from it
  (`nitpicker/no-single-shape-manifest-field`).
- A project linked or copied into a temporary folder and used there (a tsconfig written, a resolving tool started with it as
  `cwd`) is given the `node_modules` of its parent folders at the matching level, because module resolution walks up
  from the temporary folder, or the tool runs in the project (`nitpicker/require-staged-parent-node-modules`).
- A tsconfig that `extends` another and is written to a temporary folder sets `compilerOptions.typeRoots` to the type
  roots of the original config: TypeScript derives the default from the folder of the config it opens
  (`nitpicker/require-moved-tsconfig-type-roots`).
- Look for a tool's config file (`tsconfig.json`, `.eslintrc*`, `.prettierrc*`, `pyproject.toml`) in the parent
  folders, up to the repository root, before falling back to a default: the tool searches upward too, so a package
  covered by a workspace config gets the default otherwise (`nitpicker/no-single-folder-config-lookup`).
- Handle each input of a `Promise.all(files.map(...))` batch on its own (a `try` or `.catch` in the callback, or
  `Promise.allSettled`): one unreadable or unparsable file must not discard the results of the others
  (`nitpicker/no-all-or-nothing-batch`; only `Promise.all(files.map(...))` with `readFile`, `JSON.parse` or an imported
  YAML/TOML/JSON5/JS parser is checked: `for...of`, `forEach` and Java are not covered yet).
- Do not match a language keyword (`/\bcase\b/`) with a regex over raw source text: comments and strings match too.
  Use a parser or a tokenizer, or strip comments and strings first (`nitpicker/no-keyword-regex-over-source`).
- Use only field names that the grammar defines in `childForFieldName` and `childrenForFieldName`: an unknown name
  is not an error, it returns nothing (`nitpicker/no-unknown-tree-sitter-field`).
- A function that walks a tree-sitter tree decides what happens with error nodes: they stand in for any child, so
  check `hasError`, `isError`, `isMissing` or the type `ERROR`, or skip the unit
  (`nitpicker/require-tree-sitter-error-check`).
- Decide whether a child process failed by its exit status (`status !== 0`, `exitCode`, the callback's `error`), not
  by text on its standard error, which also carries warnings and notices (`nitpicker/no-stderr-as-failure`).
- Read `error` and `signal` of a `spawnSync` result before its `status`: a child that could not start, timed out or
  was killed has `status: null`, `process.exit(null)` exits with 0, and a message says "exited with null"
  (`nitpicker/no-status-only-spawn-check`).
- Output that grows with the project (`git ls-files`, `git diff`, `find`, a tool's JSON report) is read as a stream
  (`spawn` and its `stdout` line by line) or from a file the tool writes, not through `execFileSync`/`spawnSync`
  and a `maxBuffer`, which fails with `ENOBUFS` on a large project (`nitpicker/no-buffered-growing-output`).
- Write a list that grows with the input (findings, results, rows) one element per line or in batches, and read it
  back line by line: one `JSON.stringify` or `join` of the whole list throws `Invalid string length` past about 512
  million characters, exactly when the output is largest (`nitpicker/no-whole-list-json-text`).
- Map a long list while it is consumed (a generator that yields each mapped item, or the mapping inside the loop)
  instead of `findings.map(...)` handed to a writer that walks it once (`nitpicker/no-mapped-copy-for-single-pass`).
- Start a Go-built server or checker (`tsgo`, the TypeScript 7 API server, `tsgolint`, `gopls`) with `GOGC` (for
  example 50) or `GOMEMLIMIT` in its `env`, unless the user set one: the default lets its heap grow to twice the live
  size (`nitpicker/require-go-collector-setting`).
- When JVMs are started in a loop or pool with `-Xmx` or `-XX:MaxRAMPercentage`, add a heap goal next to the ceiling
  (`-XX:GCTimeRatio=4`, or `-XX:SoftMaxHeapSize` with ZGC): each JVM otherwise grows to its ceiling and keeps it
  (`nitpicker/require-jvm-heap-goal`).
- Run a type-aware linter or compiler (`tsc`, `tsgo`, `tsgolint`, `--type-aware`) once per bounded batch of files (for
  example 500, each with the files that change the global scope), not once over every file of the project, whose
  program grows with the project (`nitpicker/no-unbatched-heavy-run`).
- When a function combines in-process work with the result of a memory-heavy child process that does not depend on it,
  start the child step first: the parent otherwise keeps the memory of its own work while the child runs
  (`nitpicker/no-child-wait-after-local-work`).
- Read everything you need from one TypeScript program before building the next one in the same function, or build
  each in its own function that returns plain data: two live programs need room for both
  (`nitpicker/no-overlapping-typescript-programs`).
- Keep a value used only while one loop item is processed in a local of the loop body, not in a module-level or field
  map that never drops it: the map grows with the number of items (`nitpicker/no-per-item-cache-growth`).
- Index an unchanging collection once (a `Map` by the compared value) instead of scanning it in a function called from
  a loop or many places (`nitpicker/no-scan-per-call-over-fixed-collection`), and create a cache once for the unit its
  answers hold for, not on every pass of an inner loop (`nitpicker/no-cache-per-inner-unit`).
- Release a z3 `Solver`, `Optimize` or `Fixedpoint` created for one check in a `finally` after the check, when the
  code runs in a loop, a message handler or per item: its native memory is freed only when the JavaScript object is
  collected, which a small worker heap rarely does (`nitpicker/no-unreleased-solver`).
- Keep a per-file parse of the whole project in its own function, so it is dropped before a second whole-project read
  of the same files starts, not alive beside it (`nitpicker/no-parse-held-across-project-read`).
- Load `@typescript-eslint/parser` or `@typescript-eslint/eslint-plugin` when only the parser or only the plugin is
  used, not the whole `typescript-eslint` package with every rule definition
  (`nitpicker/no-aggregate-package-for-one-member`).
- A page of rows has an order: `limit`/`offset`/`take`/`skip`, a Prisma `cursor` or SQL `LIMIT` comes with
  `orderBy` on a unique key (or a tie-breaker after a non-unique one), and `json_agg`/`array_agg` or
  Kysely `jsonArrayFrom` lists sort inside (`json_agg(t ORDER BY t.name)`) (`nitpicker/no-unordered-query`, report-only).
  One row by its `id` or by a unique key declared on its Drizzle table, rows that are only counted, and a batch that
  the same function deletes (or updates so that the query no longer finds it) need no order.
- A runtime array in an SQL `in` list or a multi-row insert gets an empty check and a size bound: return early when
  it is empty, then send it as one parameter (`= any($1::uuid[])`) or split it with the project's chunking
  helper (`nitpicker/no-unbounded-query-array`). This holds for
  `ids.map(() => '?')` and TypeORM's `:...ids` too.
- Time values carry their unit in the name (`timeoutMs`, `ttlSeconds`) and meet only the same unit: convert
  once where a value enters (`ttlSeconds * 1000`, `Math.floor(Date.now() / 1000)`), compare JWT `exp` with
  `Date.now() / 1000`, pass milliseconds to `setTimeout` and `new Date(...)`, and never cut an epoch time
  with `| 0` (`nitpicker/time-unit-mismatch`).
- A database or AWS SDK client gets a timeout once, where it is built:
  `new Pool({ statement_timeout: 30_000 })`, `extra: { statement_timeout: 30_000 }` on a TypeORM data source,
  `requestHandler: { requestTimeout: 30_000, throwOnRequestTimeout: true }` on an AWS SDK client
  (`nitpicker/require-client-timeout`).
- The OpenAI, Anthropic and AWS SDK clients retry by themselves: set the count where the client is built
  (`maxRetries`, `maxAttempts`) and don't wrap the call in another retry, or build the client with
  `maxRetries: 0` (`maxAttempts: 1` for AWS) when your own retry has to stay
  (`nitpicker/no-nested-client-retry`).
- In a server project, dates use UTC or a named zone, never the server's own: `getUTCHours()`,
  `toISOString()`, `Date.UTC(...)`, `{ timeZone }` for `Intl.DateTimeFormat` and `toLocale*String`,
  luxon `{ zone }`, date-fns `{ in: tz(zone) }`, dayjs `.utc()` (`nitpicker/no-local-time-zone`).
- In a server project, a number, boolean or date read from the query string, path, headers or a
  multipart form is converted where it is declared, since the value arrives as text: `z.coerce.number()`,
  `z.stringbool()`, `@Type(() => Number)` with class-validator, `@Transform(({ value }) => value === 'true')`
  for a boolean, `ParseIntPipe`/`ParseBoolPipe` on a single NestJS parameter. Never `z.coerce.boolean()`
  or `@Type(() => Boolean)`: they turn `"false"` into true. The same holds for flags read from the environment
  or URL search parameters, in browser apps (Next.js, Nuxt, Vite, React) too
  (`nitpicker/no-uncoerced-request-input`).
- In a server project, text from a search or filter field is trimmed once before it reaches a lookup:
  `req.query.q?.trim()`, a zod `.trim()` schema, `@Transform(({ value }) => value.trim())` on the DTO field,
  or one global pipe or middleware that trims every string; a padded `" Davis"` finds nothing
  (`nitpicker/no-untrimmed-request-text`).
- Let the database count, filter, sort and aggregate: `count`/`exists`/`findFirst` instead of
  `(await repo.find()).length`, `where` instead of `.filter`/`.some`/`.find` on the rows, `order`/`orderBy`
  instead of `.sort`, and the ORM's aggregate or `groupBy` instead of `reduce`, `Math.max(...rows.map(...))`
  or `groupBy` (`nitpicker/no-in-memory-query`).
- Change or delete many rows with one statement (`update(criteria, values)`, `updateMany`, `delete(criteria)`,
  `deleteMany`, `nativeUpdate`), not by loading them, assigning a constant to each and saving them back
  (`nitpicker/no-loaded-rows-saved-back`).
- Do not let a row that is loaded, changed and saved again overwrite another write
  (`nitpicker/no-unversioned-orm-entity`): `@Property({ version: true })` (MikroORM) or `version: true` in the
  Sequelize model options make the stale save fail. TypeORM's `save` does not compare `@VersionColumn()`: use
  `increment`/`decrement`, a `pessimistic_write` lock in a transaction, or an `update` of only the changed columns
  with the old version in its condition and a check of `affected`. Prisma and Drizzle are not reported.
- Select the one column you read (`select: { email: true }`) and test existence with `exists`/`existsBy`
  (TypeORM) or `findFirst({ where, select: { id: true } })` (Prisma), not by loading whole rows or counting
  (`nitpicker/no-whole-rows-for-one-value`).
- Index every foreign key in the migration that adds it (`CREATE INDEX ON orders (customer_id)`, or an index
  that starts with the column) and give Prisma relations an `@@index([authorId])`: PostgreSQL does not create
  one (`foreign-key-index`).
- Join at most one to-many relation into a query: TypeORM `relationLoadStrategy: 'query'` or a query
  per collection, Sequelize `separate: true` on the other `hasMany` includes, and
  `strategy: 'select-in'` on a MikroORM `populate` (`nitpicker/no-multiple-collection-joins`).
- Index every foreign key: `@Index()` on a TypeORM `@ManyToOne` (or a class `@Index` that starts with it),
  `index: true` on a MikroORM `@ManyToOne`, `index().on(t.orderId)` in a Drizzle `pgTable`
  (`nitpicker/no-unindexed-foreign-key`; with migrations, a `CREATE INDEX` there, `foreign-key-index`).
- Give every field written from a request a validation bound at or below its column width (`z.string().max(30)`,
  `@MaxLength(30)` for `varchar(30)`), and keep the OpenAPI `maxLength`, `minLength` and `pattern` equal to the
  validation of the same property (`field-limit-mismatch`). A column wider than the validation is fine.
- Pick the cheaper collection form: a `Set` (`add`, `has`) for items you search while you collect
  them, a `Map` built once before a loop or handler instead of `find((x) => x.key === key)` in it
  (`Map.groupBy` instead of `filter((x) => x.key === key)`, a `Set` instead of `ids.includes(x.id)`),
  and one `reduce` pass instead of `sort(...)[0]` or `toSorted(...).at(-1)`. Build the `Map` or `Set` outside
  the function that the loop calls and pass it in, not inside it from the same list for every item
  (`nitpicker/no-costly-collection-form`).
- Rows read from a stream, async generator or cursor are handled as they arrive: in `for await`, flush
  a fixed-size batch inside the loop (`if (batch.length >= 500) await save(batch.splice(0))`) and the
  rest after it, never one array of every row (`nitpicker/no-collected-stream-rows`).
- Compile a glob once before a loop or `filter`, not per element: `const isMatch = picomatch(pattern)`
  or `new Minimatch(pattern)` outside, `isMatch(file)` inside; `path.matchesGlob`, `minimatch(file,
pattern)` and `picomatch.isMatch` compile the pattern on every call (`nitpicker/no-pattern-compiled-in-loop`).
- Look an element up by a constant selector, or parse a constant URL, once before a loop, not on every
  pass (`nitpicker/no-constant-lookup-in-loop`).
- Look an installed package or module file up once per process or per folder and keep the result, not with
  `createRequire`, `require.resolve` or `findPackageJSON` again for every item
  (`nitpicker/no-package-lookup-per-item`).
- Climbing to the root, test each level's kind before searching its children or subtree, or use
  `el.closest(selector)`; a `querySelector` or a scan of `children` at every level costs depth times width
  (`nitpicker/no-subtree-search-per-ancestor`).
- In a function that runs for every node of a tree (a recursive walk, an ESLint or `traverse` visitor), never walk
  the node's whole subtree again with a recursive helper or climb to the root: act only at the outermost node, keep
  the answer per node, or pass the depth down (`nitpicker/no-recursive-walk-per-visited-node`).
- Keep a result you test in a local instead of calling again to use it (`const found = lookup(key);
if (found) use(found)`), and call a recursive function once per sub-result (`nitpicker/no-repeated-call`).
- Put cheap early exits first: map, filter or index a collection only after the `if (...) return` that does not
  need the value (`nitpicker/no-work-before-early-exit`).
- Read and handle files one at a time (or through a bounded pool), not all into one array that a later
  loop walks once (`nitpicker/no-read-all-before-pass`).
- Answer a question about the collection of a key once per key, not once per element that has the
  key (`nitpicker/no-repeated-keyed-scan`).
- Merge maps whose values are collections by adding to the collection of each key, never by
  replacing it with `set` or `Object.assign` (`nitpicker/no-replacing-collection-merge`).
- Pair two lists by position before filtering either of them, never after
  (`nitpicker/no-filtered-positional-pairing`).
- Loop over two lists with plain nested `for...of` loops, not a generator that builds a new `[a, b]` for
  every cell (`nitpicker/no-pair-generator-per-cell`).
- List a directory with `{ withFileTypes: true }` and ask each entry its kind, instead of a `stat`
  call per entry (`nitpicker/no-stat-per-listed-entry`).
- Parse a field that many items share (a message, a rule, a path) once per distinct value, not once
  per item (`nitpicker/no-repeated-parse-per-item`).
- Share one read-only value across the items of a loop instead of storing a full copy of it with
  every item (`nitpicker/no-loop-invariant-copy`).
- Grow a group of a `Map` by pushing onto it, not by spreading it into a new array on every item
  (`nitpicker/no-accumulating-group-spread`).
- Never run a query or a request once per item of a loop: fetch or write the items in one query
  (`findByIds`, `createMany`, `WHERE id IN (...)`), also when a helper of yours does the I/O and inside
  `Promise.all(items.map(...))`. For a remote API without a batch endpoint use a limiter or fixed-size
  chunks. Paging loops, retries, a call that takes a whole chunk and broker publishes pass
  (`nitpicker/no-io-in-loop`).
- Start reads that do not use each other's results together: `const [user, orders] = await
Promise.all([getUser(id), listOrders(id)])`, not two awaits in a row (`nitpicker/no-sequential-independent-reads`).
- Await a promise started earlier where its result is first used, after the independent work, so the two
  overlap (`nitpicker/no-early-wait-on-started-work`).
- Don't copy an accumulator array with `concat` on every step of `reduce` or a loop, nor copy a `reduce`
  accumulator with `Object.assign({}, acc, ...)`, `Array.from(acc)`, `slice`, `toSpliced`, `toSorted`,
  `toReversed` or `with`: push into an array created before the loop, change a fresh accumulator in place,
  or build the result with `flatMap` (`nitpicker/no-accumulator-concat`).
- Load a lazy TypeORM relation with the query that reads the items (`relations: { customer: true }` or
  `leftJoinAndSelect`), never with `await item.customer` once per item (`nitpicker/no-lazy-relation-in-loop`).
- Write a cache (`redis.set`/`del`, `cache-manager`, a `Map` filled with a new row) after the transaction call returns, not inside
  its callback (`nitpicker/no-cache-write-in-transaction`).
- A DataLoader batch function returns one entry per key in the order of the keys: `keys.map((key) => byId.get(key) ?? null)`, never the rows as they come, `[]` or `byId.get(key)!` (`nitpicker/no-dataloader-batch-mismatch`).
- Keep a remote call out of a transaction and out of a lock: call before the transaction starts or after it
  commits (and outside the lock), and keep only the shared-state change under the lock
  (`nitpicker/no-remote-call-in-transaction`, `nitpicker/no-remote-call-under-lock`).
- A retried write carries one key for all attempts: a Stripe `idempotencyKey`, a `MessageDeduplicationId`,
  `jobId` or `msgID`, `ON CONFLICT` on an insert, or retry only the read
  (`nitpicker/no-retry-without-idempotency`).
- Don't write to the database and publish a message in one function: write an outbox row in the same
  transaction and let a relay publish it (`nitpicker/no-dual-write`).
- Don't look a row up per element in an RxJS pipeline (`from(ids).pipe(mergeMap((id) => load(id)))`): fetch all
  the rows in one batched query and join them in memory (`nitpicker/no-lookup-per-element`).
- Resolve a GraphQL field of a listed type through a DataLoader (`loaders.owner.load(parent.ownerId)`), never with
  a repository or service call per parent (`nitpicker/no-query-per-parent`).
- Retry an optimistic-lock conflict by re-reading the row by id and re-applying the change inside the retried
  scope, never by saving the entity you loaded before the retry (`nitpicker/no-stale-retry-after-conflict`).
  TypeORM's `save` never throws the conflict: `update` only the changed columns with the old version in the
  condition and throw it when `affected` is 0.
- Write related rows in one transaction and write through the transaction's own manager, never a repository
  injected from outside (`nitpicker/no-unatomic-writes`); decide a write from a read inside the transaction with a
  row lock, or with an atomic `upsert` or `update ... where version = ?` (`nitpicker/no-check-then-write`).
- In a scheduled or queue job, isolate each item of a loop: `try`/`catch` and record the failure per item, queue
  one job per item, or `Promise.allSettled` and report the failures, so one bad item does not skip the rest
  (`nitpicker/no-unisolated-job-loop`).
- Apply the soft-delete or visibility filter the rest of the project applies to a table (`deletedAt IS NULL`, the
  `withDefaultVisibility` helper) to every new read or join of it; a trash or admin query that reads those rows on
  purpose takes the exception (`nitpicker/no-unfiltered-soft-delete-read`).
- Skip deleted items the way the project does in every new loop, `find` or `filter` over a collection that carries
  `isDeleted` (a guard, a helper such as `getNonDeletedElements`, or the narrowed type `NonDeleted<T>`); undo and
  restore code that reads them on purpose takes the exception (`nitpicker/no-unguarded-deleted-items`).
- Declare the auth requirement on every new route the way the project's other routes do (`@Authenticated({ permission })`,
  the guard decorator, the auth middleware), or mark it public with the project's marker
  (`nitpicker/no-route-without-auth`).
- Register an Express body parser before the routes that read `req.body`, and error handlers, with all four
  parameters, after the routes (`nitpicker/no-misplaced-middleware`).
- Take one collection step where one does: `find(p)` not `filter(p)[0]`, `some(p)` not a tested
  `find(p)`, `flatMap(f)` not `map(f).flat()`, no spread copy of an array that is already new or
  into `new Set`/`Promise.all`, `{ ...options }` not `{ ...(options || {}) }`, no length check
  before `some`/`every`, `[await one]` not `Promise.all([one])`, and no `await` inside
  `Promise.all([...])` (`nitpicker/no-wasted-collection-step`).
- Ask a list for an early answer in one step: `rows.some((r) => r.open && r.id === id)` not
  `rows.filter((r) => r.open).some((r) => r.id === id)`, `rows.findLast(p)` not `rows.filter(p).at(-1)` or
  `[...rows].reverse().find(p)`, `rows.some((r) => r.id === id)` not `rows.map((r) => r.id).includes(id)`
  (`nitpicker/no-full-list-for-early-answer`, report-only).
- Ask an object, map or set for one key directly, above all in a loop: `Object.hasOwn(handlers, name)` not
  `Object.keys(handlers).includes(name)`, `byId.has(id)` not `[...byId.keys()].includes(id)`
  (`nitpicker/no-key-list-lookup`, report-only).
- Compare HTTP text case-insensitively and parse structured headers: lowercase a header value, media
  type, charset, scheme, cookie name or file extension (`value.toLowerCase()`) before comparing it, and
  parse `Accept*`, `Content-Type`, `Cache-Control`, `If-None-Match` and `Cookie` with the `content-type`,
  `negotiator`, `accepts` or `cookie` package or the framework's own helper instead of `split(',')` or
  `split(';')` (`nitpicker/no-raw-http-value`). Header names read with `Headers.get`, `req.header` or
  `req.get` ignore case already; a library that is itself the parser takes an exception.
- Name files, folders and types for what they do (`price-rounding.ts`, `PriceRounder`), never
  `utils`, `helpers`, `common`, `misc` or `*Manager`; pure logic shared between features goes in the
  shared folder under such a name (`nitpicker/no-generic-name`).
- A string of five characters or more used three times in a file is named once as a constant
  (`nitpicker/no-repeated-string-literal`).
- Secrets come from the environment or a secrets manager, never from a literal given to `password`, `token`,
  `apiKey` and the like (`nitpicker/no-hardcoded-secret`), and a log call or error message says a secret is
  set or shows a masked tail, never the value (`nitpicker/no-secret-in-log`).
- Base64 of text goes through UTF-8 bytes (`Buffer.from(text, 'utf8').toString('base64')` or `TextEncoder` with a
  bytes-to-base64 step), because `btoa` throws for any character above U+00FF (`nitpicker/no-btoa-on-runtime-text`).
- A header value made from a path, route, user name, request data or JSON is encoded first (`encodeURIComponent`, base64),
  because headers throw for characters above U+00FF (`nitpicker/no-non-latin1-header-value`).
- Bytes that are parsed, compared or written back are decoded with `new TextDecoder('utf-8', { fatal: true })`, not with a
  lenient decoder or a `'utf8'` read written to the same file, which turn invalid bytes into U+FFFD
  (`nitpicker/no-lossy-utf8-decode`).
- A limit stated in bytes is checked on bytes: `Buffer.byteLength(text, 'utf8')` or the length of the `TextEncoder` output,
  not `text.length`, and chunks are cut from the encoded bytes (`nitpicker/no-string-length-as-byte-count`).
- Escaping for another syntax covers the escape character too: one regex with a callback over the backslash and the quote
  (`value.replace(/[\\"]/g, (c) => '\\' + c)`), or `JSON.stringify`, and unescaping is one pass with a callback
  (`nitpicker/no-incomplete-escaping`).
- Generated source code writes a value as `JSON.stringify(value)`, not between hand-written quotes
  (`nitpicker/no-hand-quoted-generated-code`).
- Text received from a socket or an HTTP response is passed through `util.stripVTControlCharacters` (or `strip-ansi`) before it is
  printed to the terminal (`nitpicker/no-unstripped-remote-text`).
- A value in a CSS selector goes through `CSS.escape` (`#${CSS.escape(id)}`, `[data-name="${CSS.escape(name)}"]`), not through
  hand-written quote escaping (`nitpicker/no-unescaped-css-selector`).
- A value put into a URL is encoded or set through `URL`: `encodeURIComponent(value)` in a query value or a path segment,
  `url.searchParams.set(name, value)` on `new URL(base)` instead of appending `?name=value` to a base that may carry a query,
  and an encoded user name and password in a connection URL (`nitpicker/no-unencoded-url-part`).
- A dynamic `import()` of a file goes through a file URL: `await import(pathToFileURL(file).href)`, never a path from
  `path.resolve`, `path.join` or `require.resolve`, which fails on Windows drive paths (`nitpicker/no-dynamic-import-of-path`).
- A URL that comes from data (a stored field, a profile, a document) becomes an `href`, an `iframe` `src` or a
  `window.open` target only through one helper that returns it for `http:` and `https:` and nothing else, with plain text
  as the fallback (`nitpicker/no-unchecked-url-sink`).
- File paths and host names compared across sources are compared with case folded: `path.relative(a, b) === ''`, a normalize and
  lowercase helper on win32 and darwin, or `toLowerCase()` on both hosts, never `===` or `startsWith` on plain strings
  (`nitpicker/no-case-sensitive-path-compare`).
- A query or route value is used as it arrives: `URLSearchParams`, `router.query`, `req.query`, `req.params` and `ctx.query` are
  already decoded, so `decodeURIComponent` goes only on raw text such as `location.search` (`nitpicker/no-double-decode`).
- A path that comes from configuration or the caller is checked with `stat(p)` and `isFile()` (or read in a `try` that handles
  `ENOENT` and `EISDIR`) before it is read, not with `existsSync`, `access` or `pathExists`, which a directory passes
  (`nitpicker/no-directory-passing-existence-check`).
- A `Location` header or a configured path is resolved against the request URL before it is followed or redirected to:
  `new URL(location, requestUrl)`, `Response.redirect(new URL(path, request.url))` (`nitpicker/no-unresolved-relative-url`).
- A redirect or callback target taken from the request is never accepted because it starts with `/`: `//host` and `/\host` are other
  sites. Resolve it against a fixed origin and compare the origin back, allow only exact paths, or reject `//`, backslashes and
  encoded separators (`nitpicker/no-slash-only-redirect-guard`).
- Request headers from a caller are merged through `new Headers(init)` with `has` and `set` (or with every key lowercased), not spread
  into an object next to `Content-Type` or `Authorization` keys, because header names ignore case and the object keys do not
  (`nitpicker/no-case-mixed-header-merge`).
- A glob or pattern turned into a regex or a `LIKE` pattern with `replace` calls is escaped for the target first
  (`escapeRegExp(value).replace(/\\\*/g, '.*')`), then the wildcards are restored from their escaped form
  (`nitpicker/no-unescaped-pattern-translation`).
- User text used as a `LIKE`, `contains`, `startsWith` or `$regex` filter value is escaped first
  (`startsWith: escapeSqlLikePattern(name)`): `%`, `_` and `\` in it are wildcards otherwise
  (`nitpicker/no-unescaped-filter-value`).
- A replacement that comes from data is passed as a function, `text.replace(pattern, () => value)`: a string
  replacement reads `$&`, `$1` and `$$` (`nitpicker/no-expanding-replacement-string`).
- A value put into an HTML string is escaped first, `<td>${escapeHtml(name)}</td>`
  (`nitpicker/no-unescaped-html-interpolation`).
- A path, route, package or host is matched on whole segments, never by text prefix: `a === base ||
a.startsWith(`${base}/`)`, `host === domain || host.endsWith(`.${domain}`)`, `new URL(x).hostname` for a URL
  (`nitpicker/no-prefix-without-boundary`).
- A suffix or prefix is removed with an anchored check, never a string `replace` (`name.replace('.git', '')`
  also hits `blog.git.io`): `name.replace(/\.git$/, '')`, `endsWith` with `slice`, or `url.port = next` on a parsed
  URL (`nitpicker/no-unanchored-affix-replace`).
- A key normalized with `toLowerCase()` or `toUpperCase()` is looked up in a collection normalized the same way: build
  the set with `names.map((name) => name.toLowerCase())`, and fill and read a map with the same normalized key
  (`nitpicker/no-case-mismatched-lookup`).
- A precondition message names the value it checks: `if (!timeUnit) throw new Error('timeUnit must be set')`, not
  another parameter (`nitpicker/no-mismatched-precondition-message`).
- Query text built from parts reads as one valid statement once joined: a bind placeholder after every `LIKE` and `=`,
  as many values as columns in an `INSERT`, and a space at the start of every appended fragment
  (`nitpicker/no-malformed-query-text`).
- An object-store listing follows its pages: `paginateListObjectsV2`, or a loop on `NextContinuationToken`; a search
  call sets its `LIMIT` and loops (`nitpicker/no-unpaged-listing`).
- A method that wraps a same-named method returns its result: `return this.delegate.update(x)`, not a bare
  `this.delegate.update(x)` (`nitpicker/no-dropped-delegate-result`).
- Arguments go in the order of the parameters: passing `docs` into the slot of `proc` when `docs` is another
  parameter of the callee is a swap (`nitpicker/no-swapped-arguments`); pass an options object when the
  order is easy to mix up.
- In a tree walk (a lint listener on a broad node type, a `forEachChild` visitor, a loop over nodes), test the
  node's kind, name or text before asking the type checker about it; look up a symbol only for nodes whose
  name can be one you want (`nitpicker/no-type-lookup-per-node`).
- Do not pick a union member by its place in `type.types` (`[0]`, `find`, `at(-1)`, a map built from a
  `flatMap` over it) or compare `typeToString` text: the compiler does not promise member order; choose by
  declaration position or name (`nitpicker/no-union-order-dependence`).
- A pooled connection, query runner, session, lock or bundle is released in `finally` (or declared with `await using`), not by
  a statement after the work that a throw or early return skips (`nitpicker/no-release-outside-finally`).
- A descriptor from `fs.openSync` or a `FileHandle` from `open` is closed in `finally` (or declared with `await using`);
  to create or empty a file use `writeFileSync(path, '')`, and close a descriptor given to `spawn` as stdio in the parent
  (`nitpicker/no-unclosed-file-descriptor`).
- Node streams are chained with `pipeline(a, b, c)` from `node:stream/promises`, not `a.pipe(b).pipe(c)`, because `pipe`
  forwards no errors (`nitpicker/no-pipe-dropping-errors`).
- A child process whose output or exit code you use is waited on with `'close'` (handler `(code, signal)`, a signal or
  missing code is a failure), not `'exit'`, which can fire before the output is drained (`nitpicker/no-child-exit-event`).
- A cache or query key names every input of the value stored under it: the environment, registry settings or table
  variant a computation reads belong in the `queryKey` array or the key string (`nitpicker/no-incomplete-cache-key`).
- A record read or changed by an id from the request keeps the owner field the project's other queries on that model
  carry (`{ _environmentId, _subscriberId, _id: command.notificationId }`), or checks the caller's access first
  (`nitpicker/no-unscoped-record-access`).
- A Prisma or TypeORM filter takes a value that cannot be `undefined`, because both clients then drop the condition and
  the query matches every row. Check the value first: `if (!session?.user?.id) return null;` before
  `findMany({ where: { userId: session.user.id } })` (`nitpicker/no-optional-orm-filter`).
- A local callback or companion server listens on the loopback host
  (`server.listen(port, '127.0.0.1', callback)`), and passes `'0.0.0.0'` only when it must accept remote
  connections (`nitpicker/no-listen-on-all-interfaces`).
- A recursive walk over a graph that can contain cycles (an error `cause` chain, `parent` links, a recursive type)
  passes a visited `Set` or a depth limit down (`nitpicker/no-unguarded-cyclic-recursion`).
- A walk over operands stays shallow on generated input: a function does not recurse into both `left` and
  `right` of its parameter without a depth limit; loop over the left-leaning chain and recurse only into the right
  operand, or use an explicit stack (`nitpicker/no-operand-depth-recursion`).
- Every entry point into a guarded recursion checks the same guard: when one function refuses a turn through an
  in-progress `Set` or `Map`, a sibling that reaches the same recursion checks it too, or calls the guarded one
  (`nitpicker/no-unguarded-recursion-entry`).
- A cache never stores an answer a recursion guard may have cut short: skip the `set` when a deeper turn was refused,
  or mark the value as partial (`nitpicker/no-cache-after-guard-fallback`).
- A worklist pass whose transfer can remove facts keeps the last output per edge and recomputes each input from them,
  instead of joining into one stored input (`nitpicker/no-shrinking-worklist-join`).
- A worklist that can add several items per turn keeps a `Set` of the items already expanded; a depth limit alone
  does not bound how many paths reach an item (`nitpicker/no-depth-only-worklist`).
- A stream is decoded and searched as a whole, not chunk by chunk: collect the chunks and decode once, pass
  `{ stream: true }` to a `TextDecoder`, or search each new chunk with the end of the one before (`nitpicker/no-chunkwise-stream-text`).
- A pino, bunyan or winston call keeps every value it is given: the values go in the fields object first
  (`log.info({ config }, 'loaded config')`) or one per placeholder, and a winston logger fills placeholders only
  with `format.splat()` (`nitpicker/no-dropped-log-arguments`).
- A pino, bunyan or winston message stays constant: the values go in the fields (`log.info({ orderId }, 'loaded order')`,
  winston `logger.info('loaded order', { orderId })`), never in a template or a `+` concatenation
  (`nitpicker/no-interpolated-log-message`).
- Each finding names the allowed form. A deliberate exception goes in `nitpicker.config.json`
  `exceptions` (rule, paths, reason), never inline.
- The `$schema` line of `nitpicker.config.json`
  (`"$schema": "./node_modules/nitpicker/spec/config.schema.json"`)
  lets the editor flag a misspelled key or a value the run refuses; nitpicker ignores it. Keep it
  when you edit the file.
- A `fetch` response is checked (`res.ok` or `res.status`) before `res.json()` reads it, or read as text and parsed in
  `try`: a proxy or gateway error page is HTML, and the `SyntaxError` hides the status (`nitpicker/no-unchecked-response-json`).
- A number that was parsed or computed is checked with `Number.isFinite(x)`, not only `isNaN(x)`: `Infinity` passes
  `isNaN` (`nitpicker/no-nan-only-check`).
- A count computed by subtraction is clamped before `repeat` or `new Array`: `' '.repeat(Math.max(0, width - text.length))`
  (`nitpicker/no-negative-count`); a negative count throws a `RangeError`.
- A bounds check before a read rejects with `index >= list.length` (or accepts with `index < list.length`); `>` and `<=`
  let `index === length` through to an `undefined` read (`nitpicker/no-index-bound-off-by-one`). `>` is right only for
  an insertion position.
- A backoff delay does not grow by `1 << attempt` or `2 ** attempt` without a bound: cap the exponent
  (`Math.min(attempt, 10)`) and clamp the delay with `Math.min` (`nitpicker/no-overflowing-backoff`); the shift wraps
  at 32 bits and the power reaches `Infinity`.
- A duration or a timeout is measured with a monotonic clock, not two wall-clock reads: read
  `performance.now()` for both ends instead of subtracting two `Date.now()` readings (`nitpicker/no-wall-clock-elapsed`).
