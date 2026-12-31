# Everywhere

Part of the [TypeScript strict preset guide](../typescript-strict-preset.md).

- `@typescript-eslint/no-unused-vars` checks every parameter of production code, not only the ones
  after the last used one (`args: 'all'`). A parameter finding is held to the edited lines, like a
  formatting finding: an unused parameter on a line you add or edit is new, also in a function
  that already had another one, and one on a line you did not touch stays unchanged. Other unused
  names (variables, imports, caught errors) keep the ratchet: a function must not gain more of
  them. Remove the parameter and update the callers. A parameter that an override or a callback
  signature requires starts with `_` (`(_event, context) => context`); that is the one marker,
  and `nitpicker/naming-convention` already accepts it. A destructured property is dropped from
  the pattern or renamed (`{ total: _total }`), and a callback whose position matters (an Express
  error handler takes four parameters) renames the unused one (`_req`). A key destructured only to
  leave it out of a rest object (`const { a, ...rest } = options`) is not reported. Tests keep
  ESLint's default (trailing unused parameters). The JavaScript preset uses the same options.
- `nitpicker/no-self-recursion`: no function that calls itself or refers to itself
  (`xs.flatMap(flatten)` inside `flatten`), and no functions of one file that call each other
  (`evens` and `odds`), in all production code (`domain/`, `adapters/`, the composition root and
  shared code), not in tests. A reference counts when it is called, constructed or passed to an
  array method (`map`, `flatMap`, `forEach`, `filter`, `reduce`, `sort` and the like); a
  component that renders itself in JSX, `setTimeout(poll)` and an event handler that removes
  itself are not reported. A recursion that stops at a fixed depth is not reported: every call of the
  cycle passes on one parameter that counts the calls (`depth + 1`), and no way around the cycle misses
  a comparison of it with a number, or a constant of the same file, of at most 500
  (`if (depth > MAX_DEPTH) return undefined;`). A call inside a callback counts as the enclosing function's call when
  the callback is an array-method callback or is passed to a call whose result is used
  (`await limit(() => crawl(link))`); a callback handed to a timer or an event registration
  (`setTimeout`, `on`, `addEventListener`, `subscribe` and the like) or to a call written as a bare
  statement is its own function. Allowed forms: a retry or poll
  is a `for...of` over attempt numbers with `await` inside the loop; a tree walk (directories, AST,
  JSON) is a `for...of` over a worklist that each step pushes the node's children onto
  (`for (const node of pending) { pending.push(...children) }`); flat data uses `map`, `filter`,
  `flatMap` or `Object.fromEntries`. `domain/` has no loops and no recursion, so a walk over a tree
  of unknown depth moves to `adapters/`, which passes `domain/` the flat result.
- `nitpicker/no-cleanup-skipped-on-failure`: cleanup must not stop at the first failed release. In a
  function named `close`, `dispose`, `destroy`, `shutdown`, `stop`, `teardown`, `disconnect` or `end` (also
  `onModuleDestroy`, `onApplicationShutdown`, `[Symbol.dispose]`), in an `afterAll`, `afterEach` or `after`
  callback, in a callback registered for `SIGTERM`, `SIGINT` or `beforeExit`, and in an `onClose` hook (`app.addHook('onClose', ...)`), it reports a
  release call, awaited or not, (`close`, `disconnect`, `destroy`, `end`, `quit`, `stop`, `terminate`, `unsubscribe`,
  `dispose`) that a later statement of the same block follows with another release call or a state reset
  (an assignment of `undefined`, `null`, a literal or a new collection, or `.clear()`), also when the release sits
  in an `if`, a loop or a `return`, since a rejection
  skips those steps and leaves the next start with a half-closed client. It also reports `Promise.all`
  over two or more release calls or a `.map` callback that releases, which rejects at the first failure
  and leaves the others unobserved. Allowed: `Promise.allSettled` over the releases and a rethrow of the
  first failure, `try { await a.close(); } finally { this.a = undefined; }`, a `try`/`catch` around each
  release, or one release per block.
- `nitpicker/settle-pending-on-close`: a close function must settle the pending requests its scope keeps. For a
  class or a factory function with a close, dispose, stop or shutdown function, it reports a `Map`, object or
  array that gets `resolve` and `reject` pairs, deferreds or promise settle functions added (a function or an
  object with such members under a name such as `resolve`, `reject`, `deferred`, `resolver` or `settle`, or any
  function when the collection is named `pending`, `inFlight`, `waiting`, `waiters`, `callbacksById` or
  `requests`; event handler registries such as `handlers` or `listeners` are not pending requests) when no
  close function, nor a function it calls (three levels deep), passes the collection to a call or a
  `forEach`, iterates it (also through a local alias or a snapshot) and settles or hands each entry on.
  Failure paths that give up before close (a decode error, a give-up timeout) are not read: the preset has no
  advisory level, and a report-only form would be a finding nobody can act on. A `.clear()` alone leaves every caller still waiting hanging forever. Allowed: reject
  or resolve each entry before clearing, or hand the collection to a helper that does.
- `nitpicker/release-listeners-on-close`: listeners and timers must be released by the scope that registers
  them. In a class or factory with a close, dispose, stop or shutdown function, outside composition-root
  files, it reports `on`, `addListener` and `addEventListener` on an emitter held in a field (`this.socket`),
  a closure or module variable or `process` when nothing in the scope calls `off`, `removeListener`,
  `removeEventListener` or `removeAllListeners` (or closes or destroys the emitter) on it, and a
  `setInterval`, or a `setTimeout` whose handle is kept in a field or long-lived variable, that the scope
  never passes to `clearInterval` or `clearTimeout`. Emitters created inside the method that uses them, a
  registration in the constructor or at the top level of the factory that creates the emitter (it runs once per
  emitter) and `process.on`, which the composition-root rule owns, `once: true`, an `AbortSignal` option and a `setTimeout` inside a `new Promise` executor are left alone.
  Allowed: keep the handler or handle and release it in close, or register with a signal that close aborts.
- `nitpicker/no-per-call-registration`: a method that runs once per event or item must not register a
  disposable or process listener that lives as long as its owner. In a class method (not the constructor, a getter
  or an `init*`, `setup*`, `activate*`, `register*`, `create*`, `start*` or mount-style method) that is an event
  handler (named `on*` or `handle*`, also an arrow function field), runs in a loop or an iterator callback, is called
  in a loop of another method or from a callback given to `on*`, `subscribe` or `addEventListener`, or is passed as a
  handler there, it reports `this._register(x)` and `this.<store>.add(x)` (a field declared
  or created as a `DisposableStore`, `CompositeDisposable` or `DisposableCollection`) when `x` is created in the
  call (`new ...`, `toDisposable(...)`, an `on*` event subscription), and `process.on(...)` or
  `process.addListener(...)` with a function created in the call. Lazy creation (an `if` on the field that is
  assigned), a field released in the method (`dispose`, `clear`) or elsewhere in the class (`clear`, `delete`), a
  store cleared by the class, a `process.off` in the method, a registered callback that removes its own entry from the
  store, a method only called from the constructor or a field initializer, `once` and constructors are left alone. Allowed:
  register once in the constructor or a field initializer, keep the per-call handle in a `MutableDisposable` or a
  cleared store, or keep the handler in a variable and remove it when the work ends.
- `nitpicker/no-uncleared-timeout`: a `setTimeout` whose handle is dropped must not guard work that can finish
  first or whose owner can go away. It reports a statement `setTimeout(...)` directly in a `new Promise` executor
  when the callback rejects (or calls `abort`, `destroy`, `close` or `kill`) and the executor settles the promise
  by another path, so the timer stays armed after a success; a statement `setTimeout(...)` in an event handler
  inside a React component or hook (not an effect) whose callback calls a state setter, when the component never
  calls `clearTimeout`; and a statement `setTimeout(...)` in a per-event method of a class with a close, dispose,
  `disconnectedCallback`, `ngOnDestroy` or `componentWillUnmount` method, whose callback uses `this`, when the
  class never calls `clearTimeout`. A kept handle, `.unref()`, a sleep (`setTimeout(resolve, ms)`), timers that only
  run plain functions and a callback that first tests a mounted or disposed flag (`if (mounted.current)`,
  `if (!this._disposed)`) are left alone. Allowed: keep the handle and clear it when the work settles
  (`finally`), on unmount or in dispose, or pass an `AbortSignal` the owner aborts.
- `nitpicker/no-per-call-debounce`: a debounced or throttled function must be created once. It reports
  `debounce` and `throttle` from `lodash`, `lodash-es`, `lodash.debounce`, `lodash.throttle`, `lodash/debounce`,
  `es-toolkit`, `throttle-debounce`, `just-debounce-it`, `just-throttle` or `underscore` (or a local function with
  that name) when the call is invoked at once (`debounce(fn, 100)(value)`), is an argument of a call in a class
  method that is not a constructor or an `init*`, `setup*`, `ngOnInit` or mount-style method, is kept in a local that
  the same function calls (`const d = debounce(fn, 100); d(value)`), or sits in a React
  component or hook body (or a handler inside it) outside `useMemo`, `useCallback`, `useRef`, `useState` and
  effects. Each call or render then gets a new timer, so nothing is debounced. A factory that returns the
  debounced function, a class field, a module-level constant, `this.f = debounce(...)` and the RxJS operators are left
  alone. Allowed: create it once (a field, module scope, `useMemo`, `useRef`) and call that function.
- `nitpicker/no-unguarded-registry-delete`: a teardown that deletes a registry entry by key must check that the
  entry is still its own. When a function does `map.set(key, value)` (the map is a field of `this` or a variable
  declared outside the function, the key is a literal or taken from a parameter, the value is a variable) and a
  nested function created after it (a `toDisposable` callback, `onDidClose`, `.finally`, a returned function or
  `dispose`) calls `map.delete(key)` without comparing `map.get(key)` with `value`, it reports the delete: a newer
  registration under the same key would be removed by the old teardown. Fresh keys (`generateUuid()`, a counter),
  a function that rejects duplicates with `map.has(key)` or with a `map.get(key)` read before the `set` (`if (!map.get(key))`,
  an in-flight lookup that returns the existing entry), a comparison through a local alias of the value, an inline `new`
  value and deletes in the same call are left alone. Allowed: `if (map.get(key) === value) { map.delete(key); }`.
- `nitpicker/no-dropped-subscription-handle` (needs type information): the handle returned by an event
  subscription must not be dropped in a long-lived object. For an expression statement that is a call named
  `on*`, `subscribe*`, `listen*`, `watch*`, `observe*`, `autorun`, `addListener`, `addEventListener` or
  `register*` (not a `this.register*` method) whose result type has a `dispose()` or `unsubscribe()` method (or is a
  `() => void` function; an optional call `a?.onX(...)` counts), in a class with a close, dispose, destroy or `ngOnDestroy` method or at module level, it
  reports the dropped handle: the listener is never removed. `once*` calls, an emitter that is a field the class
  creates itself, `void` calls, and an RxJS `subscribe` after `take`, `first`, `takeUntil`, `takeUntilDestroyed` or an
  HTTP client call are left alone. Allowed: register the handle (`this._register(...)`, `store.add(...)`), keep it
  in a field that dispose releases, or use `once`.
- `nitpicker/no-cached-rejection` (needs type information): a cached promise must not keep a rejection or let
  a stale attempt win. When a class field (`this.conn`) or a closure or module variable that outlives the call is
  assigned a promise (by type) and reused through a guard (`if (conn) return conn`, `conn ??= start()`,
  `conn ||= start()`, `return conn ?? (conn = start())`, `if (!conn) conn = start(); return conn`), it reports
  the assignment when no rejection path clears it (an assignment of `undefined`, `null` or `void 0` inside a
  `catch` or a `.catch`, `.then` or `.finally` callback of the same function), and reports the clearing when it
  never compares the binding with the attempt (`conn === attempt`). Unknown types are never findings, and
  an assignment that always replaces the value without a guard is a fresh attempt and is left alone. Concurrent lazy loads that do not share one in-flight promise are not reported: that needs data flow across calls, and the rule reads one function at a time. A static field cached through the class name (`A.c ??= connect()`) is not tracked. A clear inside a `finally` block or a same-class helper that the rejection path calls counts. Allowed:
  `const attempt = start(); conn = attempt; try { return await attempt; } catch (error) { if (conn === attempt)
The same holds for one promise per key in a `Map`; this form is report-only. `map.set(key, promise)`
is reported when it runs only on a miss (`if (cached) return cached`, `if (!map.has(key))`, `if (!promise)`), the same function returns or awaits the entry
on a hit, the promise can reject, and nothing removes the entry. The map must outlive the call and belong to this
file alone: a module variable that is not exported, a `private`or`#` field, or a variable of a top-level factory
  that returns the function. It stays silent when:
  - any code of the file deletes, clears or replaces entries, except a close function and a reset for tests
    (`resetUsersForTests`) that no `catch` or rejection callback calls, or passes the map on;
  - the stored promise handles its own failure (`.catch(() => undefined)`, a second `then` callback, a function whose
    `await`s are all inside `try` with a `catch` that does not throw), or a `.catch(...)` statement handles it apart;
  - the failure would be the same again (`crypto.subtle` calls, `import()`, which the runtime remembers
    itself), or the name of the map says that it keeps failures (`failures`, `errors`);
  - the hit has another condition (`if (cached && !isStale(id))`), or the map lives for one operation: a local map, a
    React hook, a factory or class that a function of the same file calls or constructs (also through a field of
    another class, or a method that another method calls), one whose parameters name an operation (`context`, `requestContext`, `request`, `signal`,
    `deadline`, `transaction`, also in a destructured parameter) or have the type of one (`AbortSignal`,
    `CancellationToken`, `Pick<Input, 'signal'>`), or a class declared per operation (`Scope.REQUEST`,
    `Scope.TRANSIENT`, `Scope.Operation`).
    An owner that other files create is followed there: it is short-lived when every place that creates it (tests left
    out) keeps it inside the function, in a local variable, in a call that is awaited, in a function of the project that
    uses it, or in a callback that runs at once. It counts as lasting when one place stores it in a module variable or a
    static field, gives it to an object that keeps it (`push`, `set`, `attach`), a listener, a worker or something that
    is started, or creates it only for what its constructor does. A subclass, a field of another class, a returned value
    and the method that makes it are asked the same. A function of the project is read, whatever its name says: what it
    stores, gives to a listener or uses in a loop without an end counts, and a step in it that nobody can tell does not
    while its result is awaited or used. A loop with a `break` or `return` has an end, unless only a stop flag or signal
    leads to it, and so has a `for await` over what a plainly named function gives. A subscription that the same
    function ends does not make the owner last. A callback whose result a method such as `singleton`, `memoize` or
    `share` hands out makes a lasting owner. A result that holds only plain data by its type does not keep the owner.
    Where the program does not show who creates it, it is reported.
    This form is report-only: on public projects that nobody had read before, about a third of its findings were
    wrong, most often because the owner does not live as long as the rule thinks.
    A public field, a `static` field, a `WeakMap` and a plain object are not read. Allowed:
    `users.set(id, attempt); try { return await attempt; } catch (error) { users.delete(id); throw error; }`
- `nitpicker/no-add-only-collection`: a long-lived collection must not only grow. For a `Map`, `Set` or array held
  in a class field of a long-lived class (one with a close, dispose, stop or shutdown function, a decorator, or a
  name ending in `Service`, `Manager`, `Registry`, `Store`, `Cache`, `Client`, `Server`, `Gateway` or `Repository`)
  or in the closure variable of a factory function that has such a close function, that a method or returned function adds to (`set`,
  `add`, `push`, `unshift`, `[key] =`) with a non-literal key outside the constructor, it reports the collection when
  nothing in the scope removes from it (`delete`, `clear`, `splice`, `shift`, `pop`, `length = 0`, a reassignment),
  reads its `size` or `length` (a bound), or hands it to a call. Registries are skipped: adds in the constructor, in
  `init*`, `register*`, `define*`, `setup*`, `configure*`, `install*` or `on*Init` functions, or with a literal key,
  and a `WeakMap` or `WeakSet`. So are collections whose written key type (`Map<Key, ...>`, `Set<Key>`,
  `Record<Key, ...>`) allows only a few keys: a union of literals, an enum, `boolean`, `keyof` an object type without
  an index signature, the elements of an `as const` list, the values of an `as const` object that holds only
  literals (`(typeof Plan)[keyof typeof Plan]`), a field of a type (`Event['kind']`) or a template
  (`` `${Size}-${Color}` ``) made of these, or a name for one of these, also imported from another file of the
  project (not from a package). A constant with a written type has the keys and elements of that type. So are those
  with a class or function as key: `Function`, a constructor type, `typeof X` where `X` is a class or a function, or
  a type that no file of the project declares and that is named `Type`, `Constructor`, `Class`, `EntityTarget` or
  `EntityClass`. Static fields are not checked. Module-level
  bindings are not checked, also in files where the module state rule is off, because a module has no close
  function to compare with, and collections that `nitpicker/settle-pending-on-close` owns are skipped. An access
  through `const { m } = this` or `this['m']` counts like `this.m`. And callbacks passed to a call (`forEach`, `on`)
  are not factory closures. Allowed: delete the entry when its request, session or run ends, in `finally` or the close
  handler, bound it, or key a `WeakMap` by the object.
  { conn = undefined; } throw error; }`.
- `nitpicker/no-task-outliving-resource`: a resource must not be disposed while a task that uses it is
  still running. In the scope of a `using` or `await using` declaration, or of a `try` whose `finally`
  closes a variable (`close`, `dispose`, `destroy`, `release`, `disconnect` or `end`, optionally awaited),
  it reports a use of that resource inside a call detached with `void`, inside the callback of
  `setTimeout`, `setInterval`, `setImmediate`, `queueMicrotask` or `process.nextTick` (unless the callback
  settles a promise the same function awaits in the block), and inside an async call that is returned
  without `await` or stored in a variable nothing reads (an async function or arrow of the same file, or
  an async IIFE). `await` the task before the block ends, `return await` it, or open and close the
  resource inside the task. It needs no types and reads one function at a time, so these forms are not
  seen: a promise that only type information shows (`const p = client.fetch(db)` of an imported
  function); `try { return db.query(); } finally { await db.close(); }`, because without types a
  synchronous call that returns a value cannot be told from one that returns a promise; a `.then`,
  `.catch` or `.finally` chain on the task; a resource reached through an alias (`const alias = db`) or
  a destructured member; a `finally` that closes with `await db?.close()`, with a conditional
  (`if (db) { await db.close(); }`), through a helper or inside a nested statement, since only a
  top-level `x.close()` statement of the `finally` names the resource; and a task started in another
  function that receives the resource. `@typescript-eslint/no-floating-promises` already reports the
  bare call, and this rule covers what `void` hides from it. Production code only.
- `for...of` is the only loop, in all production code (not just `adapters/`). No `forEach`,
  `for(;;)`, `for...in`, `while`, or `do...while`. `domain/` is stricter and has no loops at all.
- `nitpicker/no-accumulating-spread`: an accumulator that grows is not spread into its own next
  value, in all production code (not in tests). It reports `...acc` in the callback passed straight
  to `reduce` or `reduceRight` when `acc` is the callback's first of exactly two parameters
  (`xs.reduce((acc, x) => ({ ...acc, [x.id]: x }), {})`, `xs.reduce((acc, x) => [...acc, x], [])`),
  and each write inside a loop that spreads a `let` accumulator, declared outside the loop, into an
  array or object literal (`out = [...out, x]`), reported at that spread. A `let` that is also
  written some other way (reset, `+=`, a destructuring or a closure that assigns it, a write
  outside the loop) is not reported. Each step copies everything collected so far, so the work is
  quadratic. An accumulator that cannot grow is not reported: an object literal
  whose other entries are all fixed keys (`({ ...acc, paid: acc.paid + x.v })`) and an array that is
  cut back at once with literal bounds (`[...acc, x].slice(-3)`, `.slice(0, 3)`). Allowed forms:
  build the result in one pass with `Object.fromEntries(xs.map((x) => [x.key, x.value]))`,
  `new Map(xs.map((x) => [x.key, x]))`, `Object.fromEntries(parts.flatMap((p) => Object.entries(p)))`
  (to merge objects), `Object.groupBy`, `flatMap`, `map` or `filter`; in `domain/` TypeScript writes
  the entries `as const` (`[x.key, x.value] as const`) so the result keeps its key and value types;
  outside `domain/`, a `const` array or object declared before a `for...of` loop that the loop
  pushes onto or sets keys of. `Object.groupBy` and `Map.groupBy` need `lib` `ES2024`, which
  TypeScript 5.7 and later accept. The message follows the file: in `domain/` it names only the
  one-pass forms. An exception fits only when the input stays small. In `domain/` the loop form is
  already reported by the loop ban and `functional/no-let`, so this rule does not report it a second
  time. It also reports a write inside a `forEach` or other iteration callback; a property spread into its
  own next value on every pass (`this.items = [...this.items, x]`); a reducer of the same file passed
  by name (`xs.reduce(addInvoice, none)`); and a function of the same file that returns its argument
  with one more entry and is fed its own result in a loop (`entries = add(entries, user)`). A
  property is left alone when it belongs to the element of the loop, when its key changes from pass
  to pass, when the loop writes it some other way as well, or when the write leaves the loop. Loops
  that all run over a short list (as `nitpicker/no-costly-collection-form` tells one), or to a
  literal bound of at most 100, are left alone. So are a helper or a named reducer that does not always add one entry, a global of
  `document` or `window`, a copy that runs once or only for one key (`if (name === 'x')`), and a
  variable the loop cuts back, empties or takes entries from, or whose earlier values something else
  keeps (a snapshot). Known limit: a helper or reducer in another file is not followed. A
  spread of the current element (`{ ...x, total }`), a spread inside a function nested in the
  reducer and a callback with one or three parameters are not reported either. A spread in `map`
  that adds a field (`items.map((item) => ({ ...item, done: true }))`) is the allowed immutable
  update and is not reported: copying one element per step is linear.
- `nitpicker/no-costly-collection-form`: a collection form with a cheaper equivalent, in all
  production code (not in tests). It reports an array declared with an array literal that gets
  `push`, `unshift` or `xs = [...xs, x]` and is searched with `includes`, `indexOf(x) === -1` (or
  another test against `-1` or `0`) or `some((y) => y === x)` inside a loop, a callback or a
  recursive function such as a visitor; an array also used by position (`xs[i]`, `splice`, `sort`,
  `pop`, `shift`, `at`, a positional `indexOf`) is left alone. Allowed form: a `Set` (`add`, `has`;
  `[...set]` keeps insertion order). It reports `find`, `findIndex`, `findLast`,
  `findLastIndex`, `some` or `filter` that runs once per item and only compares keys of the item,
  joined by `&&`, with values that are not literals (`handlers.find((h) => h.message === event.type)`,
  `users.find(({ id }) => id === order.userId)`). A key may go through `toLowerCase`, `toUpperCase`,
  `trim`, `toString`, `toISOString`, `getTime` or `valueOf`. The lodash forms of `find`, `findIndex`,
  `filter` and `some` count too, with a callback, an object with one key or `[key, value]`. "Once per
  item" means inside a loop or an iteration callback (`map`, `forEach`, `filter`, `reduce` and the
  like) that the list is declared outside of; a listener such as `on` or `subscribe` alone does not
  count. The searched list is one that stays the same: a
  variable or a property of one that nothing reassigns, writes, changes in place or passes to a call,
  also behind `?? []` or `|| []`, as `Object.values(x)` or `[...x.values()]`, or a private field that
  nothing fills while the loop runs (no `await`, no call of a method of the object or of a callback
  that was passed in). Allowed form: a `Map` built once before the loop (`Map.groupBy` when several
  items can match). It reports `includes(value)` or `indexOf(value)` on a list built by `map`,
  `filter`, `flatMap` or a spread, also inline (`before.map((old) => old.id).includes(user.id)`) or
  kept by `useMemo`, when `value` changes with the loop; a list that comes in as a parameter is not
  reported, since its size is not known. Allowed form: a `Set` of the items. It reports a list that
  starts empty, is searched by key and gets `push` of an object holding that key (use a `Map`), and a
  loop in a loop whose body is only an `if` without `else` that matches a key, or starts with
  `if (a.key !== b) continue;`. None of these is reported for a list written out in the file (also
  inside a constant object, in a private or `readonly` field, as `Object.values` of a constant
  object or an enum, mapped or filtered from such a list, or kept by `useMemo`), for a list that is
  short wherever it comes from (a constant of another file that nothing grows, a parameter that
  every caller in the file gives such a list or that is typed as a tuple, a member or a loop item of
  a constant table, the `decorators`, `elementTypes`, `parameters`, `params` and `typeParameters` of
  a syntax tree node, the ancestors a helper such as `chainOf(node, (each) => each.parent)` collects), when every loop
  around the search has a fixed number of turns (such a list, `slice(0, 3)`, `Array.from({ length: 3 })`,
  a literal loop bound), or when the search runs once because the code right after it returns,
  throws or breaks out of the loop that repeats it. A lookup, group or loop in a loop is also left
  alone when a `Map` built beforehand could answer differently or would not help: the loop writes the
  compared key of an item of the searched list (the found one, one from another walk of the list, or
  by `Object.assign`); a compared value is taken with `next()`, `pop()` or `shift()` from something
  declared outside the loop; a `while`, `do` or `for` loop waits and searches a property list for the
  same value again; a position (`findIndex`) is used in a loop that waits with it or with the list's
  owner; every compared pair is two flags (`ok`, `isX`, `hasX`); the value is a constant of the file
  (loop in a loop). A search whose position is compared with the index of a walk over the same list,
  for the walked item's key, finds repeats and is left alone. The same list under another name (a destructured property or
  a shallow copy) counts as changed when that name changes it, and a search in an `on...` handler
  runs per event, not per item. It reports a `Map`, a `Set`, `Map.groupBy`, `Object.groupBy` or `Object.fromEntries`
  that is built again for every item from a list that stays the same and is then only searched, in the loop itself or
  in a function of the file that the loop calls, also through other functions. Allowed form: build it once before the
  loop and pass it in. It is left alone when the list, its owner or something a filter reads may change between the
  items, when a loop waits for the list to change, for a list that is short, and when the table grows or is handed
  on. It also reports `sort(...)` or `toSorted(...)` followed by `[0]`, `.at(0)`,
  `.at(-1)`, `.pop()`, `.shift()` or a one-element destructuring (`const [first] = xs.toSorted(cmp)`); `xs.sort()` on a binding read
  again later, or on a property, keeps the sorted array and is left alone. Allowed form: one pass
  with `reduce`, or `Math.min`/`Math.max` for a few numbers. An exception fits only for a list that
  always stays a handful of items. The rule reads no types, so it behaves the same in the
  JavaScript preset; the `Set` form reads local arrays only, not class fields or exported arrays. The same rules run as `list-used-as-set`, `linear-lookup-in-loop` and ruff
  `FURB192` (Python), `pmd/ListUsedAsSet`, `pmd/LinearLookupInLoop` and `pmd/SortForExtreme` (Java)
  and `kotlin-source/` rules of the same names (Kotlin). Only this rule also reads `indexOf`
  and identity `some` as membership tests and listeners as repeated runs.
- `nitpicker/no-collected-stream-rows`: every item of a stream, async generator or cursor
  collected into one array, in all production code (not in tests). It reports `push` or `unshift` inside
  `for await (const x of source)`, where `source` is not provably an array (an array
  literal, an array method or `Array.from`, `Promise.all` and the like, or, with type information, a
  value typed as an array are left alone; a source of unknown type counts, since `for await` is how a stream is read), `xs` is an array literal declared before the loop, the loop never drains it
  (`splice`, `pop`, `shift`, `length = 0` or a reassignment; `xs = [...xs, x]` is
  `nitpicker/no-accumulating-spread`'s) and code after the loop reads it. Bytes
  that are joined after the loop (`Buffer.concat`, `join`, `new Blob`) and a loop that can `break`
  or `return` early (a first page) are left alone. Allowed form:
  flush a fixed-size batch inside the loop (`if (batch.length >= 500) await save(batch.splice(0))`)
  and the rest once after it. An exception fits only for a source that always stays small. The same
  form runs as `streamed-rows-collected` (Python) and `pmd/StreamedRowsCollected` (Java and Kotlin).
- `nitpicker/no-pattern-compiled-in-loop`: a glob compiled again on every pass of a loop or an
  iteration callback (`map`, `filter`, `some`, `forEach`, `reduce` and the like) although the pattern
  does not change inside it, in all production code (not in tests). It reports `path.matchesGlob`
  (also `path.posix` and `path.win32`, and `matchesGlob` imported from `node:path`), `minimatch(value,
pattern)`, `minimatch.match`, `minimatch.makeRe`, `minimatch.filter`, `new Minimatch(pattern)`,
  `picomatch(pattern)`, `picomatch.isMatch`, `picomatch.makeRe`, `micromatch(list, pattern)`,
  `micromatch.isMatch`, `micromatch.matcher` and the other `micromatch` list tests, each imported or
  required from its package, when every name the pattern reads is declared outside the loop or
  callback and not assigned inside it, and the pattern makes no call. None of these calls caches the
  compiled matcher, so `files.filter((file) => path.matchesGlob(file, `${dir}/**`))` compiles the same
  glob once per file. A pattern that reads the loop variable or a parameter of the callback (a new
  pattern per element) and a matcher compiled before the loop (`const isMatch = picomatch(pattern)`)
  are not reported. `new RegExp(pattern)` is not reported either: V8 keeps compiled regular
  expressions by source and flags, so a repeated `new RegExp` with the same text does not compile
  again. Allowed form: compile once before the loop (`picomatch(pattern)`, `new Minimatch(pattern)`,
  `micromatch.matcher(pattern)`), or test a cheap prefix or suffix first. The Java and Kotlin presets
  report the same mistake for `String.matches`, `replaceAll`, `replaceFirst` and `Pattern.matches`
  with a constant pattern (#2018).
- A package or module file is not looked up again for every item with the same inputs
  (`nitpicker/no-package-lookup-per-item`, production files). `createRequire(...)`, `require.resolve(...)`,
  `import.meta.resolve(...)` and `findPackageJSON(...)` read the disk and the package's manifest on every call;
  inside a loop, an iteration callback or a function of the same file called from one, with arguments that do
  not change from item to item, the answer is the same every time. Not reported: a function that stores the
  result in a variable declared outside it or reads a `Map` or `Set` first, a lookup that runs once per process,
  or one whose argument is the item. Look it up once (per process or per folder) and keep the result.
- `nitpicker/no-constant-lookup-in-loop`: the same lookup by a constant repeated on every pass of a
  loop or an iteration callback, in all production code (not in tests). It reports
  `document.getElementById`, `querySelector`, `querySelectorAll`, `getElementsByClassName`,
  `getElementsByTagName` and `getElementsByName` on the global `document` (also `window.document`)
  whose arguments are all constants, when the loop or callback leaves the page alone: no `await`, no
  call of a function of the project, no assignment or method call on anything but a value declared in
  the loop, a plain array, object, `Map` or `Set`, or `console`, `Math`, `JSON` and the like, and no
  DOM change (`append`, `remove`, `setAttribute`, `textContent =`, `innerHTML =` and the like) at all.
  It also reports `new URL(constant)` of which only parts are read (`origin`, `host`, `pathname`,
  `href`, `toString()` and the like), directly or through a `const`. A lookup by the loop variable, a
  URL that is changed or passed on, and a loop that may change the page are not reported. Allowed
  form: look the element up, or parse the URL, once before the loop or at module scope. `Intl`
  formatters with constant options are `nitpicker/reusable-object-per-call`'s.
- `nitpicker/no-subtree-search-per-ancestor`: a walk up a parent chain that searches every child or
  the whole subtree at each level, in all production code (not in tests). It reports a `for` loop
  whose update, or a `while` or `do` loop whose body, steps a name to its parent (`el =
el.parentElement`, `parentNode`, `parent`, `parentPath`, `getParent()`), when the body runs on that
  name a subtree search (`querySelector`, `querySelectorAll`, `getElementsByClassName`,
  `getElementsByTagName`, `descendants()`, `findAll`, `traverse`, `ts.forEachChild(at, ...)`) or goes
  over its children (`for...of`, a spread, `Array.from` or `find`, `some`, `filter`, `forEach` and the
  like on `children`, `childNodes` or `getChildren()`). One lookup then costs depth times width, and
  near the root the width is the whole document or file. A search behind an earlier test of the
  level (`if (el.tagName !== "SECTION") continue;`, `if (at.kind === "block")`), a loop that reads a
  `Map` by the level (`cache.get(el)`), a search on another value and a search in a function the loop
  only creates are not reported. Allowed forms: `el.closest(selector)` for elements, a test of the
  level's kind before the search, or an answer kept per level.
- `nitpicker/no-recursive-walk-per-visited-node`: work a tree walk repeats at every node, in all
  production code (not in tests). A function runs for every node when it recurses into a child of its
  first parameter (it calls itself with `node.left`, `node.children[0]`, an element of a `for...of`
  over the node or a callback parameter of a call on it, or passes itself to `forEach`,
  `forEachChild`, `visitEachChild`, `visitNodes`, `map`, `walk` or `traverse` on the node), when it is
  a node handler of an ESLint `create(context)` visitor or of the object given to `traverse`, `walk`,
  `simple`, `ancestor`, `full`, `fullAncestor` or `recursive`, or when it is a `visit`, `enter`,
  `exit`, `preVisit`, `postVisit`, `endVisit` or `leave` method (alone or followed by a capital
  letter, not a getter or setter) of a class that extends or implements a `*Visitor`, `*Scanner`,
  `*Walker`, `*BaseListener` or `*TreeListener`. The rule reports the call that passes the node (or
  `path.node`, also under `as` or `!`) to a function of the file that recurses into its children the
  same way (or through `this` to such a method of the same class), unless the function reads its
  node's parent (it acts only at the outermost node) or the function or the helper calls a `get` or
  `has` member with an argument (it keeps answers). It also reports a `while` or `for` loop that
  climbs from the node to the root (`at = at.parent`, `parentNode`, `parentElement`, `parentPath`,
  `getParent()`), tested only with the climbing name (`while (at)`, `at !== undefined`,
  `at !== null`, `at != null`), with no `break`, `return` or `throw` under its body. Neither is
  reported in a function that returns `false` or calls `skip()` (it does not descend), or when the
  helper's name is declared twice in the file. Every level then repeats the work of the levels below
  or above it, and the cost grows with the square of the depth: one long `a + b + c + ...` chain can
  take minutes. Allowed forms: act only at the outermost node, keep the answer per node, or pass what
  the walk already knows (the depth, the enclosing node) down to the children.
- `nitpicker/no-repeated-call`: the same call made twice where one result would do, in all
  production code (not in tests). It reports a call whose result is tested and then made again to
  use it: the last operand of the left side of `&&`, `||` or `??`, the test of `?:` or of an `if`,
  against the start of the right side, of a branch, or of the first statement of the `if` block
  (`lookup(key) !== undefined && lookup(key).enabled`, `resolve(node).isPresent() ?
resolve(node).get() : x`). The two calls must read the same tokens, take at least one argument,
  and their callee and arguments make no call, assignment or `await` of their own; nothing but
  member reads and calls on the first result runs between them. Calls named like cheap accessors
  (`get`, `has`, `at`, `indexOf`, `includes` and the like), calls named like actions (`next`,
  `read...`, `pop`, `shift`, `push`, `set...`, `create...`, `save...`, `send...`, `random`, `now`
  and the like) and global helpers other than `JSON` (`Number`, `Math.max`) are not reported. It
  also reports a function that calls itself twice with the same arguments on the same path through
  its body, using both results, when the arguments are not reassigned in it and it reads no `Map`
  by them (`height(node.left) + height(node.left)`, `typeOf(argument)` twice in one loop pass):
  each level doubles the work. Allowed form: keep the first result in a local, or remember the
  answers per argument.
- `nitpicker/no-work-before-early-exit`: a value worked out right before an early exit that leaves
  without it, in all production code (not in tests). It reports `const x = ...` followed directly by
  an `if` without `else` whose block ends in `return`, `throw`, `continue` or `break`, when neither the
  test nor the block reads `x`, `x` is read later, the test makes no call, assignment or `await`,
  and the initializer is in-memory work with no effect that does not throw on bad input:
  `Object.entries`, `Object.keys`, `Object.values`, `Object.fromEntries`,
  `Array.from`, `new Map` and `new Set`, a spread array, or `map`, `filter`, `flatMap`, `reduce`,
  `slice`, `split`, `join` and the like on such values with callbacks that are expressions of the
  same kind. An initializer with an `await` is reported only when the test reads nothing but
  parameters and `const` names, since other state may change while it waits. Calls of project
  functions, `sort` and other changes in place, clocks and ids, a test that reads `x`, an initializer
  that is a `?:`, `&&` or `||`, and an exit that calls a local function reading `x` are not reported. Inside a loop
  body or an iteration callback it also reports a type checker query (`checker.getTypeAtLocation`,
  `getSymbolAtLocation`, `getResolvedSignature`, `typeToString` and the like on a receiver named
  `checker` or `typeChecker`) made before such an exit whose test makes no call other than `is...`
  or `has...` guards on plain arguments (`if (!ts.isCallExpression(node)) continue;`): the query is paid for every
  element the guard throws away. Allowed form: declare the value below the exit; keep it above only
  when its error must be raised on the early path too.
- `nitpicker/no-read-all-before-pass`: every input read into memory before a single pass over
  them, in all production code (not in tests). It reports a `const` array filled with one file read
  per element, `await Promise.all(xs.map((x) => readFile(x)))`, `xs.map((x) =>
readFileSync(x))` or an empty array that the next statement fills in a `for...of` loop whose only
  statement is `list.push(readFile...)` (a read through `fs`, `node:fs/promises` or `fs-extra`,
  optionally awaited or inside `JSON.parse`), when the array is then used exactly once: as the
  source of one `for...of` loop or one `forEach` statement that does not read the array again and
  does not itself run more than once. Peak memory is then the sum of all inputs instead of the
  largest one. A literal list of inputs, an array that is returned, sorted, sized, indexed or passed
  on, and reads through a project function are not reported. Allowed forms: read and handle one input
  at a time, a bounded pool for parallel reads, or keep only what the pass needs from each input.
- `nitpicker/no-accumulating-group-spread`: a group of a `Map` or object copied into a new array on
  every step of a loop or iteration callback, in all production code (not in tests). It reports
  `m.set(k, [...(m.get(k) ?? []), v])` and `o[k] = [...(o[k] ?? []), v]` (also with `||` and with
  `...vs` after the spread) when the read and the write name the same target and the same key. A
  group of n items then costs n²/2 element copies. A loop over a literal list, a spread of a
  different list, a spread that is not the first element and a single write outside any loop are
  not reported. Allowed form: get the group once and push onto it, creating it with `[v]` when it is
  missing. `nitpicker/no-accumulating-spread` reports the same copy when the accumulator is a
  variable; this rule is separate because oxlint's native port of that rule does not see groups.
  One copy per group is not reported: a loop or `forEach` over a `Map` that writes each group
  under the `Map`'s own, never reassigned key.
- `nitpicker/no-loop-invariant-copy`: a full copy of a value that does not change in a loop, stored
  on every pass of it, in all production code (not in tests). It reports `[...shared]`,
  `shared.slice()`, `Array.from(shared)`, `{ ...shared }`, `new Map(shared)`, `new Set(shared)`,
  `structuredClone(shared)` and `Buffer.from(shared)` inside a loop body or an iteration callback
  when `shared` is a name or a `this` or member path declared outside the loop, neither assigned
  nor changed in place there (`push`, `set`, `sort` and the like), and the copy is stored: a property
  of an object literal, the value of a member assignment, the argument of `push`, `unshift`, `set`,
  `add` or of a constructor, or the result of the callback. Memory then grows with the number of
  passes times the size of the value. A property counts as stored only when its object literal is
  stored itself. A copy kept in a local, a copy of a literal, a value also handed to another call in
  the loop (which may change it, so each copy is a snapshot), a loop over a literal list and a copy
  with other elements next to the spread are not reported. Whether a
  consumer changes its copy later is not visible, so this is a broad rule. Allowed forms: share one
  read-only value, or copy once before the loop.
- `nitpicker/no-repeated-parse-per-item`: the same kind of text parsed again for every item of a
  list, in all production code (not in tests). It reports a call of a function of the same file
  inside a loop body or an iteration callback whose argument is a field of the item that items
  usually share (`message`, `rule`, `ruleId`, `tool`, `kind`, `type`, `code`, `category`), possibly through other such functions
  (`splitRoute(oneLine(finding.message))`), when every function in the chain is a pure parse of its
  argument: string methods, regular expressions, `split`, `slice` and `JSON.parse`, no assignment,
  `await`, `this` or `new`, and no state read but its parameters, its own locals and `const` names
  around it. At least one of them must parse (`split`, `replace`, `match`, `exec` or `JSON.parse`;
  a regular expression used only with `test` gives a boolean and does not count). Each item then
  runs the parse again and keeps its own copy of the result. Calls of imported functions, a loop that
  already reads a `Map` by the same field, a loop over a literal list and other fields are not
  reported. Allowed form:
  parse each distinct value once and share the result through a `Map` kept for the loop.
- `nitpicker/no-stat-per-listed-entry`: a directory listing followed by one file system call per
  entry to learn its kind, in all production code (not in tests). It reports `statSync`,
  `lstatSync`, `stat` or `lstat` (from `fs`, `node:fs`, `fs/promises` or `fs-extra`, optionally
  awaited) on the entry's own path (`join(dir, name)`, `` `${dir}/${name}` `` or `dir + name`), inside a `for...of` loop or a `filter`, `map`, `flatMap`,
  `forEach`, `some`, `every` or `find` callback over `readdirSync(dir)` or `await readdir(dir)`
  called without an options object (directly or through a `const`), when only `isDirectory()`,
  `isFile()` or `isSymbolicLink()` is read from the result. On a large tree the stat calls are most
  of the time of the walk. A stat whose `size` or `mtime` is read, a listing with options and a
  stat of another path (such as a file inside the entry) are not reported. Allowed form: `readdirSync(dir, { withFileTypes: true })`
  and the entry's own `isDirectory()` and `isFile()`.
- `nitpicker/no-pair-generator-per-cell`: a generator that builds a new array or object for every cell
  of a nested loop, in all production code (not in tests). It reports a `for...of` that destructures each
  item of a generator function declared in the same file and indexes an array with the parts, when the
  generator yields an array or object literal inside two or more nested loops. Not reported: a loop with
  `break` or `return`, a generator that yields existing values, or a consumer that does not index with
  the parts. Loop over the two lists directly, with plain nested `for...of` loops.
- `nitpicker/no-filtered-positional-pairing`: a list filtered before it is paired by position with a
  list that was not filtered the same way, in all production code (not in tests). It reports a
  `map`, `flatMap`, `forEach`, `some` or `every` callback whose index reads `other[i]`, a counted
  `for (let i = 0; i < list.length; i++)` loop that reads two lists at `[i]`, and `zip(a, b)`,
  when one side is the result of `filter` (directly, through a `const`, or followed by `map`,
  `slice`, `toSorted` or `toReversed`) and the other is not filtered with the same callback. After
  the first dropped entry the positions no longer line up. Not reported: a partner whose initializer
  reads the other list (built from it, so it lines up), a partner written at `[i]`, a partner
  declared inside the callback or loop or reached through its element, and a constant table (an
  `UPPER_CASE` name or an array literal). Allowed forms: pair first and filter the
  pairs, or keep a placeholder for the dropped entries. Also not reported: two lists paired after an
  earlier `if (a.length !== b.length)` that returns, throws, breaks or continues, inside an
  `if (a.length === b.length)` or a ternary or `&&` that asks the same, or after an `assert` or
  `strictEqual` of the two lengths, where every use of either list after it,
  or in another function, only reads it, and at most one of the lists is filtered.
  Also not reported: items paired with a filtered constant pool after an earlier exit that proves
  the pool is at least as long, when neither list changes afterwards.
  Nor a list computed from `filtered.map(...)` paired with `filtered`, or two sequences compared
  item by item after their lengths, or `[start, ...cuts]` paired with `cuts`.
  Also reported: a list that starts as `[]` and is filled by the only `push` of a loop over the other list
  (`for...of`, a counted loop from 0 or `forEach`), when a pass can end without adding an entry: a `continue` before the
  `push`, or a `push` in one branch when the other neither leaves nor records. Not reported: such a list when every
  pass adds an entry, ends the function, or records the entry it leaves out (in a list of errors or by turning a
  flag), and the pairing only runs when nothing was recorded; or when a check says that the filled list is not
  shorter than the other.
- `nitpicker/no-replacing-collection-merge`: maps of collections merged by replacing the collection
  of a key that an earlier source already filled, in all production code (not in tests). It reports
  `all.set(key, values)` where `[key, values]` are the entries of the inner loop (`for (const [key,
values] of part)` or `part.forEach((values, key) => ...)`) of a loop over several sources, and
  `Object.assign(all, part)` in a loop, when `all` is declared outside those loops as a `Map`,
  `ReadonlyMap` or `Record` whose value type is an array, `Set`, `Map` or `Record`. With one key in
  two sources, the values of the source merged last win, and with sources finishing in any order
  the result changes from run to run. A target filled from one source, a target declared inside
  the loop, an inner loop that also reads the target with `get` or `has` (the usual merge and
  first-wins forms), scalar values and a merge of an object literal are not reported. Allowed form: get the
  collection of the key and add to it, creating it when it is missing.
- `nitpicker/no-repeated-keyed-scan`: the same scan of a collection repeated for every element that
  shares its key, in all production code (not in tests). It reports `some`, `every`, `filter`,
  `find`, `findIndex` or `findLast` with a callback, inside a loop body or an iteration callback,
  on a collection read as `map.get(key)` (also with `?? []`, `?.` or through a `const`) when the
  `map` does not change in the loop, the key is a field or call of the current element (not the
  element itself, which is usually unique), and the callback reads nothing declared or changed in
  the loop. Elements with the same key then repeat the same scan: with 10,000
  elements of one key over a collection of 10,000 entries that is 100 million tests. A callback
  that reads the element, a key that does not read it, a loop over the map's own keys (`keys()`,
  `Object.keys`, a `Set`), a collection or map changed in the loop (`push`, `add`, `set` and the
  like) and a map built in the loop are not reported. Allowed form: work the answer out once per key, before the loop or kept in a `Map` by
  key.
- `nitpicker/no-wasted-collection-step`: a collection or promise step that copies for nothing or
  walks the data twice, in all production code (not in tests). It reports `filter(p)[0]` and
  `filter(p).at(0)` with a callback `p` (allowed form: `find(p)`; a selector string, as in jQuery,
  is left alone), `find(p)` with an inline callback used only as a test (`!== undefined`, `!= null`,
  `!`, `Boolean(...)`, an `if`, loop or ternary test; allowed form: `some(p)`), `map(f).flat()`
  (allowed form: `flatMap(f)`), a lone spread of an array that is already new (`[...xs.slice(1)]`,
  `[...Object.keys(o)]`, `[...await Promise.all(ps)]`; not `map` or `filter`, which iterator
  helpers share) or of an iterable into a call that copies it at once (`new Set([...xs])`,
  `Array.from([...xs])`, `Promise.all([...ps])`; a spread before `for...of` or `yield*` is a
  snapshot and stays), `{ ...(options || {}) }` and `?? {}` (spreading `undefined` adds nothing),
  `xs.length > 0 && xs.some(p)` and `xs.length === 0 || xs.every(p)` when `xs` calls nothing,
  `Promise.all([one])` (allowed form: `[await one]`) and `Promise.race([one])`, and an `await`
  inside the list given to `Promise.all`, `allSettled`, `any` or `race`. With type information,
  `@typescript-eslint/prefer-find` and `@typescript-eslint/prefer-includes` cover the typed forms.
  The same stream forms run as `pmd/RedundantStreamStep` (Java), the detekt rules
  `UseAnyOrNoneInsteadOfFind` and `UnnecessaryFilter` (Kotlin) and ruff `C4`, `PERF` and `RUF015`
  (Python).
- `nitpicker/no-full-list-for-early-answer` and `nitpicker/no-key-list-lookup` (type-aware, `strictNullChecks`,
  production source; report-only: their findings print as design notes and never fail the change; they run in the
  engine only, so without it they report nothing): code whose answer a shorter form gives without building a list.
  The first reports `filter(a)` before `some`, `every`, `find`, `at(-1)` or `pop()`, `map(f)` before `includes`,
  `some` or `every`, and a copied and reversed list before `find`; allowed forms: one `some`, `every` or `find` that
  asks both tests, and `findLast`. The second reports `Object.keys(o).includes(k)`, `[...map.keys()].includes(k)`,
  `[...set].includes(k)` and the same question asked with `some((x) => x === k)`, in a loop body or a callback that runs
  per element; allowed forms: `Object.hasOwn(o, k)`, `map.has(k)` and `set.has(k)`. Both read one table of equal forms,
  in which each pair names what must hold for the two forms to give the same answer, and they stay silent when one of
  those conditions cannot be seen in the file or its types:
  - the list is an array by its type, not a tuple or a list written out in the code, and has no holes where that matters;
  - the callbacks are written in the call or in the same file, write nothing and call only functions whose code is
    visible or known. A callback that would run fewer times cannot throw either (no `!`, no property of `list[0]`, also
    not through another name, a field or `field!: T`), and reads no getter;
  - the second callback does not read the index or the list, and is no type guard where `find` would lose the type;
  - the wanted value cannot be `NaN` or `undefined` where the forms differ on it, and a key is a string;
  - the object is plain data by its type: not a class, a list, a function, an error, `{}`, `process.env` or `any`;
  - a list is followed through names, fields, functions and list methods to where its elements and holes come from; a
    value put into a list from a field or from another file's function is taken at its type, and lists inside the lists of
    a list are not followed;
  - what only another file does is not seen: a missing element, a list with holes or a key hidden with
    `Object.defineProperty` that comes from there under a type that does not say so;
  - the project's `lib` has the method of the shorter form (`findLast` needs ES2023, `Object.hasOwn` ES2022).
- TypeScript and JavaScript have no map collector that fails on an `undefined` or `null` value (the Java
  `pmd/NullMapValue` rule for `Collectors.toMap`): `Object.fromEntries` and `Map` accept both, so no rule covers it.
- `nitpicker/no-raw-http-value`: HTTP text compared by exact case or split by hand, in all production
  code (not in tests). A value read by `headers.get('x')`, `req.header('x')`, `req.get('x')`,
  `req.headers['x']` or `req.headers.accept`, of a header whose value is case-insensitive
  (`Content-Type`, `Accept*`, `Content-Encoding`, `Transfer-Encoding`, `Connection`, `Upgrade`,
  `Cache-Control`, `Authorization`, `Host`, `Origin`, `Forwarded`, `X-Forwarded-Proto` and the like),
  directly or through a local that is never assigned again (also behind `trim()`, `?? ''` and
  `|| ''`), is reported when it meets a string literal with a letter in `===`, `==`, `!==`, `!=`,
  `startsWith`, `endsWith`, `includes`, `indexOf`, a `switch`, `in`, a regular expression without
  the `i` flag, or as the key of `Set.has`, `Map.get`, `Array.includes` or `table[value]`. Also
  reported: a structured header (`Accept*`, `Content-Type`, `Cache-Control`, `If-None-Match`,
  `If-Match`, `Cookie`, `Forwarded`, `Content-Disposition`) split by `split(',')` or `split(';')` or
  matched by a regular expression with a separator, `name.startsWith('__Host-')` or
  `'__Secure-'` on a cookie name, a file extension from `extname` or `split('.').pop()` used as the
  key of a table named `mime` or `contentType` without `toLowerCase()`, and a header name written
  with capitals (`req.headers['Content-Type']`) on the request's `headers` object, which Node
  lowercases. The allowed forms are `value.toLowerCase()` before the comparison, or a parser: the
  `content-type`, `negotiator`, `accepts` or `cookie` package, or the framework's own helper
  (`req.accepts`, `req.is`, `c.req.parseBody`). A header name read through `Headers.get`,
  `req.header` or `req.get` is case-insensitive and never reported, an HTTP method is case-sensitive
  and not part of the rule, and a parsed `URL` already lowercases its `protocol` and `hostname`, so those are reported only when compared with a literal that has capitals (`u.protocol === 'HTTPS:'` never matches). Types (`Headers`, `Request`, `URL`, `IncomingHttpHeaders`) are used when available, names such as `headers` and `req` otherwise. A library
  that is itself the parser takes an exception for this rule. The same forms run as
  `pmd/HttpValueCase` and `pmd/HandSplitHttpHeader` (Java), `kotlin-source/HttpValueCase` and
  `kotlin-source/HandSplitHttpHeader` (Kotlin), `http-value-case` and `hand-split-http-header`
  (Python) and `go-rules/http-value-case` and `go-rules/hand-split-http-header` (Go).
- `nitpicker/no-hardcoded-secret`: a secret string written into production code. It reports a string
  that looks like a secret (`shared/naming/secret-words.mts`, the same definition as every other
  preset: six characters or more with letters and digits, or three character classes; placeholders,
  paths, message keys, URLs and a value equal to the name are not secrets) given to a name ending in
  `password`, `passwd`, `pwd`, `passphrase`, `secret`, `token`, `credentials`, `apiKey`, `privateKey`,
  `accessKey`, `secretKey`, `authKey`, `signingKey`, `encryptionKey`, `hmacKey` or `jwtKey`: a variable,
  a class field, an object property, an assignment to a variable or member (`config["api_key"] = ...`), a
  parameter default, and the fallback of an environment read (`process.env.API_TOKEN ?? "..."`,
  `import.meta.env`, `Deno.env.get`). The literal may be built from parts (`"..." + suffix`), cast, trimmed
  or wrapped in `Buffer.from`, or sit in either branch of a conditional or in a `||`/`??` fallback. It also
  reports, anywhere, a string shaped like an AWS key, a GitHub or Slack token, a `sk_live_` or `sk-proj-` key,
  a private key header, a URL with `user:password@`, or a `Bearer`/`Basic`/`Token` value. Allowed form: read
  it from the environment or a secrets manager and inject it. Test code and the support folders (`test-support/`,
  `mocks/`, `__fixtures__/`, stories) are not production code, so neither secret rule runs there. An exception fits a
  public test key or a documented example. The same form runs as `hardcoded-secret` and `credential-shape` (Python and Go),
  `pmd/HardcodedSecret` and `pmd/CredentialLiteral` (Java) and the `HardcodedSecret` and `CredentialLiteral`
  source checks (Kotlin).
- `nitpicker/no-btoa-on-runtime-text`: `btoa(x)` (also `window.btoa`, `globalThis.btoa`, `self.btoa`) where `x` is not a constant,
  not built from `String.fromCharCode`/`String.fromCodePoint`, `encodeURIComponent` or `escape`, not a binary-named or
  byte-built value, and not inside a `try` with a `catch`. `btoa` accepts only Latin-1 and throws `InvalidCharacterError`
  for any character above U+00FF, so a password, name or JSON with non-ASCII text fails, often in a login path. Allowed
  forms: `new TextEncoder().encode(text)` with a bytes-to-base64 step, `Uint8Array.prototype.toBase64()`, or
  `Buffer.from(text, 'utf8').toString('base64')` in Node. Python, Java, Kotlin and Go take bytes in their base64 APIs, so
  the charset is explicit there and they need no counterpart.
- `nitpicker/no-non-latin1-header-value`: an HTTP header value set from a file path (`file.relative`, `filename`, `path.relative(...)`),
  a route, a user name, request `params`/`query`/`body` data or `JSON.stringify(...)` without encoding, through
  `res.setHeader`, `res.header`, `reply.header`, `headers.set`/`append`, `res.writeHead`, `new Headers({...})` or a `headers`
  object given to `fetch`, `Request`, `Response` or an HTTP client. Header values are byte strings, so `fetch`, `Headers` and
  Node's `setHeader` throw for a character above U+00FF and non-English text fails where ASCII test data passes. Allowed forms:
  `encodeURIComponent`, `encodeURI` or base64, decoded on the other side. Literals, numbers and values the type checker shows
  as numbers or string literal unions are skipped.
- `nitpicker/no-lossy-utf8-decode`: bytes decoded to text with silent replacement where the text is then parsed, compared or
  written back. It reports `new TextDecoder()` (no label or a UTF-8 label, no `fatal: true`, no streaming second argument) whose
  decoded text reaches `JSON.parse`, a hash `update`, a write call, or an equality test against a non-constant, directly or
  through one variable; and `readFile`/`readFileSync` with `'utf8'` (or `buffer.toString('utf8')` of a `readFile` buffer) whose
  text is written back to the same path, also through a call such as `transform(content)`. Invalid UTF-8 becomes U+FFFD, so
  the round trip silently loses bytes. Allowed forms: `new TextDecoder('utf-8', { fatal: true })`, which throws on malformed
  input, or keeping the bytes. Display-only decoding (logging, terminal output), reads written to another path, and
  `JSON.parse(readFileSync(path, 'utf8'))` of a config file are not reported.
- `nitpicker/no-string-length-as-byte-count`: `text.length` of a string (by type, or a string literal, template, annotated
  `string` variable or `JSON.stringify` result) compared with, added to, used as a `for` loop bound stepped by, or sliced with a
  value named in bytes (`MAX_KEY_BYTES`, `maxBytes`, `chunkByteSize`, `limitInBytes`). `.length` counts UTF-16 code units, so
  non-ASCII text passes the check and is cut or rejected later, or a chunk splits a multi-byte character. Allowed forms:
  `Buffer.byteLength(text, 'utf8')`, `new TextEncoder().encode(text).byteLength`, or slicing the encoded bytes. `Buffer` and
  `Uint8Array` lengths, `byteLength`, array lengths and limits not named in bytes are not reported. Go counts bytes in
  `len(string)`; the Python and Java forms are left for a parity review.
- `nitpicker/no-incomplete-escaping`: a `.replace`/`.replaceAll` chain that escapes or unescapes by hand and skips the escape
  character. Escape direction: a replacement that puts a backslash before a matched quote, backtick or brace
  (`'\\"'`, `'\\$&'`) where no earlier step of the chain, and no other `replace` in the same function, matches the backslash
  itself (`value.replace(/"/g, '\\"')` leaves `a\"b` ambiguous). Unescape direction: a chain that decodes sequences one kind at
  a time and handles `\\` in a separate step, so the order decides the result. Allowed forms: one regex covering the escape
  character and the specials with a callback (`value.replace(/[\\"]/g, (c) => '\\' + c)`), a single-pass unescape with a
  callback, or a library escaper (driver quoting functions, `JSON.stringify`, `JSON.parse`). A chain that starts from another
  call's result, a regex-escape helper whose class includes `\`, and callback replacements are not reported. Python
  `str.replace` and Java `String.replace` have the same chains and are left for a parity review.
- `nitpicker/no-hand-quoted-generated-code`: a template literal that writes JavaScript or TypeScript source (an `import ... from`,
  `export`, `require(`, `import(`, `const x =` or `.default(` statement) and places a runtime value directly between two `"` or two
  `'` characters in specifier or declaration position (after `from`, `import`, `require(`, `[`, `.default(` or `const x =`). A quote, backslash or newline in the value (a module specifier, export name or default read from a user's
  project) then produces invalid code or code that does something else. Allowed forms: `JSON.stringify(value)` in place of the
  quotes, an AST printer, a constant, a number, an UPPER_CASE constant, or a value passed through an escape or quote helper.
  Tagged templates, HTML attributes (`nonce="${nonce}"`) and error messages that only mention `import "${x}"` are not reported.
  Python f-strings that write Python or JSON have the same trap (`repr()` or `json.dumps()` are the allowed forms) and can
  follow when a Python repository shows it.
- `nitpicker/no-unstripped-remote-text`: in a file that runs in Node (it uses `process`, a `node:` module or a Node builtin, and no
  `document` or `window`), `console.*`, `process.stdout.write`, `process.stderr.write` or a bare `logger.*`/`log.*` (not `this.logger`) given text that came
  from a socket message (the first parameter of an `.on(event, callback)` on a `ws`, `socket`, `hot`, `channel` or `ipc`
  receiver, except `open`, `close`, `error` and similar) or from a network response (`await fetch(...)` then `.text()` or
  `.json()`, or `.data`/`.body` of an `axios`, `got`, `ky` or `needle` result), directly, through a template or a `+`, or through
  a variable. ANSI and other control sequences in that text can move the cursor, clear the screen, rewrite earlier lines or set the
  title. Allowed forms: `util.stripVTControlCharacters(text)`, `strip-ansi`, or printing `JSON.stringify(text)`. Printing a whole
  parsed object (`console.log(body)`) is not reported, because `util.inspect` escapes control characters. Child process output
  is not tracked.
- `nitpicker/no-unescaped-css-selector`: a selector given to `querySelector`, `querySelectorAll`, `closest`, `matches`,
  `webkitMatchesSelector`, `cy.get`, `cy.find` or `page.$`/`page.$$` that is a template literal or `+` concatenation with a variable
  or member right after `#`, `.` or an attribute `=` (`#${id}`, `[data-name="${name}"]`). Quotes, brackets, colons, dots or a
  leading digit make the selector throw a `SyntaxError` or match the wrong elements. A value wrapped in `.replace(...)` is
  reported as hand-rolled escaping. Allowed forms: `CSS.escape(value)`, numbers, constants, string literal unions (with
  types), and class names named `class`/`className` after a `.`.
- `nitpicker/no-unencoded-url-part`: a URL built in a template literal with a value that is not encoded. It reports a query value
  (`${api}/search?q=${query}`, `?redirect=${target}`, `?ref=${branch}`) whose name says free text (a query, search,
  branch, ref, tag, title, name, message, URL, path, redirect, callback or error value), a path segment of a URL
  (`https://host/branches/${branch}`) for a branch, ref, tag, title, file name, user name, label, query, token or e-mail value, a
  `?` appended to a callback, redirect, action or return URL that may already carry a query
  (`${callbackURL}?error=${message}`), `new URL(`${path}/x`, base)` with a path that may start with `//`, and a user name or
  password put into the credential slot of a `postgres://`, `mysql://`, `redis://`, `mongodb://` or `amqp://` URL. Numbers,
  ids, constants, URL parts (`url.pathname`), values in `encodeURIComponent`, `encodeURI`, `URLSearchParams` or `.toString()`,
  tagged templates, text with whitespace, a branch after `/blob/`, `/tree/`, `/heads/`, `/branch/`, `/archive/`,
  `/tar.gz/` and the like (which keep slashes), a `?` appended to a `...returnUrl` and files named `__mocks__` or `*.mock.*`
  are not reported. Allowed forms: `encodeURIComponent(value)`, `url.searchParams.set(name, value)` on a `new URL(base)`, and
  `key.split('/').map(encodeURIComponent).join('/')` for a key that keeps its slashes. Joins with `+`, doubled slashes and
  ids in paths are not checked.
- `nitpicker/no-dynamic-import-of-path`: a dynamic `import(...)` whose argument is a filesystem path. It reports a call of
  `path.resolve`, `path.join`, `path.normalize`, `path.relative`, `require.resolve`, `fileURLToPath`, `realpath` or
  `realpathSync` (or a name imported from `node:path`), `process.cwd()`, `__dirname`, `__filename` or
  `import.meta.dirname` joined into the argument, a constant that holds one of those, and a variable named `...Path`,
  `...File` or `...Dir` in a file that uses Node modules and never mentions `pathToFileURL`. On Windows `C:\repo\plugin.mjs`
  reads `c:` as a URL scheme and the import fails with `ERR_UNSUPPORTED_ESM_URL_SCHEME`, while it works on Linux and macOS.
  A string literal, a bare package name, `pathToFileURL(file).href`, `new URL(...)`, `import.meta.resolve(...)` and a
  parameter or property that is only named like a path, a template that starts with `file:` and files under `__test__` or
  `playground` are not reported. Allowed form: `await import(pathToFileURL(file).href)`.
- `nitpicker/no-unchecked-url-sink`: a runtime URL that becomes a link, a frame source or a navigation target without an
  `http(s)` scheme check. It reads `href` on `a`, `area` and components named `...Link` or `...Anchor`, `src` on `iframe`,
  `embed`, `object` and `frame`, `action` and `formAction` on `form`, `button` and `input`, `window.open(x)`,
  `location.assign(x)`, `location.replace(x)` and `location.href = x`, and reports a value that is a member (`model.serverUrl`,
  `record.url`) or a variable taken from one, or a destructured one, whose name ends in `url`, `uri`, `website`, `homepage`,
  `address`, `redirect` or `returnTo` (or is `src` or `source`). A `javascript:` or `data:` value then runs script in the
  origin when it is clicked or embedded; `react-dom/no-script-url` sees only a literal. Not reported: constants, text that
  starts with `http://`, `https://`, `/` (not `//`), `#`, `mailto:` or `tel:`, call results (`getSafeHttpUrl(x)`), props passed
  through a wrapper component (`props.href`), a member of an item of an array literal that is listed in the same file, files under
  `emails/`, and a value that an `if`, a conditional, a `&&`, or a `URL.parse` or `new URL`
  declaration in the same function checks with a protocol test, `sanitize...`, `isSafe...` or `canParse`. Allowed form: one
  helper that returns the URL only for `http:` and `https:` (and `mailto:` where wanted), used at every sink, with plain text as
  the fallback.
- `nitpicker/no-case-sensitive-path-compare`: file paths or URI authorities compared as plain strings. It reads `===`, `!==`,
  `==`, `!=`, `startsWith`, `endsWith` and `includes` with a path on both sides, where a path is a `path.resolve`, `path.join`,
  `path.normalize`, `path.dirname`, `process.cwd()`, `fileURLToPath` or `realpath` result, `__dirname`, `import.meta.dirname`, a
  `.fsPath`, or a name ending in `Dir`, `Directory`, `Root`, `Cwd`, `Folder`, `FilePath`, `Filename` or `path`, and at least one side
  is a property of another object (`msg.workspaceRoot !== receiverWorkspaceRoot`, `f.path === editor.document.uri.fsPath`). It
  also reads an authority on both sides (`uri.authority`, `remoteAuthority`), or a host name (`host`, `hostname`) next to one of
  them, because URL objects lowercase their host names. Windows and macOS
  file systems and host names ignore case, so the same file or host in another spelling counts as a different one: watches do
  not fire, editors are not found and messages from the same workspace are rejected. A side that is lowercased or passed through
  a helper named like `normalize...`, `canonical...`, `isEqual...` or `isSame...`, a comparison against a literal, two local
  values from the same API (`parentDir === currentDir`, `a.cwd === b.cwd`, `paths.root === paths.dir`), constants named in
  capitals, `rankDir`, `appsDir`, `libsDir` and `configDir`, and code that checks `process.platform` in the same function are not
  reported. Allowed forms: `path.relative(a, b) === ''`, one normalize-and-lowercase helper on win32 and darwin, a resource
  `isEqual` or `isEqualAuthority`, or `toLowerCase()` on both host names.
- `nitpicker/no-double-decode`: `decodeURIComponent(x)` or `decodeURI(x)` on a value the framework has already percent-decoded:
  a `URLSearchParams` read (`get`, `getAll`, also through `url.searchParams` and `useSearchParams()`), `router.query`, `req.query`,
  `ctx.query`, a page `searchParams` prop, Express and Fastify `req.params`, and Hono `c.req.query(name)` and `c.req.param(name)`, followed
  through local variables, destructuring, `String(...)`, `trim()` and `??`. A second decode turns a literal `%41` into `A` and throws
  `URIError` on a bare `%` ("Quota at 100%"). Values from `location.search`, `location.hash`, `request.url`, headers, cookies and
  Next.js route `params` (which can stay encoded) are not reported. Allowed form: use the value as it is, and decode only raw text.
- `nitpicker/no-directory-passing-existence-check`: a file read whose only guard is an existence check. `existsSync`, `access`,
  `accessSync`, `pathExists` and `pathExistsSync` are true for a directory, so the `readFile`, `readFileSync`, `createReadStream`,
  `open` or `readJson` that follows throws `EISDIR` when a folder has the expected name. It reports a read of the same path
  expression in the branch of `if (exists(p))`, in `exists(p) ? read(p) : ...` and `exists(p) && read(p)`, after
  `if (!exists(p)) { return; }` (or `continue`, `break`, `throw`) and after an awaited `access(p)` statement, and in the callback
  of `.filter((p) => existsSync(p)).map(...)`. Only paths that come from outside are checked: a parameter named like a file or
  path, a loop or callback variable, and a property of an `options`, `config`, `settings`, `params` or `args` object (a path built
  from `path.join`, a literal or a file name with an extension is left alone). A function that also calls `stat`, `statSync`,
  `isFile` or `isDirectory`, and a read inside a `try` with a `catch`, are not reported. Allowed forms:
  `statSync(p, { throwIfNoEntry: false })?.isFile()`, `(await stat(p)).isFile()`, or a read whose handler covers `ENOENT` and `EISDIR`.
- `nitpicker/no-unresolved-relative-url`: a URL that can be relative used where an absolute one is required. It reports a
  `Location` header (`res.headers.location`, `headers['location']`, `headers.get('location')`, also through a local variable or
  destructuring) passed to `new URL(location)` with one argument, to `fetch`, `got`, `axios`, `http.get`, `https.request` and the
  like, or to a recursive call of the enclosing function, `Response.redirect` and `NextResponse.redirect` with a literal or
  template that starts with `/` or a `pages.*` path (`${pages.error}?error=Configuration`), and `new URL(...)` with one argument
  that is a literal or template starting with `/`. A relative redirect then throws `Invalid URL` or goes to the wrong host. A
  function that tests for `https?:`, `isAbsolute`, `URL.canParse` or `URL.parse` is not reported. Allowed form:
  `new URL(location, requestUrl)` with the URL that was requested as the base.
- `nitpicker/no-slash-only-redirect-guard`: a redirect or callback target accepted as same-site because it starts with `/`. It
  reads a value named like a redirect target (`callbackUrl`, `redirectTo`, `returnTo`, `next`, `continue`, `target`, `destination`, ...)
  that passes `v.startsWith('/')`, `v[0] === '/'`, `v.charAt(0) === '/'` or a bare `^\/` regex and then is returned or given to
  `redirect`, `res.redirect`, `Response.redirect`, `router.push`, `router.replace` or `location.assign`, in a function that never
  rejects a second slash or a backslash, never compares an `origin`, never builds a `URL` and calls no `isSafe...`, `isValid...` or
  `sanitize...` helper. `//evil.example` and `/\evil.example` start with a slash and are another site to browsers and routers. It also
  reports `router.push(parsed.pathname + parsed.search + parsed.hash)` after a same-origin check on a `new URL(...)` when nothing
  rejects a `//` pathname. Allowed forms: resolve against a fixed origin and compare the origin back, then redirect to the resolved
  URL; an allow-list of exact paths; a `startsWith('//')` and backslash rejection; or a project validator.
- `nitpicker/no-case-mixed-header-merge`: request headers merged in a plain object where a caller key in another letter case is
  kept next to the default. It reads an object literal given as `headers` (to `fetch`, `Request`, axios, ky, got, undici, ofetch or any
  call) or assigned to a variable or property named `...headers`, that spreads a caller value named like `headers`,
  `options.headers`, `init.headers` or `extraHeaders` and also writes a known header name as a literal key (`Content-Type`,
  `Authorization`, `Accept`, `User-Agent`, `Cookie`, `X-Api-Key`, ...) in any case. Object keys are case-sensitive and header names
  are not, so a caller `content-type` is sent next to the default `Content-Type` (`fetch` joins them as `application/json, text/plain`)
  and the override never happens. A lowercase key next to `req.headers`, `request.headers` or `incoming.headers`
  (Node lowercases those keys) is not reported. A spread that goes through a call (a normalizer, `Object.fromEntries`, `new Headers(...)`) or
  resolves to a local object literal, and a `Headers` instance, are not reported. Allowed forms: `new Headers(init)` with `has` and
  `set`, or lowercasing every key before merging.
- `nitpicker/no-inconsistent-comparator`: a function given to `sort` or `toSorted` (inline, or a same-file function or
  `const` arrow passed by name) with two plain parameters, that never returns `0`: every returned value is a non-zero
  number literal (`a.x < b.x ? 1 : -1`, or `if (a.x < b.x) return -1; return 1;`), so equal items swap places with the
  input order and the engine decides the result. It also reports a branch that tests a missing value on both sides
  (`a.v == null || b.v == null`, `!a.v || !b.v`, or `a.v != null && b.v != null` with the other arm) and returns one
  value that does not depend on `a` or `b` (`direction`, `-1`), which treats a missing `a` and a missing `b` the same.
  The first condition of the comparator is also checked in both orders: one that reads the same with `a` and `b`
  swapped and returns a non-zero number (`a.v !== b.v && a.w !== b.w ? 1 : a.v - b.v`), and one that tests one side
  missing and returns the sign the difference after it gives for the other order (`!a.v && b.v ? 1 : a.v - b.v`).
  Allowed forms: `a - b`, `a.localeCompare(b)`, a comparator with a `return 0` or a result of another comparison, and
  null handling that checks `a` and `b` separately (`a.v == null ? 1 : b.v == null ? -1 : a.v - b.v`). The rule reads
  no types. A sort over items that are unique by construction (`[...new Set(ids)]`, `Object.keys(table)`, `Map.keys()`,
  `Array.from` of those, or `Object.entries` compared on `[0]` only) is not reported.
- `nitpicker/no-prototype-key-access`: two ways a plain object treats `__proto__`, `constructor` and `prototype` as
  ordinary keys. A merge loop (`for...in`, or `Object.keys` or `Object.entries` with `for...of` or `forEach`) that
  assigns `target[key] = ...` and also hands `target[key]` to a merge-named function (`merge`, `extend`, `assign`,
  `defaults`) or to the function it is in, so `__proto__` reaches `Object.prototype` (prototype pollution). It is not
  reported when the function mentions one of the three keys as a string, calls a helper with `proto`, `unsafe`,
  `dangerous`, `forbidden`, `blocked` or `isPlain` in its name, tests the key with `.has`, `.includes` or `.test`,
  checks `Object.hasOwn(target, key)` or `target.hasOwnProperty(key)` on the target itself, or when the target is
  `Object.create(null)`. And `key in table` where `table` is a constant object literal (no `__proto__: null`, no
  spread) and `key` is a `string`, `any` or `unknown` parameter or a member such as `req.query.name`, which also
  matches inherited members such as `constructor` and `toString`. Allowed forms: `Object.hasOwn(table, key)`, a `Map`,
  or an `Object.create(null)` table. A write back to a key of the same object the loop iterates
  (`for (const key of Object.keys(config)) config[key] = ...`) and an `in` check whose key is the parameter of a
  callback over a constant array are not reported. The rule reads no types.
- `nitpicker/no-lossy-json-stringify` (type-aware): `JSON.stringify(value)` without a replacer (a second argument that
  is not `null` or `undefined`) where the type of `value` holds a `bigint` (it throws `TypeError: Do not know how to
serialize a BigInt`) or a `Map`, `Set`, `WeakMap`, `WeakSet` or `RegExp` (each becomes `{}`, so different values
  give one string, such as a shared cache key or id). The type is read directly, in a union, an array or tuple
  element, an object property or an index signature, up to three levels deep. A type with a `toJSON` member (such as
  `Date`) is not entered, and `any`, `unknown` and type parameters are not reported. Allowed forms: a replacer
  function (`JSON.stringify(value, (_, v) => typeof v === 'bigint' ? `${v}n` : v)`), a `toJSON` method, or converting
  first (`String(id)`, `[...map]`, `Object.fromEntries(map)`, `regex.source`).
- `nitpicker/no-truncating-split-limit`: `text.split(separator, limit)` with any separator and a whole-number `limit` of 2 or more whose
  last part is read: destructured into exactly `limit` names (`const [user, password] = decoded.split(':', 2)`),
  indexed at `limit - 1` (`arg.split('=', 2)[1]`), or taken with `.pop()` or `.at(-1)`, directly or through a variable
  the result is stored in. JavaScript stops after `limit` parts and drops the rest of the text, unlike Java, Python
  and Go, which keep the remainder in the last part, so a password with a colon or a flag value with `=` is cut short.
  `split(sep, 1)[0]`, a destructuring with fewer names than the limit and a split without a limit are not reported (a
  split without a limit whose key and value are destructured is a separate rule), nor is a regular expression
  separator with a capture group. Allowed forms: split once at
  `indexOf(separator)` and `slice` both sides, or `const [head, ...rest] = text.split(separator)` and
  `rest.join(separator)`. The rule reads no types.
- `nitpicker/no-unguarded-json-parse`: `JSON.parse(text)` outside a `try` with a `catch` (and outside a promise chain
  that ends in `.catch`) when `text` is read from a source that can hold corrupt or foreign text: a file (`readFile`
  or `readFileSync`, directly, through `.toString()`, `String(...)`, `.trim()`, `await`, a `||` or `??` fallback, or a
  `const` variable), `localStorage.getItem` or `sessionStorage.getItem`, `response.text()` on a `res`, `resp` or
  `response` value, or the data of a message handler (`socket.on('message', (data) => ...)`,
  `addEventListener('message', (event) => event.data)`). A truncated write, a hand-edited file or a value from an
  older version throws a `SyntaxError` that takes down startup, a reducer or a migration. A `try` that has only
  `finally`, or a parse inside the `catch` block, does not count. Files of the project itself (a path that names
  `package`, `manifest`, `tsconfig`, a lock, a schema, a template, a fixture, translations or `import.meta`), standard
  input, and files under `scripts`, `bin`, `tools`, `.github`, `templates`, `examples`, `benchmarks`, `docker`,
  `playground`, `vendor`, test support folders, `*.min.js` and `*.config.*` are not checked. A path variable named
  `*JsonPath` and files named `migrations`, `generators` or `executors` count as project files.
  Allowed form: parse inside `try { ... } catch { ... }` that returns a failure result or a default and names the
  source, then validate the parsed value. An exception fits a function whose contract is to throw on bad input. The
  rule reads no types. It sits next to `nitpicker/no-handwritten-boundary-guard`: a schema check after an unguarded
  `JSON.parse` still crashes on malformed text.
  A parse also counts as handled when it runs in a callback that a wrapper only calls inside its
  `try`, or in a function of the file that is only called inside `try` blocks that do not rethrow.
- `nitpicker/no-time-only-unique-name`: a temp directory, file name or record id whose only varying part is the
  current time (`Date.now()`, `new Date()` and its `toISOString()`, `getTime()` and other calls, `performance.now()`,
  also through `String(...)`, `.toString(36)`, `.slice(...)`, `Math.floor(...)` and a `const` variable), so two calls
  in the same millisecond or minute share one name and one overwrites or deletes the other's files, or two records
  share an id. Reported for a `path.join` or `path.resolve` under `tmpdir()` (`join(tmpdir(), `pwa-${Date.now()}`)`)
  or a template with `tmpdir()` in it; for the first argument of `mkdir`, `writeFile`, `appendFile`,
  `createWriteStream`, `outputFile` and `ensureDir` (their sync forms too); for a property, assignment or variable
  named `id`, `_id`, `uid`, `key` or `name` (a `key` or `name` made from the date only, such as
  `toISOString().slice(0, 10)`, is a label and is not reported; a template, a concatenation, `String(Date.now())` or
  `Date.now().toString()`, not the bare number); and for a fallback (`message._id || String(Date.now())`, `id ??
Date.now()`). Not reported when anything else varies: a `randomUUID()`, `Math.random()`, `process.pid`, a counter, a
  parameter or any other variable in the name. Allowed forms: `fs.mkdtemp(path.join(os.tmpdir(), 'prefix-'))` for
  directories and `crypto.randomUUID()` for ids; a timestamp next to a unique part is fine. A name that is unique by
  design (one file per day) takes an exception. The rule reads no types.
- `nitpicker/no-dropped-delegate-result`: a method or function whose last statement calls a same-named
  method on another receiver and drops the result (`this.constructor.update(...)`, `this.delegate.update(...)`,
  `super.update(...)`, `Model.update(...)`, or `.call` and `.apply` of those), so callers get `undefined` instead of the
  query, promise or value. The enclosing name comes from a method, a named function expression, `X.prototype.update = function () {}`,
  an object method or a class property function; the statements before the call may only declare variables or build
  arguments. A bare `update()` and `this.update()` are recursion, not delegation, and are not reported. With types the
  call is not reported when the delegate returns `void`, `undefined`, `never` or `Promise<void>`; without types
  (plain JavaScript) it is. With types, a delegate declared in the default library or in a declaration file (`Array.push`,
  `Map.set`, `Set.add`, emitter, stream and socket `on`, `once`, `off`, `emit`, `write`, `end`, `close`) and a callee whose type
  is unresolved or `unknown` are not reported. Without types the names `push`, `pop`, `shift`, `unshift`, `splice`, `set`,
  `add`, `delete`, `clear`, `on`, `once`, `off`, `emit`, `addListener`, `removeListener`, `write`, `end`, `close` and
  `destroy` are not reported. A `super.x` or `this.constructor.x` delegate is always checked. An awaited call dropped in an async function is
  reported the same way. Allowed forms: `return this.delegate.update(...)`, a declared `void` return type,
  constructors, accessors, generators, and hooks whose callers ignore the result (`componentDidMount`, `componentDidUpdate`,
  `componentWillUnmount`, `ngOnInit`, `ngOnDestroy`, `ngOnChanges`, `onX` and `handleX`).
- `nitpicker/no-release-outside-finally`: a local assigned from `createQueryRunner()`, `getConnection()`, `await x.connect()`,
  `await x.acquire()`, `await x.lock()`, `checkout()`, `getReader()`, `startSession()` or `rollup()` and released by a later
  statement of the same block (`release`, `releaseLock`, `unlock`, `close`, `end`, `destroy`, `dispose`, `endSession`,
  `disconnect`) when an `await`, `yield`, `return`, `throw` or a call on that resource sits between the two, so a failure or an
  early return keeps a pooled connection, a lock or a bundle open. Allowed forms: `try { ... } finally { runner.release(); }`,
  `await using`, a release in a `catch` or `finally` of the same function, a resource that is returned, stored in a field or
  collection, or an unawaited `connect`/`acquire` call, a `try` whose `catch` neither rethrows nor returns, and an
  `await x.query(...).catch(() => {})` whose handler cannot throw.
- `nitpicker/no-unclosed-file-descriptor`: `fs.openSync` or a `FileHandle` from `fs/promises` `open` (or `fs.promises.open`)
  whose result is dropped as an expression statement, or is kept in a local of a function that never closes it
  (`closeSync(fd)`, `close(fd)`, `handle.close()`) and never hands it on. Passing the descriptor to `spawn` as `stdio`
  or to another `fs` call does not transfer ownership, so the parent still has to close it. A descriptor that is
  returned, stored in a field, passed to another function (`createReadStream(null, { fd })`, `register(fd)`), used by a
  `process.stdout.write` or `process.stderr.write` override that lives as long as the process, declared
  with `await using`, or kept in a module-level variable is not reported, and neither is a `FileHandle` whose stream
  owns it (`handle.createReadStream()`). Allowed forms: `writeFileSync(path, '')` to create or empty a file, and
  `try { ... } finally { closeSync(fd); }`.
- `nitpicker/no-pipe-dropping-errors`: a Node stream chained with `.pipe()` whose result is used (returned, assigned, awaited,
  or followed by an `on('finish' | 'end' | 'close' | 'error')` listener) or that pipes through a second stream, when the source or a
  middle stream has no `'error'` listener in the file and is not passed to `pipeline` or `finished`: `pipe` forwards no errors and
  destroys no other stream, so the export ends short, the awaiting promise never settles and descriptors stay open. The source
  must be recognizable as a Node stream without types: `createReadStream`, `createWriteStream`, zlib and crypto `create*`
  streams from `fs`, `zlib` or `crypto`, `new Transform()`, `new PassThrough()` and the other `stream` classes,
  `Readable.from` and `Readable.fromWeb`, a `.createReadStream()`, `.createWriteStream()` or `.stream()` call, or a local const
  initialized from one; a stream created in the middle of the chain (`input.pipe(createGzip()).pipe(res)`) counts as well.
  A lone `a.pipe(b);` statement is reported only when the file waits for `b` with a `'finish'`, `'end'` or `'close'` listener.
  RxJS and Effect `pipe` calls and `process.stdin` are not reported.
  Allowed forms: `pipeline(a, b, c)` from `node:stream/promises`, or `node:stream` with a callback, or an `'error'` listener on every
  stream before the last.
- `nitpicker/no-child-exit-event`: an `'exit'` listener (`on`, `once`, `addListener`) on a child process from `spawn`, `exec`,
  `execFile` or `fork` whose handler uses output the same function collects from `stdout` or `stderr` (a `'data'` listener or a
  `for await` loop that appends to a variable the handler reads), or defaults the exit code to zero (`code ?? 0`, `code || 0`).
  `'exit'` can fire before the streams are drained, so the last chunk is lost, and a child killed by a signal passes `null`, which
  the default turns into success. A handler that awaits or tests its `signal` argument, a child spawned with `stdio` set to
  `'inherit'` or `'ignore'`, a function that also listens for `'close'`, and a listener that only logs or cleans up are not reported. Allowed forms: `'close'` with `(code, signal)` treating a signal or missing code as failure,
  `events.once(child, 'close')`, or `promisify(execFile)`.
- `nitpicker/no-incomplete-cache-key`: a cache key that leaves out an input the cached value depends on, so
  calls that differ in it share one entry. Two forms. A TanStack Query call (`useQuery`, `useInfiniteQuery`,
  `queryOptions` and the like, in a file that imports `@tanstack/*-query` or `react-query`) whose inline `queryFn`
  reads a variable of the enclosing function (a prop, parameter or hook result) that the `queryKey` array does not
  mention, directly or through a variable the key reads; functions, `queryClient`, module-level values, imports,
  literals, tokens and credentials, callbacks only passed to `.then`, type names and services that are only called
  (`api.get(id)` on a `useApi()` result) are not inputs. A memo cache in one function: a `const` key built by a
  template with expressions, `+`, `[...].join()` or `JSON.stringify`, read with `cache.get(key)` or `cache.has(key)`
  and stored with `cache.set(key, value)` on the same receiver, where the value is computed from a parameter that
  the key never references (directly or through a local variable). Parameters named or typed as a logger, abort
  signal or context, tokens and credentials, parameters that are only called, and parameters only passed to
  logging are left out, and so is a module-level cache that the same file clears with `.clear()`.
  With `cache.get(namespace, key)` and `cache.set(namespace, key, value)` both arguments are the key. A value that is
  built from the entry that was read (`{ ...known, data }`) is an item that changes, not a cached result, and is not
  reported, unless a newly computed value stands beside the old part; `known ?? compute(data)` still is.
  Allowed form: every input of the computation is part of the key
  (`` `${base}:${variant}:${table ?? ''}` ``, `['preview', environmentId, slug]`).
- `nitpicker/no-listen-on-all-interfaces`: a local callback or companion server that calls `listen` without a host, which
  binds every network interface, so a sign-in code or a local API is reachable from the rest of the network. It judges
  `listen(port)`, `listen(port, callback)` and `listen({ port })` on a server made by `http`, `https`, `net` or `http2`
  `createServer`, `express()`, `connect()`, `polka()` or `new Koa()` from a module the file imports (directly or through a
  local variable or a `use`/`get`/`on` chain), and only when the file is a local helper: it imports `electron` or `vscode`,
  sits under a `cli`, `electron`, `desktop` or `extension` folder, or the server variable, the enclosing function, the
  file name, the request handler given to `createServer` or the `listen` callback mention oauth, sso, redirect,
  authorize, login, loopback or an auth code (other routes and strings in the function do not count). A host argument,
  a `host`, `hostname` or `path` property, a spread, a string path, and any call with a host or an unknown second argument
  pass, as does an ordinary server entry point, a port probe (`listen(0)`, or a server closed in the `listen`
  callback) and an options variable as first argument (`listen(options)`). Allowed form: `server.listen(port, '127.0.0.1', callback)` or
  `listen({ port, host: '127.0.0.1' })`; a service that must accept remote connections passes `'0.0.0.0'` explicitly.
- `nitpicker/no-unguarded-cyclic-recursion` (needs the type checker): a function that calls itself with a value read
  through a property that can lead back to an earlier node, and has no visited set or depth limit, so a cycle (an
  error `cause` chain, a dependency or import graph, a recursive type) overflows the stack or never
  finishes. The recursive call (also `this.name(...)`, and through a local variable, a `for...of` loop or a callback
  of `map`, `filter`, `some`, `every`, `find`, `forEach`, `flatMap`) must pass a value reached from its own parameter
  through `cause`, `causes`, `parents`, `references`, `dependencies`, `dependents`, `deps`, `importers`, `imports`,
  `edges`, `links`, `neighbors`, `supertypes`, `bases` or `baseTypes`, or, for a parameter of the TypeScript API
  `Type`, through `types`, `target`, `constraint`, `base`, `supertype` or `getTypeArguments`/`getBaseTypes`, with a typed argument that is assignable to the parameter. A function that mentions
  a `Set`, `WeakSet`, `Map` or `WeakMap`, or a name such as `seen`, `visited`, `depth`, `level`, `stack`, `limit`, `cache`
  or `memo`, is taken as guarded; untyped (`any`) parameters, single-pointer walks (`parent`, `next`, `prev`, `owner`,
  `ref`: a chain ends), tree children (`children`, `body`, `left`, `right`),
  and parameters typed as syntax tree nodes (`ts.Node`, ESTree nodes) are left alone. Allowed form: pass a `Set` of
  visited values down and return when the value is in it (`if (seen.has(error)) return [];`), or a depth limit.
- `nitpicker/no-operand-depth-recursion`: a function that calls itself on both operands of its parameter
  (`node.left` and `node.right`, or `lhs` and `rhs`; also `this.name(...)`) when its text names an operator, a binary
  or infix node or an operand (an expression walk, not a plain binary tree), and no parameter is named like a depth or
  limit (`depth`, `level`, `limit`, `remaining`, `budget`) or compared with a limit. The call stack then grows with the
  length of an operand chain, and generated code (thousands of `+` operands, a long `else if` ladder) overflows it.
  Allowed form: walk the left-leaning chain in a loop and recurse only into the right operand, use an explicit stack,
  or pass a depth and stop with an ordinary error past a limit.
- `nitpicker/no-unguarded-recursion-entry`: a function that enters the same recursion as a sibling but skips the
  sibling's re-entry guard. The sibling reads or writes a module-level or class-field `Set`, `Map`, `WeakSet` or
  `WeakMap` keyed by its own parameter (`add`, `has`, `set`, `get`, `delete`); the reported function does not touch
  that guard, does not call the guarded sibling itself, and calls a function of the same file that the guarded
  sibling also calls and that calls both of them back. A turn that comes in through the unguarded entry is never
  refused, so nested input redoes the whole recursion on every turn. Allowed form: check the same guard in every entry
  point, or route the entry point through the guarded one.
  A function whose only callers are the guarded function and itself is not another entry.
- `nitpicker/no-cache-after-guard-fallback`: a recursive function (directly, or through other functions of the file,
  also when passed as a callback) that returns early when a guard `has` its parameter or refuses to `add` it, and later
  `set`s the same parameter in another map. A deeper turn may have returned the fallback, so the stored answer may be
  partial and what the cache holds depends on which caller asked first. A function that names a partial or incomplete
  result (`partial`, `incomplete`, `provisional`, `truncated`, `cutShort`) is taken as handling it. Allowed form: do
  not store an answer a refused turn fed into, or store it marked as partial.
- `nitpicker/no-shrinking-worklist-join`: a worklist loop (`for...of` over an array it pushes to, or a `while` loop
  that `pop`s or `shift`s it) that pushes a successor when a join into the stored state of that successor reports a
  change (`join`, `merge`, `union`, `meet` or `widen` on `state.get(next)` or `state[next]`), while the transfer
  removes facts depending on the facts it holds: in the loop body or a function of the file it calls with the state, a
  copy of the state is cleared, or a key or value taken from the copy or the state is deleted (`delete`, `splice`, the
  `delete` operator). A join never takes back what an earlier pass sent along the same edge, so the stored input keeps
  an old, stronger fact. A fixed kill set (names that come from the node, as in liveness) only shrinks monotonically
  and is not reported. Allowed form: keep the last output per edge and recompute the input of a node from all of them,
  or make the transfer only add.
- `nitpicker/no-depth-only-worklist`: a worklist loop (also over `this.name`) that can append more than one item per
  iteration (a spread, more than one argument, two pushes, or a push inside an inner loop or callback), compares a
  depth (`depth`, `level`, `hops`, `distance`: a property, or a variable declared in the loop) with a limit, and has no
  set or mark anywhere in the loop (no `has`, `add`, `set` or `includes` on another collection, no
  `item.visited = true`). A depth limit bounds how long one path is, not how many paths there are, so shared children
  are expanded once per path. Children of a tree (`.children`, `.childNodes`, `getChildren()`, `forEachChild`, in the
  pushed value or in the `for...of` loop around the push) are not reported. Allowed form: keep a `Set` of the items
  already expanded and skip an item that is in it.
- `nitpicker/no-chunkwise-stream-text` (needs the type checker): stream data decoded or matched one chunk at a time,
  so text or a message split across two chunks breaks. Inside a `'data'` listener (`on`, `once`, `addListener`,
  `prependListener`) or a `for await` loop over a stream, where the chunk is typed `Buffer`, `Uint8Array` or `ArrayBuffer`
  (or untyped on a stream-like receiver such as `child.stdout`, a socket or a request, in a file that never mentions
  `encoding` or `setEncoding`), it reports `text += chunk` or `text = text + chunk` (also `chunk.toString()`,
  `String(chunk)` and
  `chunk.toString('utf8')`) into a variable declared outside the callback, `decoder.decode(chunk)` on a `TextDecoder`
  without `{ stream: true }`, and `includes`, `indexOf`, `startsWith`, `endsWith`, `match`, `search` or a regex `test` on
  the chunk or on a local variable holding its text. A search for one byte or one ASCII
  character (`chunk.includes(10)`, `text.indexOf('\n')`) cannot be split and is not reported. A stream with `setEncoding(...)` on the same receiver, string
  chunks (`Readable.from(...)`, `createReadStream(path, 'utf8')`), `hex` or `base64` conversions and an accumulated
  buffer are not reported. Allowed form: keep the chunks
  (`parts.push(chunk)`) and decode once (`Buffer.concat(parts).toString('utf8')`), pass `{ stream: true }`, or search an
  accumulated string.
- `nitpicker/no-dropped-log-arguments` (needs pino, bunyan or winston in `package.json`): a log call
  (`trace` to `fatal`) whose message is a string or a template without expressions and whose values
  are lost or left unfilled. pino and bunyan read the message as the first argument, or the second
  when the first is an object (an object literal, an `Error`, or a value the type checker shows as an
  object) and count `%s`, `%d`, `%i`, `%f`, `%j`, `%o`, `%O` (`%%` takes none). pino drops every
  value past the last placeholder (`log.info('loaded config', config)`, `log.info('loaded %s', a, b)`;
  a plain object is only merged when it comes first). pino and bunyan log a placeholder with no value
  as written (`log.info('loaded %s %s', a)`); bunyan appends extra values, so those pass. winston
  fills `%` placeholders only when the logger's format includes `format.splat()`, so values after a
  message with a placeholder are dropped without it; after a placeholder-free message an object is
  metadata and passes, while a string, number or any value after that object is dropped. Loggers are
  found by their factory in the same file (`pino()`, `require('pino')()`, `bunyan.createLogger`,
  `winston.createLogger`, `createLogger` imported from either, and `.child(...)` of those) and, with
  the type checker, by a type declared in pino, bunyan or winston (`pino.Logger`, a `Logger` from
  `winston`), including class fields. winston is reported only when the `createLogger` options are
  readable in the file and contain no `splat()` (a `format` or `transports` value that is imported,
  spread or built by another function counts as unknown); a typed winston logger from elsewhere is
  not. `console.*`, `util.format`, a message built from a variable or a template with expressions,
  and calls with a spread argument are not reported. Allowed forms: the values in the fields object
  (`log.info({ config }, 'loaded config')`), one argument per placeholder, `format.splat()` on the
  winston logger, or a metadata object. The same form runs as `pmd/LogFormatArguments` (Java),
  `kotlin-source/LogFormatArguments` (Kotlin) and ruff `PLE1205` and `PLE1206` (Python).
- `nitpicker/no-swapped-arguments` (needs the type checker; the JavaScript preset runs it on the same
  program, so a callee it cannot resolve is skipped): a call that passes a plain name (or `this.name`) equal
  to another parameter of the resolved callee, ignoring leading underscores and case, while that
  parameter's own slot gets a different name (`pipe_(pipe, docs, kwargs)` for `pipe_(docs, proc, kwargs)`:
  "`docs` is passed as `proc` and `pipe` as `docs`; did you swap them?"). The callee is resolved with the
  checker (functions, methods, constructors and the overload that matches), and only when its declaration is
  in the project, not in `node_modules`, a `.d.ts` or the standard library. One report per call. Not
  reported: arguments that are not plain names, a spread argument and
  everything after it, a rest or destructured parameter and the ones after it, parameters not given,
  single-letter names (`swap(a, b)`), names that differ only by a number or a letter suffix
  (`x1`/`x2`, `start_a`/`start_b`) and the pairs `left`/`right` and `lhs`/`rhs`
  stay quiet; `max` passed into `min` is reported, once per swapped pair. A pair is reported when the two
  arguments are exchanged (`clamp(value, max, min)`), or when a name moved to a later slot and the argument in
  its own slot is not named like any parameter (`pipe_(pipe, docs, kwargs)`) and the two parameters have
  different type annotations; a name that moved to an earlier slot, a recursive call (`walk(child, node)`), a
  moved constant (`OPTIONS`), a moved name between parameters with the same or no annotation and a question that the same function also asks the other way round (`holds(a, b) && holds(b, a)`, both as conditions) are not
  reported, and neither is a JSDoc function type. The allowed form is the arguments in the order of the parameters. The same
  check runs as `swapped-arguments` (Python), which without annotations looks at which parameter the function calls,
  and Error Prone `ArgumentSelectionDefectChecker` (Java), which does not make these exceptions.
- `nitpicker/no-interpolated-log-message` (needs pino, bunyan or winston in `package.json`): a log call
  (`trace` to `fatal`) whose message is a template literal with expressions or a `+` concatenation with a
  non-literal part. The message is the first argument, or the second when the first is an object (pino and
  bunyan). Every such message differs, so the value cannot be searched as a field, and the string is built
  even when the level is off. Allowed forms: pino and bunyan `log.info({ orderId }, 'loaded order')`, winston
  `logger.info('loaded order', { orderId })`. Loggers are found as in `nitpicker/no-dropped-log-arguments`;
  `console.*` stays with `nitpicker/no-production-console`. The same form runs as `pmd/LogStringConcatenation`
  (Java), `kotlin-source/LogStringConcatenation` (Kotlin) and ruff `G001` to `G004` (Python).
- `nitpicker/no-type-lookup-per-node`: in code that walks a syntax tree, a type-checker lookup
  (`getSymbolAtLocation`, `getTypeAtLocation`, `getTypeOfSymbolAtLocation`, or the typescript-eslint parser
  services of the same names) that runs for every visited node before a test that needs no types. Type lookups
  are lazy, so asking about every node type-checks most of the program. A walk is a lint listener on a broad
  selector (`Identifier`, `MemberExpression`, `CallExpression`, `Property` and the like), a function passed to or
  calling `forEachChild`/`visitEachChild` on itself, or a `for...of` loop. Two forms are reported: the lookup is
  followed by `if (test) return;` or `continue` whose test reads only the node, constants and collections from
  outside the walk (`const type = services.getTypeAtLocation(node.object); if (node.property.name !== 'then')
return;`), and a symbol lookup of the node's name whose answer is only checked with `has` or `get` on a
  collection built before the walk, with only node-kind tests before it (`if (symbol && wanted.has(symbol))`).
  A collection that the function holding the walk also writes to (`add`, `set`, `delete`, `clear`, `push`,
  or a new value) is not built before the walk, and a `continue` or `return` inside a loop or `switch` nested
  in the walk is not an early exit from it.
  The allowed form tests the kind and name first (`wantedNames.has(node.name.text)`) and looks up the symbol
  only for nodes that pass.
- `nitpicker/no-union-order-dependence` (needs the type checker): a result read from a TypeScript union or
  intersection in the order the checker lists its members: `type.types[0]`, `.at(0)`, `.at(-1)`, `.find(...)`,
  `.findLast(...)`, `const [first] = type.types` (also after `filter`, `map`, `flatMap` or `slice`),
  `new Map(...)` or `Object.fromEntries(...)` over `type.types.flatMap(...)`, and `===` between a
  `checker.typeToString(...)` result and text with `|`. TypeScript 6 lists union members in the order
  their types were created and TypeScript 7 sorts them, so the same source gives different results. Not
  reported: a pick used only as a presence test (`if`, `!`, `?:`, `Boolean(...)`, a comparison with
  `undefined`); a `find` whose test can match one member only: identity (`member === stringType`), `.value`
  equal to a literal, or a positive test of one flag a union holds once (`(member.flags & TypeFlags.Null) !== 0`
  for `Null`, `Undefined`, `Any`, `Unknown`, `Void`, `Never`, `String`, `Number`, `BigInt`, `ESSymbol`,
  `NonPrimitive`; a negated test is reported); and a function that compares the same union's `.types.length`
  with 1 using `===` or `!==`. Two `typeToString` results of one run are compared safely, since a union type
  prints the same way each time. The allowed form chooses by something the source decides
  (declaration file and position, a name) or compares types with `checker.isTypeAssignableTo` or by symbol.
- `nitpicker/no-secret-in-log`: a secret-named value passed to a `console` method, a logger call (`log`,
  `logger`, `winston`, `pino`, `req.log`, `this.logger` and the like), `process.stdout.write`,
  `process.stderr.write` or an `Error` constructor: as an argument, a member (not of a `tokenizer`), in a
  template, in a `+`, in a `||`/`??`/conditional branch, as an object property or key, inside `String(...)`,
  `JSON.stringify(...)` or `.toString()`, or an environment read of such a name. `hasToken`, `isSecret`, a
  `SCREAMING_CASE` constant, `token.length`, `typeof token`, a masking call and a property whose value is a
  status are fine. Allowed form: log that the secret is set, or a masked tail. The same form runs as
  `secret-in-log` (Python and Go), `pmd/SecretInLog` (Java) and the `SecretInLog` source check (Kotlin).
- `async`/`await` and `Promise.all`. No `.then()`, `.catch()` or `.finally()` chains, and no promise
  left without being awaited (`@typescript-eslint/no-floating-promises`). Deliberate
  fire-and-forget is written `void job();`, typescript-eslint's own form; `.then()` and `.catch()`
  do not count. In production code `void` passes only when nothing can leave the promise rejected
  (`nitpicker/no-unhandled-void-promise`, which reads types): `job` is an async function whose
  whole body is `try` statements with a `catch`, where no `catch` or `finally` throws or awaits
  outside a nested `try` with its own `catch`, and no `return` inside the `try` hands back a promise
  without `await` (that rejection would skip the `catch`). The function may be declared in the same
  file, imported, a method reached through a named property such as `this.send` or `client['send']`
  also behind `?.` (only literal keys count: `this[name]()` with a computed key is still reported),
  or written inline as `void (async () => { ... })()`.
  Node.js exits on an unhandled rejection by default, so `void report(id)` on a call that can reject,
  on a method known only through an interface, or on a promise variable is reported. A
  detached-work runner the project already has (a queue, a supervisor) that handles rejections in a
  way the rule cannot see is named under `conventions` as
  `"typescript.detachedWorkRunners": ["runDetached"]`; `void runDetached(...)` and
  `void tasks.runDetached(...)` then pass. The preset picked this form over typescript-eslint's
  `ignoreVoid: false`, which would leave no allowed fire-and-forget form at all, since `.catch()` is
  banned. `await Promise.allSettled(...)` with its result dropped hides every rejection, and
  `new Promise((resolve) => resolve(value))` wraps a value that `Promise.resolve(value)` or an
  async function returns directly.
- Shared read/modify/write operations across `await` are rejected
  (`nitpicker/require-atomic-updates`, which runs ESLint 10.9.1's `require-atomic-updates` with
  `allowProperties: false` and keeps only some of its reports) in production and test code,
  including the JavaScript dialect: `state.total += await load()`,
  `total = total + (await load())` on a binding that closures or other calls share,
  `state.items = [...state.items, await load()]`, a lazy initialization written as an operator
  (`cached ??= await load()`), and a value read into a local before the `await` and written back
  after it (`const current = total; const delta = await load(); total = current + delta`).
- A plain `=` is reported only when its value reads the location it writes before the `await`:
  directly, or through a local that holds such a read (followed through aliases, destructuring and
  compound updates of the local). ESLint's rule alone also reports a write whose value never read
  that location once anything of the same object was read before the `await`; nitpicker drops
  those, so the advised local-first forms pass:
  `const user = await verify(req.headers.token); req.user = user;`,
  `const { id } = order; const items = await load(id); order.items = items;` and the lazy
  initialization below.

  ```ts
  if (cached === undefined) {
    const value = await load();
    cached = value;
  }
  ```

- Await the new value into a local first, then read and write the shared state in one step with no
  `await` between them (`const delta = await load(); state.total += delta;`). A lock or a queue is
  not recognized: `mutex.runExclusive(async () => { state.total += await load(); })` and an update
  between `acquire()` and `release()` are still reported. A value that only one call can observe (a
  local, an object the function creates) passes, and so does `state.items.push(await load())`,
  which mutates in place. When the state is already serialized or confined to one task, a reviewed
  `exceptions` entry (`rule: "nitpicker/require-atomic-updates"`, `paths`, `reason`) is the route.
- The rule is a strict rule, so a violation on a line you touch is new even when the base has it.
  It is enabled explicitly in `eslint-lint` (`eslint.configs.recommended` and `strictTypeChecked`
  do not include ESLint's rule); Oxlint 1.88.0 has no native equivalent, so the existing JavaScript
  plugin bridge runs it, and the finding keeps the standard ESLint semantic identity. The message
  adds the failure mechanism and the allowed forms to ESLint's evidence. Other immutability rules
  can independently reject mutation; this rule specifically identifies stale reads across
  suspension. `allowProperties: true` would disable the property check and is deliberately not the
  preset default.
- Limits of the upstream analysis, measured and not assumed: it does not follow `this`
  (`this.total += await load()` passes; the preset bans classes outside `Error` subclasses, so this
  mostly concerns tests, object-literal methods and framework classes), a local alias of a shared
  object escapes detection (`const alias = state; alias.total += await load()`), and an update
  through a method call is not an assignment (`cache.set(key, (cache.get(key) ?? 0) + await load())`
  passes). Run over nitpicker's own sources and several open-source TypeScript and JavaScript
  packages, the rule reported nothing; that measures false positives only, and the classes above
  come from probes written for them.
- Parity with the other presets ([the matrix](../../spec/checks.md#updates-across-a-suspension)): a
  saved local is followed, `this` is not, and no lock or semaphore is recognized. The Python rule
  follows `self` and recognizes a proven shared lock and a one-slot semaphore; the Kotlin rule
  recognizes `Mutex.withLock` and a one-permit `Semaphore`.
- An `'error'` listener on every socket, file stream, child process and client the code creates
  (`nitpicker/require-error-listener`, production code). Node.js throws an `'error'` event that
  has no listener, so a dropped connection, a missing file or a failed spawn stops the whole
  process. The rule reports a value kept in a variable or an instance field (`this.client = ...`,
  `this.client ??= ...`, `#client`, `client = new ImapFlow(...)`) when it comes from
  `fs.createReadStream`/`createWriteStream`, `net`/`tls` `connect`, `createConnection` and
  `new Socket()`, `dgram.createSocket`, `http(s).request`/`get`, `http2.connect`,
  `child_process.spawn`/`fork`, the `zlib` stream factories, `worker_threads` `Worker`, node-redis
  `createClient`/`createCluster`, `pg` `Client`/`Pool`, `ws` `WebSocket` and `ImapFlow` (also
  behind a ternary, `??` or chained setters such as `.setTimeout(...)`), and the socket handed to a
  `net` or `tls` `createServer` callback or `'connection'` listener (an inline function or one
  declared in the file). In TypeScript files the type checker also catches `new` of a project class
  that extends one of those (`class Mailer extends ImapFlow`, `class Link extends net.Socket`);
  JavaScript files use the import table only. Allowed: `.on`/`.once`/`addListener`/
  `prependListener('error', ...)` on the variable anywhere in its scope, or on the field anywhere in
  the class (also after chained calls such as `.setTimeout(...)` or `.on('data', ...)`); passing it
  to `pipeline` or `finished` (`node:stream`, `node:stream/promises`), as the first argument of
  `events.once`/`events.on`, a `node:stream/consumers` reader, `Readable.from`/`Readable.toWeb` or
  NestJS `StreamableFile`; `readline.createInterface({ input })`; `for await` over it or
  `toArray()`/`forEach()`; a project function or constructor whose parameter gets an `'error'`
  listener, a `for await` or a `pipeline`/`finished`/`once` call, also through a parameter property
  (`constructor(private socket: Socket)`) or up to three helpers deep (read through the type
  checker, so imported helpers count; without type information any call to a function of the file,
  a relative import or a `this` method hands the value over); a Fastify `reply.send(stream)`; and a
  value that is returned, yielded, exported, assigned to another name or field, or destructured from
  `this`, which leaves the listener to its new owner. In-memory streams (`new PassThrough()`,
  `new Readable(...)`) and plain `EventEmitter`s emit `'error'` only when the code itself does, so
  they are not reported; neither are `ioredis` (it logs instead of throwing), `exec`/`execFile`
  (they attach their own listener) or servers (`http.createServer`, `net.createServer`,
  `WebSocketServer`), which fail at startup. `stream.pipe(dest)` does not count, since `pipe`
  forwards no errors, and neither does an object holding the value passed to a library
  (`new RedisStore({ client })`). Known limits: a static field, a parameter default and a
  constructor function outside a `class` are not read, and a variable assigned twice counts a
  listener on either value for both.
- A rejection path in every `new Promise` that waits on something that can fail
  (`nitpicker/require-promise-reject`, production code). When the executor settles through a
  listener (`on`, `once`, `addListener`, `prependListener`, `prependOnceListener`, `addEventListener`
  whose handler is `resolve` or calls it), a pipe into something that holds `resolve`
  (`body.pipe(concat(resolve))`) or a callback passed to a call (an inline function that calls
  `resolve`, `resolve` itself as in `server.listen(port, resolve)` or `task.then(resolve)`, or a call
  that receives it, as in `concat(resolve)`), it must take `reject` and use it: called, passed as a
  listener or callback, or stored (`{ resolve, reject }`). Otherwise the `'error'` event or the error a
  callback reports never settles the promise and the caller waits forever. An executor without
  `reject` passes when every such source already settles on failure: an `'error'` listener on the same
  receiver settles it (`image.addEventListener('error', () => resolve(false))`), or the callback reads
  its error argument (`fs.access(p, (err) => resolve(!err))`). The message names the first source that
  does not. Callbacks that never reach `resolve` (`JSON.parse(text, (key, value) => value)`) are not
  sources. Inside an executor that does take
  `reject`, a node-style callback that calls `resolve` must read its error argument (a first
  parameter named `err`, `error`, `e`, `ex`, `exc`, `exception` or `...Err`/`...Error`, with or without
  leading underscores, or typed as an `Error` in TypeScript
  files): `if (error) { reject(error); return; }`. With type information a callback that declares
  no parameters where the callee passes an error first (`readFile(p, () => resolve())`, reported as
  a missing error parameter), and
  `resolve` passed straight where the callee passes an error first (`server.close(resolve)`), are
  reported too. The forms that reject by themselves are the allowed alternative: `once` from
  `node:events`, `pipeline` and `finished` from `node:stream/promises`, and `util.promisify`.
  Timers (`setTimeout(resolve, ms)`, `setImmediate`, `process.nextTick`, `queueMicrotask`),
  the DOM observers (`IntersectionObserver`, `MutationObserver`, `ResizeObserver`,
  `PerformanceObserver`), `debounce`/`throttle`, in-place callbacks (`map`, `forEach`, `replace`), queues (`waiters.push(resolve)`, `add`, `set`),
  events that cannot fail (`'abort'`, `'exit'`, `'beforeExit'`, `'DOMContentLoaded'`,
  `'readystatechange'`, `'visibilitychange'`, `'load'` on `window`, `document`, `globalThis` or
  `self`, and `process` signals) and `.then`/`.catch`/`.finally` callbacks for the error check are not reported. An
  executor passed by name (`new Promise(executor)`) is not read. A design note, which does not fail
  the change, goes with it (`nitpicker/promise-wait-deadline`): an executor that takes `reject` but
  settles only from listeners on a network stream or socket (`Socket`, `TLSSocket`,
  `IncomingMessage`, `ClientRequest`, `WebSocket` and the HTTP/2 streams by type, or a receiver
  named `socket`, `sock`, `tlsSocket`, `ws`, `webSocket`, `websocket`, `conn`, `connection`, `req`,
  `request`, `res`, `response` or `upstream` without types) when the enclosing function has
  no deadline: no `'timeout'` literal and no identifier that contains `signal`, `timeout` or `deadline` (any
  case, so `setTimeout`, `AbortSignal` and `withTimeout` count) or is exactly `race`. A peer that stops sending keeps such a promise pending; a timer that
  rejects, `AbortSignal.timeout(ms)` or the socket's `setTimeout` bounds it. It stays a note because
  the noise is structural: the code cannot tell a peer that may stay silent for good (a long-lived
  subscription, a server push channel) from one that must answer, so no exception would make the
  finding right. The adapter (`REPORT_ONLY_RULES` in `languages/typescript/adapters/eslint/normalize.mjs`)
  records it as a design note for review.
  A `close` listener on a `node:child_process` child that also has an `error` listener is settled,
  since Node emits `close` after a failed spawn.
- Bounded fan-out (`nitpicker/unbounded-fan-out`): `Promise.all` and `allSettled` (`any` and `race` are not reported: bounding them changes what they return)
  (also through a `const P = Promise` alias) over `xs.map(...)`, `xs.flatMap(...)`,
  `Array.from(xs, ...)`, `Array.from({ length: xs.length }, ...)`, a `const` holding one of those,
  a spread of one, or an array filled by `push` inside a `for...of`, `for...in`, `for` or `forEach`
  over `xs`, where the callback makes a remote call (HTTP or RPC: `fetch`, `ofetch`, `axios`,
  `got`, `ky`, `superagent`, `needle`, `undici`, `node-fetch`, `cross-fetch`, `http(s).request`,
  `@nestjs/axios`, `graphql-request`, AWS SDK v3 `client.send`, OpenAI, Anthropic, Stripe, Octokit
  and Slack clients) or publishes to a broker (`kafkajs`, `amqplib`, `amqp-connection-manager`,
  `nats`, `@google-cloud/pubsub`, `bullmq`, `bull`, `mqtt`, `ioredis` and `redis` `publish`, Azure
  Service Bus, SQS, SNS, EventBridge and Kinesis). The HTTP module lists are shared with
  `require-http-timeout`. It follows aliases, `require`, `await import()`, `axios.create()`-style
  instances, `this.client` class fields and parameters typed with the library type, and a helper
  function or method of the same file or, in a TypeScript project, of another file (an import, a
  renamed export, the declared class of an injected field), up to three calls deep, reporting
  `load()` with the `fetch()` it reaches. A helper in another file that takes its turn from a
  limiter of its own (`limit(() => fetch(url))`, `acquire()`, `removeTokens()`, `runExclusive()`)
  passes. `pMap(xs, fn)` without a numeric `concurrency` runs unlimited too and is
  reported. `race` and `any` are reported like `all`: they settle on the first result, but every
  call has started by then. Database calls are not this rule's business: the per-item I/O rule
  reports them with the batching remedy. Allowed: the call wrapped in a limiter created outside the
  callback with an explicit bound (`pLimit(8)`, `p-queue` with `concurrency`, Bottleneck with
  `maxConcurrent`, `p-throttle` with `limit`, `async-sema`, `async-mutex` `Semaphore`, `limiter`),
  held in a local, a class field (`limit = pLimit(4)`, or `this.limit = pLimit(4)` in the
  constructor) or received as a parameter or parameter property; a limiter imported from a file of
  the project whose name ends in `limit`, `limiter`, `queue`, `sema`, `semaphore`, `throttle` or
  `mutex`; `sema.acquire()` in the callback; a literal or `const` array or object (also
  `as const`, `satisfies` and `!`) or its `Array.from` copy, the values of a TypeScript `enum`,
  `slice` or `splice` with an explicit size (`urls.slice(i, i + SIZE)`; a `size` read from `config`,
  `options`, `opts`, `params` or `settings` counts as one), a loop or `Array.from`
  that ends at `Math.min(LIMIT, urls.length)`, and a part of a list
  that a loop reads one after another (`for...of`, `for await`, `parts[index]` or `parts.shift()`)
  from a call that has `chunk`, `chunks`, `chunked`, `batch` or `batches` as a word of its name, or
  is called `splitEvery`, `cluster` or `inGroupsOf`, and that gets a size other than a `.length`
  (all parts at once are reported; a text, a boolean, a date or a name or parameter whose written type
  is one of these or a list is no size; `any`, `unknown` or an own name such as `Size` says nothing against it); a list that the filling loop awaits and empties when it reaches
  a size (`if (pending.length >= 8) { await Promise.all(pending); pending = []; }`), after a `continue`
  until it is full, or every few rounds of a counter (`if (i % 8 === 7)`); a tuple type without a rest element;
  an array or object literal, or an `enum`, exported by another file of the project; a list whose length
  is checked first (`if (parts.length > MAX) throw ...`, or `return`), unless `MAX` is a written number
  above 100 or the list is reassigned, or grown with `push`, `unshift` or `splice`, in the check's `else` branch
  or in a later statement before the call; the rows of a
  query with a written `take` or `limit` that is not itself a `count()` of the rows; `Object.keys`, `values` or `entries` of a parameter whose
  written type is an interface or object type without an index signature; and a value read from
  `config`, `configuration`, `configService` or `process.env`. A
  worker pool is bounded by its count: `Array.from({ length: workers }, ...)` and `for (let i = 0;
i < workers; i++)` pass, while a count taken from a collection (`xs.length`, `xs.size`) stays a
  fan-out over `xs`. A concurrency constant that no limiter uses, a limiter built inside the
  callback and `pLimit(Infinity)` bound nothing. The message names the collection, the call and the target, and
  the limiter, chunked and batch forms. Limits: a helper in another file is not followed without types or
  when only an interface is known, an array
  built with `reduce` or promises wrapped in `new Promise(...)` are not traced, an imported
  limiter is recognized by its name only, a client that arrives untyped through a parameter or an
  unlisted library is not recognized, and a collection that is small in practice but not by
  construction is reported; lift such a path with an `exceptions` entry for the rule.
- Bounded RxJS fan-out (`nitpicker/unbounded-reactive-fan-out`): the RxJS counterpart of
  `unbounded-fan-out`, for `rxjs` and `rxjs/operators` imports (named or `import * as rx`). It
  reports `mergeMap`, `flatMap` and `mergeAll` without a concurrency argument (unlimited by default;
  `Infinity` counts as none) inside a `.pipe(...)` whose source is a collection: `from(xs)`,
  `of(...xs)`, a `const` holding one, or an earlier `.pipe(...)` on one; `mergeAll()` right after a
  `map(...)` there counts as a `mergeMap`. With type information,
  `from(x)` counts only when `x` is an array, a tuple, a `Set`, a `Map` or another iterable, so
  `from(promise)` passes; without it, `x` must be an array literal, an array method call or a name.
  It also reports `forkJoin` and `merge` over `xs.map(...)` (also spread, a `const` holding one or
  an array filled by `push` in a loop), which subscribe to every element at once; `combineLatest`
  and `zip` need every source subscribed, so they are not reported. The projected work must make a remote or message call, recognized as in
  `unbounded-fan-out`, plus Angular's `HttpClient` (`@angular/common/http`, a parameter property, a
  field typed with it or set with `inject(HttpClient)`, which also counts for `unbounded-fan-out`)
  and `ajax` from `rxjs/ajax`; `from(fetch(...))` and `defer(() => fetch(...))`
  count. Allowed: a numeric concurrency argument (`mergeMap((id) => load(id), 8)`, a `const` or a
  parameter), `concatMap`, a `bufferCount`, `bufferTime`, `toArray`, `windowCount`, `reduce` or an
  operator that lets one value through (`first`, `last`, `single`, `count`, `min`, `max`, `every`,
  `isEmpty`, `find`, `findIndex`, `elementAt`) before the operator, a `take` or `takeLast` there whose count does not read a `length` or `size`, `merge(...calls, 4)`, a fixed collection, and a stream that is not a
  collection (events, `actions$`, route parameters), which this rule leaves alone. Limits: a
  standalone `pipe()` composition and a `mergeMap` nested inside the projection are not followed,
  and without type information any name passed to `from()` counts as a collection.
- Independent reads awaited one after another (`nitpicker/no-sequential-independent-reads`,
  report-only): two or more `const x = await <read>` statements next to each other in one block, where
  no later read uses an earlier result. A read is `fetch(url)` with no options or with an object
  literal that has no `body` and a `method` of `GET` or `HEAD`, or a read of TypeORM, Prisma, Drizzle,
  Kysely, Knex, Sequelize or MikroORM (`findMany`, `findUnique`, `count`, `find`, `findOne`,
  `select().from()`, ...) in a project that depends on one. A call to a project function counts as a
  read when that function (declared in the same file, or imported from a project file, also through
  `export { name } from` re-exports) does nothing but such reads: every call in it is a read, a call
  inside a read, a body read of a response (`json()`, `text()`, `blob()`, `arrayBuffer()`), an array
  method (`map`, `filter`, `find`, `some`, `every`, `reduce`, `flatMap`, `slice`, `at`, `includes`,
  `join`) a call on `console`, `logger`, `log`, `Math` or `JSON`, or `Object.keys`, `Object.values`,
  `Object.entries`, `Object.fromEntries`, `Array.isArray`, `Array.from` or `Array.of`; it awaits only
  reads, assigns only variables declared in its body (no property, no parameter, no `delete`) and throws
  nothing (a function that
  throws when a row is missing or not allowed is a check). Start them together with
  `Promise.all`. Not reported: a write, a guard (`if (!user) return`) or any other statement between
  them, blocks inside a loop (`nitpicker/no-io-in-loop`) or a transaction callback, a client named like
  a transaction (`tx`, `trx`, `manager`, `queryRunner`, a repository taken from a transaction scope), a
  locking read (`.for('update')`, `.lock()`), and a read whose model, chain or variable names an
  authorization or session check (one of the words `auth`, `authorization`, `authorize`, `permission`,
  `session`, `membership`, `role`, `access`, `owner`, `ownership`, `allowed`, `policy`, `credential`,
  `token`, `verify`, `guard` or `acl`), since its result may decide whether the next read runs.
- Waits placed before independent work (`nitpicker/no-early-wait-on-started-work`, report-only, a broad
  rule, needs type information): `const result = await task;` where `task` is a `Promise` held in a
  `const` of the same block initialized by a call or `new` (work started earlier), or a member such as
  `this.task` or `jobs.report` assigned a call or `new` earlier in the same block (with no statement
  between the assignment and the wait that calls a method of, assigns to or passes along its owner),
  and `result` is first
  read three or more statements later, while the statements in between do work, do not mention `task`
  and do not `return`, `throw`, `break` or `continue`. Work is a call other than a `get*`, `is*` or `has*`
  accessor, `join`, a logging call (`log`, `trace`, `debug`, `info`, `warn`, `error`) or a call on
  `console`, `logger`, `log`, `Math` or `JSON`. While the caller waits nothing else runs; move the wait to
  where the result is first used. Not reported: an `await` of a call (`await load()` starts the work
  itself), a thenable that is not a `Promise` (a query builder), a wait in a `try` block, a task whose
  name has a word of a synchronization point (`lock`, `mutex`, `barrier`, `ready`, `init`, `shutdown`,
  `flush`, `close`, `drain`, `limit`, `sleep`, `delay`, `wait`, `done`, `exit`, `end`, `finish`,
  `complete`, `settled`, `stop` and their past forms) and a wait whose value is never read. For a member,
  the statements in between must also not call a method of its owner, assign to it or pass it along
  (`this.reset()`, `send(this)`). Java has the same check as `pmd/EarlyWaitOnStartedWork`.
- Per-item I/O (`nitpicker/no-io-in-loop`): a database query or a remote request once per item of a
  loop (`for await` included) or an iteration callback (`map`, `forEach` of an array, a `Map` or a
  `Set`, `flatMap`, `filter`, `reduce`, `reduceRight`, `some`, `every`, `find`, `findIndex`,
  `findLast`, `findLastIndex`, the mapping function of `Array.from(items, fn)`, and a
  `sort`/`toSorted` comparator). Calls are recognized
  with the type checker first: a call whose receiver type or declaration comes from a database
  package (`pg`, `mysql2`, `mongodb`, `mongoose`, `redis`, `ioredis`, `typeorm`, `sequelize`,
  `knex`, `drizzle-orm`, `@prisma/client`, `better-sqlite3`, `@aws-sdk/client-dynamodb`,
  `@supabase/supabase-js` and similar, or a Prisma client generated into the project's own source) is a query, and one from `node:http`/`https`, `axios`, `got`, `undici`, `ky`,
  `superagent`, `@grpc/grpc-js`, `octokit` and the `@octokit` clients, `graphql-request` or another `@aws-sdk` client is a request, when it returns a
  promise or takes a callback (so `repository.create(...)`, which only builds an entity, is not
  one). A query builder of `knex`, `mongoose`, `kysely`, `objection`, `drizzle-orm` or Supabase counts only
  where the query runs: the call is awaited, `then`-ed, returned, pushed or passed to
  `Promise.all`, or is a terminal method (`exec`, `first`, `execute`, `getMany`, `getOne`), so
  adding `query.where(...)` filters in a loop or in a `reduce` is not reported, and neither is a helper
  that only returns the builder, or a callback whose queries are dropped or only counted. Calls that do
  not reach the server are no requests: the log of an Octokit client, `supabase.auth.getSession()`,
  `removeChannel(...)` and Drizzle's `getTableName(table)`. A function passed by name (`ids.map(loadUser)`, `ids.forEach(this.load)`,
  also with `.bind(...)`) to `map`, `flatMap` or `forEach` counts like a callback that calls it, unless
  it takes a whole chunk. Sequelize association getters
  (`order.getCustomer()`) count as queries. A call to a project function or method counts when its
  body does, through up to four helpers, and the message names the shortest path
  (`` `loadOrder()`, which calls `pool.query()` ``); overloads, members of an object literal,
  methods inherited from a base class and a method declared on a type (`type OrderStore = {
find(...) }`, judged by the classes and object literals that implement it outside test files) are
  followed. A helper's callback counts only when it runs during the call (iteration methods,
  `then`/`catch`/`finally`, `new Promise`, transaction and lock callbacks, retry wrappers); a
  handler registered with `on`, `setTimeout` or a router runs later and is not counted. Only where
  the type is unknown (`any`, an untyped module, JavaScript the checker does not see, a member
  declared without a body that nothing implements) are receiver names used, and only for a call
  written in the loop itself: `find*`/`save*`/`query*`-style methods (`get` itself, `getById`,
  `getAll`) on a receiver whose name ends in `repo`, `repository`, `dao`, `db`, `database`,
  `prisma`, `connection`, `knex`, `redis`, `sql`, `pg` or `mongo` (a query), `pool` (for `query`,
  `connect` and `execute`), `client` (a query when another word of the name is one of those or the
  method is SQL-style, otherwise a request), `http`, `axios`, `api` or `gateway` (a request).
  `find`, `filter`, `some`, `every` and `map` with a function argument search a collection and are
  never a query, and a project type named like a repository whose method does no I/O is not
  reported. A query is also reported inside `Promise.all(items.map(...))`, a `const` holding
  `items.map(...)` that is only passed to `Promise.all`, `allSettled`, `any` or `race`, or an array
  the loop only `push`es un-awaited calls into before passing it to one of them: running them
  concurrently still sends one query per item. Fetch or write them in one query (`findByIds`,
  `findAllById`, `createMany`, `insertMany`, `WHERE id IN (...)`); a Redis command is told to use
  `mget`/`mset`/`hmget` or a `pipeline()`. A request is reported in a sequential loop only: in
  `Promise.all` it is `nitpicker/unbounded-fan-out`'s, so no call is reported twice; use the API's
  batch endpoint, or bounded concurrency (`p-limit`, `p-map` with `{ concurrency }`, or
  `Promise.all` over fixed-size chunks). A call in a branch that always leaves the loop
  (`if (order.id === id) { return db.load(id); }`) runs at most once and is not reported. A call
  that takes a whole chunk of the items, itself or in an earlier step of its chain
  (`db('users').insert(part).onConflict('id').ignore()`), is the batch form and is not reported: it
  takes the element of a loop over chunks (a value named `chunks` or `batches`, the result of a
  helper named like `chunk(rows, 500)` or `_.chunk`, also when a variable of any name that is never
  assigned again holds it, or a typed array of arrays), or a slice that moves along the list, as in
  `repo.findByIds(ids.slice(i, i + 100))`, written in the call or held by a variable of the loop. A value
  the loop makes from the whole chunk (`const values = part.map(...)`, or in one step
  `const values = rows.slice(i, i + 500).map(...)`) counts as the chunk, and so does a page of
  `for await (const page of octokit.paginate.iterator(...))`. A part may also be picked from its
  list: `parts[i]` in a `for` loop that counts from 0 to `parts.length`, `[index, part]` over
  `parts.entries()`, `parts.shift()` or `parts.pop()` in a loop whose test reads `parts.length`, and
  the parameter of a `_.map` or `_.forEach` callback over the parts. Two lists made from a part count
  as the part: a list declared empty in the pass that an inner `for...of` or `forEach` over the part
  pushes values of its items onto, and the awaited result of a call that takes the part, such as the
  rows of one query that the next query takes all of. The items
  of one chunk, `part[0]`, `part.length`, `batch.id`, a chunk that is one piece of a text
  (`chunkText(text)` that returns strings), a slice of one item and a slice of the text of one item
  (`id.slice(0, 8)`) are items, so a query for each of them is reported. A walk over numbered pages
  is not reported: the loop raises the page number by one, the query uses it in `skip`, `offset`, `page` or `range(...)`,
  and the length of the result ends the loop. A page number compared with a count that does not change
  in the loop (`page < pages`, where `pages` may be `Math.ceil(total / size)`) may end it instead,
  when the offset is the page number times the page size and the number is used nowhere else in the
  call. The offset may also rise by the length of the page or by the page size (`offset += list.length`),
  and a write that takes the whole page is then not reported. The same goes for pages that start after the last row of
  the page before (`.gt('id', last).limit(500)` with `last = rows[rows.length - 1].id`). A query that
  takes one row of the page, or an item that the page number picks from a list
  (`const row = rows[page]`), is reported. A worker loop such as `while (!signal.aborted) { await claimNext(db); }` is not reported
  either: it ends on an abort signal or a stop flag only, in its test or, in a `while (true)` or
  `for (;;)` loop, in a statement of the body such as `if (signal.aborted) return;`,
  and the call takes the same input on every pass, or the task that such a call returned
  (`const task = await claimNext(db)`), or a field of that task, converted or not (`String(task.id)`,
  `task.id.toString()`). An item taken from a list in memory (`ids.pop()`) is reported.
  Broker publishes and job enqueues (`kafkajs`,
  `amqplib`, SQS `SendMessage`, SNS `Publish`, `@google-cloud/pubsub`, `nats`, BullMQ `queue.add`)
  are not reported: one publish per item is the protocol. Paging, cursor and polling loops are not
  reported: the loop condition reads a variable the body assigns from the call's result, and the
  call's inputs either stay the same (polling) or carry state across iterations through a variable
  assigned from another variable, as in
  `do { page = await repo.findPage(cursor); cursor = page.next; } while (cursor)`. The cursor may
  sit in an object that the loop tests and fills from the result (`while (walk.hasNextPage)` with
  `walk.endCursor` as input). A `while (true)`
  or `for (;;)` loop is a paging loop when a call input is assigned from another variable in it, a
  call in the loop condition is polling, and a variable stepped by more than one
  (`offset += 100`, in the body or the `for` update) and used by the call is an offset. Stepping an
  index with `i += 1`, `i++` or `i = i + 1` is not state, so a lookup per item that stops early is
  still reported. Retries (a `try` directly in the loop body that returns or breaks on success,
  with a `catch` that lets the loop go on) are not reported, nor is one that reads a returned error:
  `for (let attempt = 0; attempt < 3; attempt++)` with `if (!error) return data;`, where the counter
  stays out of the call and no loop is around it. Neither are file system calls
  (`node:fs`, `node:fs/promises`): one read or write per file has no batch form. One chain
  (`db.select().from(t).where(...)`) is reported once. The JavaScript preset runs the same rule: JS
  that the type checker covers (`allowJs` with `checkJs`, or JSDoc types) is classified by type,
  and the rest by import and receiver name.
- `nitpicker/no-accumulator-concat`: an accumulator array is not copied with `concat` on every
  step, in all production code. It reports `acc.concat(x)` in the callback passed straight to
  `reduce` or `reduceRight` when `acc` is the callback's first parameter, and a loop or iteration
  callback that reassigns an array declared outside it from `acc.concat(x)`
  (`all = all.concat(item.tags)`). Each step copies everything collected so far, so the work is
  quadratic; the spread forms are `nitpicker/no-accumulating-spread`'s, so no step is reported
  twice. `concat` counts only on an array: with the type checker the accumulator's type must be an
  array or a tuple (a string's `concat` is not reported); without it, the variable or the `reduce`
  start value must be an array literal. In a `reduce` or `reduceRight` callback it also reports
  the other copies of the accumulator, or of a `const` alias of it: `Object.assign({}, acc, ...)`,
  `Array.from(acc)` and `acc.slice()`, `toSpliced`, `toSorted`, `toReversed` and `with`; the array
  copies follow the same array test, and `Object.assign(acc, item)`, which changes the accumulator
  in place, is not reported. In a loop or iteration callback it also reports a map or set copied to add one entry and put back
  (`seen = new Set(seen).add(id)`), a field of the class joined to itself
  (`this.items = this.items.concat(group)`), and bytes joined again for every chunk
  (`data = Buffer.concat([data, chunk])`, also in a `data` or `message` listener). These are left
  alone when something else keeps each copy; when the loop writes the target again (an assignment or
  a destructuring), cuts it back or takes entries from it, also in a method or function it calls;
  when reading stops at a few bytes (at most 4096) or at a length worked out from the target; and
  when the loop has at most 100 fixed turns. For a listener, any other write to the same variable or
  field after its first value counts. A `Buffer` imported from another package is not reported.
  Allowed forms: `flatMap`, `Object.fromEntries`, `Object.groupBy`, push
  into an array created before the loop, or change a fresh accumulator created for the `reduce` in
  place and return it.
- `nitpicker/no-array-spread-arguments`: a list of unknown length is not spread into `push`,
  `unshift` or `splice` of an array, or into `Math.max`, `Math.min`, `String.fromCharCode` or
  `String.fromCodePoint` (`target.push(...items)`, `Math.max(...sizes)`), in all production code.
  Each item becomes one argument, and V8 throws `RangeError: Maximum call stack size exceeded` once
  a list reaches about 125,000 items, which a large project's findings, files or lines do. Other
  calls are left alone, since their spread arguments are parameter lists (`path.join(...parts)`).
  With the type checker an array, typed array, `Set`, `Map` or `any` value is reported (a tuple or a
  string is not), and `push`, `unshift` and `splice` only on an array; without it, every spread
  argument of those calls is. An array or string literal (`Math.max(...[a, b])`, also as both
  branches of `? :`), a function's own rest parameter or `arguments` passed on, a call on `super`,
  and a local variable named `Math` or `String` are never reported. Allowed forms: a loop that pushes
  each item, `concat`, a comparison per item for a largest or smallest value, or an exception for
  a list that is always short.
- `nitpicker/no-lazy-relation-in-loop` (needs the type checker): `await item.relation` in a loop or
  iteration callback over the result of a TypeORM `find`, `findAndCount`, `findBy`,
  `findAndCountBy` (on a repository, or on an `EntityManager` with the entity first:
  `manager.find(Order, options)`) or query builder `getMany` in the same function, where `relation`
  is declared lazy (`@ManyToOne(() => Customer, { lazy: true })`, a relation property typed
  `Promise<T>`, or an `EntitySchema` relation with `lazy: true`, in TypeScript or JavaScript), is
  reported: each item runs one more query. An `EntitySchema` relation is matched by the schema's
  type argument or `name`, or by its relation name when the item's type is unknown. Fetch it in
  that query: name it in `relations` (`relations: { customer: true }` or `['customer']`) or join it
  with `leftJoinAndSelect('order.customer', 'customer')`. Only proven cases are reported: a
  collection of unknown origin (a parameter, a field), options that are not a literal, and a query
  builder that does not start from `createQueryBuilder` in the same chain are not, and neither is
  one item read outside a loop. A project function or method that receives the item, called in the
  loop (`await toDto(order)`) or passed by reference to an iteration method (`rows.map(toDto)`),
  and awaits the lazy relation of that parameter in its body is reported at the call, with the
  message naming the helper and the access it awaits. Prisma has no lazy loading, and Sequelize
  association getters are explicit calls that `nitpicker/no-io-in-loop` reports. An access in a
  branch that always leaves the loop runs at most once and is not reported.
- Cache writes inside a transaction (`nitpicker/no-cache-write-in-transaction`): a rollback undoes the
  database change but not a cache write made inside the transaction, so other requests and nodes
  keep reading a value or an eviction that never happened until it expires. Transactions are the
  callback (with a parameter) of Prisma's `$transaction`, TypeORM `dataSource.transaction(...)` and
  `manager.transaction(...)`, Kysely `db.transaction().execute(...)`, `transactional(...)` and
  similar openers, and the calls between `startTransaction()`/`beginTransaction()` and the next
  commit or rollback. Cache clients are `redis`/`ioredis`/`@redis/client`, `cache-manager`, `keyv`
  and `node-cache` values (imported, built with `new`, or held in a field named after redis, keyv or
  a cache) calling `set`, `setex`, `del`, `hset`, `expire`, `incr`, `reset`, `clear` and the other
  Redis write commands, and `delete` on a cache-named client. A `Map`, `WeakMap` or `Set` field or
  variable counts only for `map.set(...)` of a value that comes from an ORM write in the same
  callback (`const user = await tx.user.create(...); this.cache.set(user.id, user)`); a map filled
  from a read, or a `Set`/`Map` `delete`, is not reported. The allowed form is to write the cache
  after the transaction call returns (`await prisma.$transaction(...)`, then `redis.set(...)`) or
  from a TypeORM `afterTransactionCommit` subscriber; callbacks that do not run during the call
  (`setTimeout`, event handlers) are not inside the transaction. The message names that form.
- DataLoader batch functions (`nitpicker/no-dataloader-batch-mismatch`): a batch function must return
  one entry per requested key, in the order of the keys, with `null` or an `Error` for a key that has no
  row. The rule reads the function given to `new DataLoader(...)` from the `dataloader` package (an
  inline function, or a function or const declared in the file) and reports an empty array returned
  outside an `if` that tests the keys or a value derived from them (`[...new Set(keys)]`), rows of a query returned as they come (a `findMany`, `find`,
  `findByIds` result, directly, through a variable, or mapped without the keys), and
  a lookup asserted with `!` inside a `keys.map(...)` callback (`byId.get(key)!`, `rows.find(...)!`), or a `throw` (or a call to a local function that only throws) that runs when that lookup fails (`if (!row) { throw ... }`, `byId.get(key) ?? notFound(key)`).
  `keys.map((key) => byId.get(key) ?? null)`, a lookup in a map built from the keys (`new Map(keys.map((key) => [key, null]))`), a result that maps over the keys and a function that
  builds its result elsewhere (a helper call, a variable of unknown origin) are not reported. The
  message names the allowed form.
- Remote calls while a connection or lock is held (`nitpicker/no-remote-call-in-transaction` and
  `nitpicker/no-remote-call-under-lock`, needing the type checker for the full analysis): a remote
  call (HTTP, gRPC, a cloud SDK call that is not a store or a broker), direct or through project
  helpers (the message names the path), inside an open transaction is reported when the
  transaction also runs a query, which proves it holds a connection. Transactions are the callback
  of Prisma's interactive `$transaction` and of `transaction(...)`/`transactional(...)`, and the
  calls between a begin (`startTransaction()`, `beginTransaction()`, an awaited `transaction()`
  without a callback, or SQL `BEGIN`/`START TRANSACTION` text) and the next `commit`,
  `commitTransaction`, `rollback`, `rollbackTransaction` or SQL `COMMIT`/`ROLLBACK`, including
  callbacks that run there (`await Promise.all(items.map(() => axios.post(...)))`). With the type
  checker a begin must be declared by a database package (TypeORM `QueryRunner`, Sequelize, knex,
  `pg`), so an APM `apm.startTransaction('job')` is not one, a callback opener must be declared by
  a database package or by the project, and the proof is a query recognized in the transaction;
  without it, any receiver counts and a call on the callback's parameter also proves the
  connection. An end inside a branch (an `if`, a `catch`, a `switch` case, `?:`) ends the
  transaction only in that branch, so a guard clause with an early rollback leaves the calls after
  it in the transaction. A handler registered inside the transaction (`setTimeout`, `on`) runs
  later and is not judged. The connection stays held for the remote latency, so the pool runs dry
  under load: make the remote call before the transaction starts or after it commits, or, when its
  side effect must match the transaction's outcome, write an outbox row inside the transaction and
  send it from a worker. The lock rule reports a remote call, direct or through helpers, while a
  lock is held: the callback of `runExclusive`, async-lock `acquire(key, fn)`,
  `navigator.locks.request` and redlock `using`, or the calls between `await lock.acquire()` and
  the next `release()`/`unlock()`. With the type checker the lock is decided by its type: an
  async-mutex `Mutex`, a `Semaphore` constructed with one permit, async-lock, redlock and
  `navigator.locks` are locks, while a `Semaphore` with more permits bounds concurrency
  (`limiter.runExclusive(() => axios.get(url))` is the bounded form `nitpicker/no-io-in-loop` asks
  for) and is not reported; receiver names (`lock`, `mutex`, `semaphore`, `redlock`, or
  `runExclusive`) decide only when the type is unknown or declared by the project. A `release()`
  inside a branch ends the lock only in that branch. A fill-once block stays allowed: the call under
  an `if` that tests the state the block then sets (`if (!token) { token = await refresh(); }`, or
  `if (cache.has(key)) return;` before `cache.set(key, await download(key))`), or assigned with
  `??=`/`||=`, so callers wait for one request instead of each sending their own; a guard on any
  other state does not exempt the call, and inside a transaction it never does. Every waiter queues
  behind the remote latency: make the remote call before taking the lock or after releasing it and
  keep only the shared-state change under it. Broker publishes are `nitpicker/no-dual-write`'s.
- `nitpicker/no-ignored-cloud-batch-failure`: an AWS SDK v3 batch call whose response is discarded,
  left unread in a local, or read only for HTTP metadata is reported. A successful request can still
  lose some items: inspect the failure list or count, retry those items, or report their failure.
  It covers DynamoDB `BatchWriteItemCommand` and document-client `BatchWriteCommand`
  (`UnprocessedItems`), S3 `DeleteObjectsCommand` (`Errors`), SQS batch send, delete and visibility
  changes (`Failed`), Kinesis `PutRecordsCommand` (`FailedRecordCount` or `Records`), and Firehose
  `PutRecordBatchCommand` (`FailedPutCount` or `RequestResponses`). These are service contracts,
  independent of SDK retry counts. A request-level `catch`, including `.catch(...)`, does not read
  a successful response's partial failures.
  - Imports and constant aliases must identify both the SDK client and the command. Clients can also
    be parameters with an imported SDK type; document clients can be built with `from`.
  - Returned or forwarded responses, callbacks, unknown `.then` or `.finally` handlers, dynamic
    property reads, and non-metadata field reads stay silent. A success-count check can prove the
    operation complete without reading the failure list, so these reads are left to the caller.
  - Customized middleware, overwritten methods or prototypes, and clients or constructors passed
    to unknown code stay silent. This also preserves SDK waiters that verify deletion afterward.
    Imported client instances, fields of a class, SDK v2 and CommonJS bindings are not followed.
    Java and Rust SDK contracts and proofs are tracked in #7139.
- `nitpicker/no-nested-client-retry`: a retry around a client call that the client already retries is
  reported, since a service that is failing then gets the product of both counts.
  - The clients are `openai` (`OpenAI`, `AzureOpenAI`) and `@anthropic-ai/sdk`, which retry twice by
    default, and the AWS SDK v3 `*Client` classes, which make at least three attempts. The client must
    be built in the same file with its options written out. Any retry setting (`maxRetries`,
    `maxAttempts`, `retryMode`, `retryStrategy`), on the client, on the call or assigned later, keeps
    the rule silent.
  - The calls are `create`, `parse` and `generate` on a model client, and `send(new ...Command())` on an
    AWS client.
  - The outer retries are `p-retry`, `async-retry`, `exponential-backoff` `backOff`, and a `for`, `while`
    or `do` loop around a `try` that leaves on success while its `catch` goes on. A `for...of` loop, as
    over models or clients, never counts.
  - The rule follows the tests in the `catch`, `shouldRetry`, `retry` or `onFailedAttempt` for a rate
    limit (429) and for a 500, 502, 503, 504 and 529. A retry that repeats one of these and not other
    failures is reported. For AWS it is not when it also names a conflict or a resource that is missing or
    in use.
  - A retry that repeats every failure is reported only when an attempt does nothing but send the request
    and read the answer. That is never so for `parse`, and on AWS only for `Publish`, `SendMessage`,
    `SendEmail`, `InvokeModel` and `Converse`.
  - Not reported: a retry that leaves out rate limits and server errors, or decides with a test that this
    file does not show; one that runs any call between attempts besides logging, waiting and counting; one
    that covers a streamed answer or an uploaded file, which the client does not repeat; and one where the
    request, key, model or client can change between attempts.
  - Keep one layer: set `maxRetries` or `maxAttempts` on the client and drop the outer retry, or turn the
    client's own retries off where the outer one has to stay.
- `nitpicker/no-retry-without-idempotency`: a write with no idempotency contract, direct or through
  project helpers, inside a retry is reported, since a timeout after the server accepted the write
  makes the retry run it twice. Retries are `p-retry`, `async-retry`, `exponential-backoff`
  `backOff` (imported, required, or loaded with `import x = require(...)`), a cockatiel policy's
  `execute`, and the hand-written retry loop that `nitpicker/no-io-in-loop` exempts (a `try` in the
  loop that leaves on success with `return` or `break` while its `catch` goes on, including a
  `catch` that rethrows only on the last attempt); a retried function passed by name or as
  `this.send.bind(this)` is followed with the type checker. The supported writes are: a Stripe
  `create` without `{ idempotencyKey }` in its request options; a broker publish (`kafkajs`,
  `amqplib`, `@google-cloud/pubsub`, `nats` without a JetStream `msgID`, BullMQ `add` without
  `jobId`, SQS `SendMessage` or SNS `Publish` without `MessageDeduplicationId`); and SQL `INSERT`
  text without `ON CONFLICT`, `ON DUPLICATE KEY UPDATE`, `INSERT IGNORE` or
  `INSERT OR IGNORE`/`REPLACE` sent through a recognized database call. Options that are not a
  literal (a parameter of a wrapper, the result of an options-builder helper) count as a contract,
  an HTTP `POST` alone is not reported, and other writes are not judged. Give the write a stable
  idempotency key derived from the request, a provider deduplication id, an upsert, or retry only
  the read.
- `nitpicker/no-dual-write`: a function that writes to the database (`save`, `insert`, `update`,
  `upsert`, `delete`, `remove`, `destroy`, `create`, `persist`, DynamoDB `Put`/`Update`/`Delete`
  commands, SQL `INSERT`, `UPDATE`, `DELETE`, `MERGE` or `UPSERT` text; a cache write such as Redis
  `set` is not one, and neither is `createQueryBuilder`) at one call and publishes a broker message at another, each direct or through
  helpers, is reported at the publish. A helper call that does both counts for neither, so only the
  lowest function that does both is reported. A function is judged as a whole, not per branch: a
  write in one `if` branch and a publish in the other are reported too. Each function is judged on its own, and so is the
  module's top level, except a callback that runs during the call it is passed to (iteration
  methods, `then`/`catch`/`finally`, `new Promise`, transaction and lock callbacks, retry wrappers,
  `afterCommit`), which belongs to the function that passes it: a route handler or an event
  listener is its own unit, so two handlers registered by one function, one writing and one
  publishing, are not a dual write, and a handler that does both is. The outbox relay is not
  reported: a publish inside a loop over rows read from the database, or one that uses a single row
  read from the database, that uses the row, directly or through a helper
  (`await publish(row.id)`), followed by a write that uses the same row (marking it sent); the
  per-item I/O rule leaves that marking write alone too. A batch job that writes first and
  publishes after is still a dual write. A publish inside a Sequelize `transaction.afterCommit(...)`
  hook, or after an awaited transaction callback or a `commit` that every write is inside, gets its
  own message: it no longer publishes a rolled-back change, but a crash after the commit still
  loses the message. A publish inside a transaction that is still open and also holds a
  write through its client (`tx`, `manager`, a query runner) gets a message of its own too: a
  consumer that starts before the commit does not find the change, and after a rollback it acts on
  one that never happened. Write the message to an outbox table in the same transaction and let a relay
  publish it, or use change data capture or a database-backed queue.
- `nitpicker/no-query-per-parent`: a GraphQL field resolver that calls a database or remote function once per
  parent object, when the parent type is returned as a list somewhere in the schema, is reported: a list of N
  parents costs N queries and nothing in the code looks like a loop. The resolvers are a NestJS method with
  `@ResolveField` (`@nestjs/graphql`) or a type-graphql method with `@FieldResolver`, whose parent type is the
  class decorator `@Resolver(() => View)` (or the type of its `@Parent()` or `@Root()` parameter), and the field
  functions of a resolver map (`resolvers: { View: { owner: (view) => ... } }`, also with `resolve`) in a file
  that imports Apollo Server, Mercurius, graphql-yoga or graphql-tools; root fields (`Query`, `Mutation`,
  `Subscription`) are never reported. A parent counts as a list when `@Query(() => [View])`, `@Field(() => [View])`
  or the like names it, or an SDL string holds `: [View!]!`, in the program's files (the current file without
  the type checker); a type only ever returned alone is not reported. The call is classified like
  `nitpicker/no-io-in-loop`, through a project service too when the type checker runs. Allowed forms: a
  DataLoader (`loaders.owner.load(parent.ownerId)`, `loadMany`), a read from a request-scoped cache, data already on
  the parent. Prisma `findUnique` and `findUniqueOrThrow` (also the fluent `findUnique(...).relation()` form) are
  batched by Prisma within a tick, so they are not reported. Calls in a loop or iteration callback inside the resolver stay with `nitpicker/no-io-in-loop`.
- `nitpicker/no-lookup-per-element`: an RxJS `mergeMap`, `flatMap`, `concatMap`, `switchMap` or `exhaustMap` over
  `from(items)` (or `of(...items)`, also behind `map`, `filter`, `tap`) whose function reaches a database or remote
  call that reads the element is reported, with or without a concurrency limit: N elements make N queries or
  requests. The function may be an inline function, a function in the same file passed by name, or call helpers
  (a project service too when the type checker runs). Fetch the rows in one batched query before the pipeline
  (`findByIds`, `WHERE id IN (...)`, a batch endpoint) and join them to the elements in memory. A
  `bufferCount`, `toArray`, `take` or other grouping operator before the lookup, a fixed literal collection, a
  function that does not read the element, and a `mergeMap` without a limit over a remote client that
  `nitpicker/unbounded-reactive-fan-out` already reports are left alone.
- `nitpicker/no-stale-retry-after-conflict`: a retry after a TypeORM optimistic-lock conflict that saves a
  stale or unchanged entity is reported. The retry is a p-retry, async-retry, exponential-backoff or
  cockatiel call, or a hand-written `for`/`while` retry loop, that names `OptimisticLockVersionMismatchError`
  (in its arguments, in the cockatiel policy it runs, or in the loop), around `repository.save(entity)` or
  `manager.save(Order, entity)`. Two shapes: the saved entity, or the object spread into the saved literal,
  was loaded before the retried scope and nothing inside the scope reads the database or assigns it (every
  attempt writes the same stale values), and the entity was re-read inside the scope by a `find*` call but
  saved as it is, with no field assigned and no helper given it (the update is lost). TypeORM's `save` never
  throws the conflict error, so the fix is to re-read the row inside the retried scope, re-apply the change,
  `update` only the changed columns with the old version in the condition, and throw the conflict error when
  `affected` is 0. A retry that does not name
  the conflict error is not reported.
  Prisma, Sequelize and MikroORM have no equivalent in this check, which reads TypeORM's `save`.
- Related writes in one transaction (`nitpicker/no-unatomic-writes`, and `nitpicker/no-check-then-write`
  as a report-only advisory): both apply only to a project that depends on TypeORM, Prisma, Drizzle,
  Kysely, Knex, Sequelize or MikroORM, and the second form only where the project opens transactions
  somewhere (the followed convention `typescript.transactions`, measured from non-test source: `.transaction(`,
  `$transaction(`, `.transactional(`, `startTransaction(`, `@Transactional()`). Inside a transaction
  callback (`manager.transaction(async (m) => ...)`, `prisma.$transaction(async (tx) => ...)`,
  Drizzle and Knex `transaction(...)`, Kysely `transaction().execute(...)`) a write through a client or
  repository that is not the callback's parameter (`this.roleRepository.save(...)`, a module-level `prisma`)
  is reported, because it runs outside that transaction; a call that passes the parameter on (`{ transaction: t }`),
  one rooted at another function's parameter and a callback with no parameter are not. Sequelize writes are
  judged by their options (no `transaction` key); a MikroORM `em.transactional` routes the global entity manager into
  its transaction, so it is not judged. A function that awaits writes to two or more different tables
  (a repository's name, `manager.save(Entity, ...)`, `prisma.order.create`, `insert(orders)`,
  `insertInto("orders")`, `knex("orders").insert`, `Order.create`) outside any transaction is reported at the
  second one; a write through a parameter (the caller may pass the transaction in), a call that passes a
  transaction-named argument, a `@Transactional()` method, a `withTransaction`/`inTransaction` callback (CLS
  transaction hosts), a function that calls `begin()` or `startTransaction()` (MikroORM, query runners), writes in the
  branches of one `if`/`switch` or either side of an `if` branch that returns or throws, a
  write in a `catch` or `finally` and two writes to one table are left alone, each write is judged by the ORM its own
  receiver belongs to when TypeORM and MikroORM are both present, and a table the rule cannot
  name is not compared. The advisory rule reports a write to a table that follows a read of the same table
  (`findOne`, `findFirst`, `count`, `exists`, `selectFrom`) whose result decided an insert (`create`, `insert`,
  `save` of a new object) or, for a `count` or `exists` check, any write, in an `if` (also as a guard clause that
  returns or throws); a not-found or permission guard before an `update`, `save` or `delete` of the row just
  loaded is left alone. It also needs no transaction, no lock option (`lock`, `forUpdate`,
  `pessimistic`) and no atomic form (`upsert`, `on conflict`, a `version` or `updatedAt` condition) in the write; it is
  classified report-only until measured on more projects. Both name the allowed forms: one transaction with
  its manager passed down, an atomic statement, or a row lock inside the transaction.
- One failing item must not stop the rest of a job (`nitpicker/no-unisolated-job-loop`, needing the type
  checker to see the I/O inside helpers): in a NestJS `@Cron`, `@Interval` or `@Timeout` method (imported from
  `@nestjs/schedule`), a `@Process` method or the `process` method of a `@Processor` class or a
  `WorkerHost` subclass (`@nestjs/bull`, `@nestjs/bullmq`), a BullMQ `new Worker(name, fn)` callback, an
  Agenda `define(name, fn)` callback and a `node-cron` `schedule(expression, fn)` callback, a `for...of` or
  `for await` loop whose body awaits a database or remote call (direct or through helpers) that is not inside a
  `try` with a `catch` that does not throw, or followed by `.catch(handler)` (or `.then(ok, handler)`) on that
  call, is reported. A loop that only enqueues (a message effect), a loop body that uses `Promise.allSettled`, a
  loop over a literal list and a loop outside such a handler stay quiet; a `try` whose `catch` rethrows, or a
  `try`/`finally` with no `catch`, does not isolate the item and is reported. Plain `for`, `while` and `forEach`
  loops are not checked. The message names the allowed forms: a `try`/`catch` or `.catch(...)` per item that
  records the failure, one queued job per item, or `allSettled` with the failures reported; a job that must fail
  as a whole so the run is retried takes the exception.
- Reads that skip the project's soft-delete or visibility filter (`nitpicker/no-unfiltered-soft-delete-read`): the
  followed convention `typescript.softDeleteFilters` lists, per table, the column (`deletedAt`, `deleted_at`,
  `isDeleted`, `deleted`, `archived`, `visibility`, `isVisible`, `hidden` and their variants) or the helper
  (a function named for deleted, visible, active, archived, trashed or live rows, such as
  `withDefaultVisibility`, called in the query or passed to `$call`) that at least 80% of the reads of that table
  apply, with at least five reads measured from non-test source at the merge base. A read is a Kysely
  `selectFrom`/join, a Knex `knex('table')` chain, a Drizzle `select().from(table)`/join, a Prisma `findMany` and its
  siblings, a TypeORM repository `find*`/`count`/`exists`, a Sequelize model read, a MikroORM `find` or a TypeORM
  query builder run with `getMany`, `getOne` and the like, and it applies the filter when the call mentions the column
  (a `where` key, `table.column` text or member, `whereNull`), including a deliberate `IS NOT NULL` or `Not(IsNull())`
  and the acknowledgements `withDeleted`, `onlyDeleted`, `includeDeleted`, `withTrashed` and `unscoped`. With a majority,
  a changed read or join of that table without any of them is reported with the column and the helper the project
  uses; a table below the threshold, or a project with no majority, is never reported. Relation loads (`include`,
  `select`, `relations`), ordering and a query built in one expression and run elsewhere are not judged, and
  a trash, restore, purge or admin query takes the exception.
- Record scope (`nitpicker/no-unscoped-record-access`, needing the type checker): a read, update or delete through
  a repository or ORM delegate (`this.messageRepository.findOne({...})`, `prisma.booking.update({ where: {...} })`; the
  methods `find`, `findOne`, `findFirst`, `findUnique`, `update*`, `delete*` and their `OrThrow`/`By` forms) whose
  filter object holds an id taken from the request (a parameter named `command`, `dto`, `input`, `body`, `params`,
  `req` or `request`, typed as a Command, Dto, Input, Request, Body, Params or Payload, or decorated `@Param`,
  `@Body`, `@Query`, including a value read from it into a local variable) and lacks an owner field the project's
  other queries on the same model carry. The model is the last name of the receiver (`messageRepository`, `booking`);
  an owner field is `organizationId`, `environmentId`, `teamId`, `userId`, `subscriberId`, `tenantId`, `projectId`,
  `workspaceId`, `accountId`, `ownerId` and the like (with or without a leading underscore), and one is followed
  when it appears in at least 75% of the model's filters in non-test source (at least five). A function that calls
  an access or permission check before the query or compares an owner field of the record, a filter with a spread,
  `AND`/`OR`/`NOT` or computed keys, and admin, internal, worker and cron code are not reported. Allowed form: add
  the field from the authenticated caller to the filter (`{ _environmentId, _subscriberId, _id: command.notificationId }`),
  or check the caller's access first.
- Optional filter values (`nitpicker/no-optional-orm-filter`, needing the type checker and `strictNullChecks`): a Prisma
  or TypeORM query whose filter takes a value that can be `undefined` where it stands, such as
  `prisma.order.findMany({ where: { userId: session?.user?.id } })`. Both clients leave such a condition out, so the
  query answers from every row, returns a stranger's record or changes rows it should leave alone. Judged are
  `findFirst`, `findFirstOrThrow`, `findMany`, `count`, `aggregate`, `groupBy`, `updateMany`, `updateManyAndReturn` and
  `deleteMany` in Prisma, and `find`, `findBy`, `findAndCount`, `findAndCountBy`, `findOne`, `findOneBy`,
  `findOneOrFail`, `findOneByOrFail`, `count` and `countBy` of a TypeORM repository. A write and a query for one record
  are reported for a value the code reads itself (a session, a loaded record, an environment variable), and for a
  parameter or a request value when it is the filter's only condition. A list or a count is reported only for an owner
  field such as `userId`, or for the signed-in user's id or email, because an optional search filter is a normal
  feature. Not reported:
  - a value checked before the query: by a condition that leaves the function or holds the query, also on the object the
    value was read from, on the finished `where` object, on the `error` beside it or outside the callback the query is
    in; by a helper such as `requireUser(session)` or `if (!hasAccess(session.user)) return`; or by a `.filter()` on the
    list it comes from;
  - a value left out on purpose: a ternary with an `undefined` branch, `isAdmin && id`, a `let` without a first value or
    later set to `undefined`, a helper whose name says scope or filter;
  - a signed-in user read from a parameter (`req.user?.id`, set by middleware);
  - conditions under `OR` and `NOT`, a filter with a spread or an array of filters, and options kept in a variable;
  - clients that throw instead: Prisma with the `strictUndefinedChecks` preview feature, TypeORM 1.0 and later, and
    TypeORM with `invalidWhereValuesBehavior` set.

  A guard that only refuses a missing user (`if (!session?.user) return`) does not cover an id the session type declares
  optional: check the id, or declare it required in the session type. Allowed form:
  check the value first and stop when it is missing.

- Deleted items in memory (`nitpicker/no-unguarded-deleted-items`, the in-memory counterpart of the query rule, needing
  the type checker): an iteration over an array whose item type declares `isDeleted`, `deleted`, `deletedAt`, `archived`,
  `hidden` or `isVisible` as a boolean (`deletedAt` as a nullable date or timestamp) in a project interface, class or type literal, also one wrapped in `Readonly<...>` or an intersection
  (`for...of`, an indexed `for` loop that reads `items[i]`, or an inline callback of `map`, `filter`,
  `some`, `every`, `find`, `findIndex`, `findLast`, `findLastIndex`, `forEach` or `flatMap`, which covers lookups and index
  computations) is judged against the whole checked program, not the changed file: it follows the flag when at least five
  iterations over that item type exist in non-test source and at least 80% of them skip flagged items. An iteration skips
  them when its body mentions the flag, when an earlier `filter`/`find` step in its receiver chain does, when the receiver is a
  call of a helper named for live items (`getNonDeletedElements`, `activeItems`), when such a helper is passed by reference
  (`filter(isLive)`) or called on the item in the body (`if (!isLive(item)) continue`), or when the item type is narrowed, the flag
  declared as `false` (`true` for `isVisible`, `null` or `undefined` for `deletedAt`), as in `NonDeleted<T>`. A changed
  iteration that does not is reported with the flag, the share, the guard form, the most used helper that returns narrowed
  items and the narrowed type alias. Iterations over a collection that is meant to include flagged items are left out of both the
  share and the report: a receiver whose name says so (`elementsIncludingDeleted`, `withDeletedItems()`, `getAllIncludingDeleted()`, also
  through a `const` it was assigned to), and an iteration over a parameter that every call site in the program fills with
  such a value. The bar stays at 80%: on a large editor codebase where only about half of the iterations skip deleted items,
  most of the rest read ids, indexes and positions of items that callers already filtered, and a lower bar reports those
  as often as it finds a real miss, so a project below it is not followed. A flag below the threshold is never followed, an iteration with a function reference
  instead of an inline callback is not judged, a loop that assigns the flag is skipped, and undo, trash, restore and sync code takes the exception. Without a type
  program (no `tsconfig`) the rule is silent, so JavaScript projects without type information are not covered.
- `nitpicker/no-misplaced-middleware`: Express middleware that never takes effect. A JSON or form parser registered
  on an app after a route that reads `req.body` and parses nothing itself, a catch-all error handler (it answers 500
  and picks out no kind of error) registered before the routes with none after them, and an `(error, req, res)`
  function passed to `use`. Silent when the order is not known: registrations in a condition, loop or callback, an
  app used in a way that is not followed, a parser made away from its registration or applied to some paths, a body
  read by hand, or middleware from a package that is not known. An error handler is also left alone right after
  middleware that can fail.
- Route handlers without the project's auth requirement (`nitpicker/no-route-without-auth`, syntactic): the followed
  convention `typescript.routeAuth` records how routes declare auth, measured from non-test source at the merge base.
  A NestJS handler is a method with `@Get`, `@Post`, `@Put`, `@Patch`, `@Delete`, `@All`, `@Options` or `@Head` (from
  `@nestjs/common`) in a `@Controller` class; its auth declarations are the decorators at method and class level whose
  name has an auth word (`Auth`, `Authenticated`, `Authorize`, `UseGuards`, `Roles`, `Permission`, `Jwt`, `Scopes`,
  ...; documentation and throttling names such as `ApiBearerAuth`, `Throttle` or `ThrottlerGuard` are not auth), as a shape of the name plus the option keys of an object argument (`@Authenticated({ permission })`), and a
  public marker is a name with `Public` or `Anonymous` (or a skip-auth name) or an auth option set to `false`
  (`permission: false`). When at least ten handlers exist and one shape covers at least half of them and, with the
  public ones, at least 90%, a handler with neither the shape nor a public marker is reported, naming the shape.
  With a global guard (`APP_GUARD`, `useGlobalGuards`, or an auth-named middleware applied with
  `consumer.apply(...).forRoutes(...)`) nothing is followed. Without a majority, where more than half of at least
  five handlers declare a guard or auth decorator, a handler with no auth decorator at method or class level and
  no public marker is reported. Express, Fastify, Koa router, Hono and Restify route calls (`app.get('/path', ...)`
  on a receiver created by the framework (`express()`, `Router()`, `Fastify()`, `new Hono()`), typed as one, or
  registered through `register`, with a path first and a handler last; calls are read in source order) follow the same 90% rule on the auth middleware name (a
  name with an auth word) among the route's own middleware, `preHandler`/`onRequest` options, and a
  `use(...)`/`addHook(...)` on the same receiver before it; there is no public marker, so a route whose path names
  `health`, `ready`, `live`, `ping`, `metrics`, `status`, `login`, `signup`, `register`, `logout`, `callback`, `webhook`,
  `public` or `oauth` is left alone. The service form (a request id reaching a repository call
  without the project's access check) needs data flow and is not covered.
- No entity loaded and saved again without a lock or a compared version (`nitpicker/no-unversioned-orm-entity`, the
  TypeScript and JavaScript counterpart of the Java rule `JpaVersion`): a row loaded by `find`, `findOne`,
  `findBy`, `findOneBy`, `findOneOrFail`, `findAll`, `findByPk` or `findAndCount` (or each row of a loaded
  list), assigned a field, and then passed to `save` or `persistAndFlush`, saved with its own `save()` or
  `update()`, or flushed with `flush()`, in the same function. The entity class comes from the type
  checker. Reported: a TypeORM `@Entity`, a MikroORM `@Entity` without a `@Property({ version: true })`
  (the entity or a base class), and a Sequelize model (`@Table` or `Model.init` in the model's file)
  without `version: true`. TypeORM's `save` does not compare a `@VersionColumn()`, so a TypeORM entity
  with one is reported too, when the installed `typeorm` is a version on which that was checked
  (`typeorm/save-ignores-version-column`). Prisma and Drizzle have no version column feature, so they are
  not reported; an entity that is only read or only inserted is left alone. Allowed: for TypeORM,
  `increment`/`decrement`, a load with `lock: { mode: 'pessimistic_write' }` inside a transaction
  (`mode: 'optimistic'` compares the version only while reading, so it does not count), or an `update`
  of only the changed columns with the old value or version in its condition and a check of `affected` (a
  version among the new values stops TypeORM counting it up);
  `@Property({ version: true }) version!: number` (MikroORM) or `version: true` in the Sequelize model
  options. An exception fits only when concurrent writers of the table are ruled out another way, such as
  a pessimistic lock or a single writer.
- No schema change by the ORM at startup (`nitpicker/no-orm-schema-sync`, the TypeScript and
  JavaScript counterpart of the Spring rule `spring/ddl-auto`): TypeORM `synchronize` or
  `dropSchema` on in ORM options (an object passed to `new DataSource`, `new Sequelize`,
  `createConnection`, `TypeOrmModule.forRoot`, `MikroORM.init`, `defineConfig` or `knex`, returned
  by the `useFactory` of a `*Module.forRootAsync`, or shaped like ORM options: `entities`,
  `migrations`, a driver `type`, a Sequelize `dialect`), `synchronize()` and `dropDatabase()` on a
  TypeORM data source, `sync()` on a Sequelize instance or model (with or without
  `force`/`alter`), `@nestjs/sequelize` `autoLoadModels` without `synchronize: false`, and MikroORM
  `updateSchema`, `createSchema`, `dropSchema`, `refreshDatabase` and
  `ensureDatabase({ create: true })`. A value read from `process.env`, a comparison, a negation or
  `Boolean(...)` (`synchronize: process.env.NODE_ENV !== 'production'`) is reported too: it still
  changes the schema in every other environment. Allowed: migrations (`migrationsRun`,
  `typeorm migration:run`, `sequelize-cli db:migrate`, `orm.migrator.up()`,
  `prisma migrate deploy`). The repository check `start-schema-push` reports the same thing in a
  `start` script (`prisma db push`, `drizzle-kit push`, `typeorm schema:sync`).
- No query logging left on (`nitpicker/no-orm-query-logging`, the counterpart of
  `spring/unsafe-diagnostics`), in ORM options as above: TypeORM `logging` set to `true`, `'all'`
  or a list with `'query'`; Sequelize `logging` set to `console.log`, `true` or a function without
  a condition, `logQueryParameters: true`, and `new Sequelize(...)`, `SequelizeModule.forRoot(...)`
  or a `SequelizeModule.forRootAsync` factory without `logging: false` (Sequelize logs every query
  by default); Prisma `log` with `'query'` or `{ level: 'query' }` printed to stdout; MikroORM and
  Knex `debug` on or a list with `'query'`; Drizzle `logger: true` or `new DefaultLogger()`.
  Conditions and environment reads are reported as above. Allowed: `logging: false` with
  slow-query logging (TypeORM `maxQueryExecutionTime`, Sequelize `benchmark: true` with a logging
  function that tests the duration, Prisma `{ emit: 'event', level: 'query' }` with a handler that
  filters by duration) or the database's own slow-query log. Both rules skip tests; a local script
  under the source roots takes an `exceptions` entry.
- No query rows counted, filtered, sorted or aggregated in memory (`nitpicker/no-in-memory-query`,
  the counterpart of the Spring rule `pmd/SpringDataFilterInQuery` and of the Python
  `in-memory-query`). A query result is an awaited `find`, `findBy`, `findByIds`, `findMany`,
  `findAll` or query builder `getMany` (TypeORM, Prisma, Sequelize, MikroORM, Drizzle's relational
  queries), or a Drizzle `select().from(...)` that does not already select `count()` or group, in a
  file that imports the ORM (Prisma: `@prisma/client`, or a receiver named `prisma`, `prismaService` or `prismaClient`). The receiver
  must look like a repository or model: a name with `repo`, `manager`, `model`, `prisma`, `orm` or
  `entit` in it, `em`, `db`, `tx`, `trx` or `query`, or a capitalised model name. A paged query
  (`take`, `skip`, `limit`, `offset` or `cursor`) and a call with a string first argument are left
  alone. It is reported when the result, directly or through a variable assigned once and read
  once outside a loop or a nested function, is only used for its `length` or lodash
  `size`/`isEmpty` (use `count`, `exists` or `findFirst`); `filter`, `some`, `every`, `find`,
  `findIndex` or `findLast` (use `where`); `sort` or `toSorted` with a comparator, or lodash
  `sortBy`/`orderBy` (use `order`/`orderBy`); or `reduce`, `Math.max`/`Math.min` over a `map`,
  `Object.groupBy`, `Map.groupBy` and the lodash `sumBy`, `maxBy`, `minBy`, `meanBy`, `groupBy` and
  `countBy` (use the ORM's aggregate or `groupBy`). The callback may only read row fields (directly
  or destructured), compare them with constants, parameters and locals, and call `localeCompare`,
  `getTime`, `valueOf`, `startsWith`, `endsWith`, `includes`, `toLowerCase` or `toUpperCase` on a
  field, or `includes`/`has` on a list that does not depend on the row. A callback that calls
  anything else, uses `typeof`, reads the row as a whole or by a computed key, or (with type
  information) reads a getter or a method of the row type is left alone, and so is a result the
  code also uses another way. `for` loops over the rows and `.then(...)` callbacks are not
  followed. Tests are skipped. A small fixed lookup list that is meant to be loaded whole takes an
  `exceptions` entry.
- No query rows loaded only to be changed or deleted the same way (`nitpicker/no-loaded-rows-saved-back`,
  needs the type checker for TypeORM, Sequelize and MikroORM). It reads the query results of
  `nitpicker/no-in-memory-query` and reports, at the write, three shapes: a `for...of` or `forEach` whose
  body only assigns row fields (`=`) to values that do not read the row (literals, other variables,
  `new Date()`, `Date.now()`), followed by `save(rows)` (TypeORM), `bulkCreate(rows, { updateOnDuplicate })`
  (Sequelize) or `flush()` on the same entity manager (MikroORM); `remove(rows)`, `softRemove(rows)` or
  `removeAndFlush(rows)`; and rows mapped to one field (`rows.map((row) => row.id)`, also through a variable
  read once or `In`, `inArray`) that only feeds a delete or update by those ids (`delete`, `deleteMany`,
  `destroy`, `softDelete`, `nativeDelete`, `update`, `updateMany`, `nativeUpdate`, or a Drizzle
  `delete`/`update` with `.where(inArray(...))`). Use `update(criteria, values)` or `delete(criteria)`
  (TypeORM), `updateMany`/`deleteMany` (Prisma), `Model.update(values, { where })`/`destroy({ where })`
  (Sequelize), `nativeUpdate`/`nativeDelete` (MikroORM), or `update().set().where()`/`delete().where()`
  (Drizzle). A loop body that reads the row, calls a function or emits an event, rows that are used
  another way too (returned, passed on), paged queries, queries with `select`, `columns` or `attributes`,
  and entities with a hook (`BeforeUpdate`, `AfterRemove` and the like), a version column
  (`VersionColumn`, `version: true`), a relation with `cascade`, `orphanRemoval` or `orphanedRowAction`, a
  subscriber or a `Model.addHook` call, or whose class cannot be resolved, are left alone. A delete or update
  of another table or model keyed by the loaded rows' ids is not this shape. Per-row `save`, `update` and `remove` calls inside the loop are
  `nitpicker/no-io-in-loop`'s.
- No whole rows loaded only to read one column or to test existence (`nitpicker/no-whole-rows-for-one-value`,
  needs the type checker for the column form). On the query results of `nitpicker/no-in-memory-query` it
  reports a result only mapped to one field of its rows (`rows.map((row) => row.email)` or
  `.map(({ email }) => email)`, directly or through a variable read once), when the type checker finds the
  field as a declared column (a getter, a method, a relation without a column decorator or an unresolved type
  stays silent): select the column (`select: { email: true }` in TypeORM and Prisma, `attributes` in
  Sequelize, `fields` in MikroORM, `db.select({ email: users.email })` in Drizzle). It also reports a
  `count`/`countBy` result that is only compared with zero or one (`> 0`, `>= 1`, `!== 0`, `=== 0`, `< 1`,
  or used as a condition) and a `findOne`, `findOneBy`, `findFirst` or `findUnique` result that is only a
  condition (`if (row)`, `!row`, `Boolean(row)`, `!== null`, `== undefined`, a ternary test), directly or
  through a variable read once: use `exists` or `existsBy` (TypeORM), `findFirst({ where, select: { id: true } })`
  (Prisma), `findOne` with `attributes: ['id']` (Sequelize) or `fields` (MikroORM). A query that already
  selects (`select`, `columns`, `attributes`, `fields`), a `findOne` with a lock option (`lock`, `forUpdate`,
  `skipLocked`; `exists` cannot lock), a paged query, rows that are used another way, and
  ids that only feed a delete or update (`nitpicker/no-loaded-rows-saved-back`'s) are left alone.
  Drizzle's `select({ value: count() })` existence form and its one-column form are not covered: its rows
  have no model class to read the field from, and the count comes back as a row.
- No two to-many relations joined into one query (`nitpicker/no-multiple-collection-joins`, the
  counterpart of the Spring rule `pmd/JpaMultipleCollectionFetch` and of the Python
  `multiple-collection-joins`): the database returns one row for every pair of their elements. It
  reads TypeORM `relations` (array or nested object) of `find`, `findOne`, `findOneOrFail` and
  `findAndCount`, and query builder `leftJoinAndSelect`/`innerJoinAndSelect` chains from
  `createQueryBuilder`; Sequelize `include` of `findAll`, `findOne`, `findByPk`, `findAndCountAll`
  and `findOrCreate` (by `as`, `association`, a string or the model); and MikroORM `populate`, which
  joins by default in MikroORM 6 only. In every other version, or when the installed version cannot
  be read, it reports a find only when the find sets `strategy: 'joined'` or the project's
  `mikro-orm.config` file sets `loadStrategy: 'joined'`. Any other strategy set there, also one that
  cannot be read, is left alone. The MongoDB driver never joins, so a project whose nearest
  `package.json` with a MikroORM driver lists only `@mikro-orm/mongodb` is not reported; next to an
  SQL driver the find or the config has to ask for `joined`. Relations come from the declared entity types:
  an array, a MikroORM `Collection` or `LoadedCollection` is to-many, and `Ref`, `Reference` and
  `Promise` are unwrapped. A chain along one collection (`'lines'` and `'lines.parts'`), a
  collection next to to-one relations, TypeORM `relationLoadStrategy: 'query'`, a Sequelize
  include with `separate: true` and MikroORM's select-in strategy pass. Joins on a query builder
  held in a variable are combined with later calls on it in the same block; calls inside an
  `if` branch, and chains on `qb.clone()`, count as their own query. Prisma and
  Drizzle relational queries are not reported: they load each relation in its own query or as a
  nested JSON aggregate. Load the collections in separate queries, or batch them with a DataLoader.
- No foreign key without an index that starts with its column (`nitpicker/no-unindexed-foreign-key`,
  the model-side partner of the `foreign-key-index` repository rule): only MySQL indexes a
  foreign-key column by itself. It reads TypeORM and MikroORM `@ManyToOne` properties of entity
  classes (not `@ViewEntity`), and Drizzle Postgres tables (`pgTable`, also through a namespace
  import, `pgSchema(...).table` and `pgTableCreator`, with the columns as an object or a callback)
  whose columns call `.references(...)` or whose extra config has a `foreignKey(...)`. A TypeORM
  relation is covered by `@Index()` on it, a class `@Index` or `@Unique` whose first column is the
  property, its `@JoinColumn` name or `<property>Id`, an indexed or unique column of that name, or
  being the first primary-key column; `createForeignKeyConstraints: false` passes. MikroORM is
  covered by `index` or `unique` on `@ManyToOne`, `@Index()` or `@Unique()` on the property, a class
  `@Index`/`@Unique` whose first property is it, or being the first primary key, and is only checked
  with `@mikro-orm/postgresql` or `@mikro-orm/mssql`, because MikroORM indexes many-to-one columns
  itself on its other platforms. Drizzle is covered by an `index`, `uniqueIndex`, `unique` or
  `primaryKey` that starts with the column (`.asc()`, `.desc()` and `.op()` are read), or by
  `.primaryKey()` or `.unique()` on it. A partial index (TypeORM `where`, Drizzle `.where(...)`)
  does not count. A one-to-one join column is left alone (TypeORM and MikroORM make it unique), and
  so is a project whose manifests (the nearest and the ones above it) name only MySQL or MariaDB
  drivers. When the project has migration files (looked for up to six folders below the topmost
  manifest), the migrations are checked instead (by `foreign-key-index`) and this rule stays quiet.
  `EntitySchema`, `defineEntity` and the other Drizzle dialects are not read.
- `===` and `!==` only (`eqeqeq`). Braces on every `if`, `else` and loop body (`curly`). One import
  statement per module (`no-duplicate-imports`; a separate `import type` is fine).
- Logic mistakes the bundled rules catch, in production code and tests of both presets
  (`eslint-config/logic/logic-rules.mjs`): a `map`, `filter`, `find` or `reduce` callback with a
  path that returns nothing (`array-callback-return`; `forEach` is banned anyway); `sort()` or
  `toSorted()` on numbers without a compare function, which sorts them as strings
  (`@typescript-eslint/require-array-sort-compare`, type-aware; a string array is fine, and an
  untyped JavaScript one passes once JSDoc types it); a loop whose body always leaves on the first
  pass (`no-unreachable-loop`); a loop condition nothing in the loop
  changes (`no-unmodified-loop-condition`, for the loops config files and exceptions allow);
  `${...}` inside a plain string (`no-template-curly-in-string`; an exception fits text another
  tool fills, such as shell, CI or Kotlin source); a constructor that returns a value (`no-constructor-return`); a bare
  `return;` at the end of a function (`no-useless-return`); a class member that is `#private` or marked
  `private` (a constructor's `private` parameter included) and that nothing reads
  (`@typescript-eslint/no-unused-private-class-members`; it runs on the Rust engine, which stays silent where
  the original rule is wrong: a member read from an object of an unknown type such as a singleton or a cast,
  one the whole object is read with, as in `...this`, `JSON.stringify(this)` or `for (const key in this)`, one read
  through a name worked out at run time, one a type names, as in `Basket['items']`, one a static field reads through
  `this`, one rendered as `<this.Part />`, one whose value decides whether a call runs, as in
  `this.closing ??= close()`, one with a decorator, a `declare` field, and a mark for the type or a tool such as
  `#brand` or `__kind`);
  `'a' + 'b'` (`no-useless-concat`) and
  `fn.call(undefined, x)` (`no-useless-call`). `no-promise-executor-return` and `no-loop-func` stay
  off: their reports were almost all harmless forms such as an executor that returns
  `server.listen(...)` and handlers that share a flag on purpose, and `for...of` with `const`
  bindings already removes the late-binding bug `no-loop-func` exists for. Python's counterparts are ruff `PLE0101`,
  `B023` and `PLR1711`; in Java and Kotlin a missing return does not compile and the existing
  unused-member checks already report an unused private member.
- Copy slips in operands (`nitpicker/no-operand-slip`, production code and tests of both presets,
  both lint engines). Reported: the same side-effect-free operand on both sides of a comparison,
  `-`, `/`, `%`, `&`, `|` or `^`, or twice in one `&&`/`||` chain
  (`element.endArrowhead || element.endArrowhead`). Operands are compared in the shared logic
  normal form, so `a.b === c && c === a.b` and `!(x && y) || !x` count. Also reported: two
  comparisons of one operand against constants that cannot both hold (`x < 3 && x > 5`), that
  always hold together (`x !== 1 || x !== 2`), or where one already decides the other
  (`x > 5 && x > 3`, `x === 1 || x >= 1`); `x * 0` and `x & 0`; and `a += a + b`. `x !== x` names
  `Number.isNaN(x)`. Operands after a call that may change state are not compared with those before
  it. Java reports the same slips through Error Prone (`IdentityBinaryExpression`, `SelfComparison`,
  `SelfEquals`, `ComparisonOutOfRange`). Python covers a name compared with itself and repeated
  `==` comparisons of one name (ruff `PLR0124`, `PLR1714`), not the arithmetic, erasing or
  contradicting-constant forms. Kotlin has no counterpart yet.
- `nitpicker/shorter-boolean-logic` (production and test files of both presets): an `&&`/`||`
  condition with at most 6 distinct operands, none with an effect or able to fail, that a truth
  table or the solver proves equal to a condition with fewer operands. It prints the shorter form
  from the original operands in their order: `n > 3 && n > 5` is `n > 5`, `(a && b) || (a && !b)`
  is `a`, `(x >= 0 && x < 10) || (x >= 10 && x < 20)` is `x >= 0 && x < 20`. An operand that guards a
  later one (a null check before a member read, bounds before an index) or that TypeScript narrows
  on stays, a float comparison is never negated into another, a value that is not a boolean counts
  only as the test of an `if`, loop or ternary, and an operand that the operands before it decide is
  left to `nitpicker/no-decided-condition`.
- Boolean logic with a strictly simpler exact form (`nitpicker/simpler-boolean-logic`, production
  and test files of both presets; the counterpart of the Java PMD rules `SimplifyBooleanReturns`,
  `SimplifiedTernary`, `CollapsibleIfStatements`, `LogicInversion`, `ConfusingTernary` and
  `NegatedOperands`). The message prints the simpler form: `if (c) { return true; } return false;`
  is `return c;` (`return !c;` with the literals swapped); `c ? true : false` is `c`, and
  `c ? x : false`, `c ? true : x`, `c ? false : x` and `c ? x : true` are `c && x`, `c || x`,
  `!c && x` and `!c || x` when `x` is boolean too; `!(a === b)` is `a !== b`; `!!x` outside a
  condition is `x`; an `if` whose only statement is another `if`, neither with an `else`, is one
  `if (a && b)`; `if (!c) {A} else {B}` and `!c ? a : b` are `if (c) {B} else {A}` and
  `c ? b : a`; and a `&&` or `||` chain whose every operand is negated is one negation
  (`!a && !b` is `!(a || b)`). Each form keeps the value exactly: where dropping `!!` or a ternary
  needs `c` to be boolean, it must be a comparison, a `!`, a `&&`/`||` of those or (with type
  information) typed `boolean`, so `return !!name;` is never suggested. `!(a < b)` stays, since it
  is not `a >= b` when either side is `NaN`; an `else if` chain and a ternary whose `else` is
  another ternary are not swapped, and neither is a ternary whose `then` branch is a ternary (that
  would make a nested ternary). Forms combine: `!a || !b ? x : y` is reported as `a && b ? y : x`. A
  part that holds TypeScript-only syntax (`as`, `!`, `satisfies`, type arguments) is not reported,
  since the printed form would drop it. `!!x` in a condition is left to `no-extra-boolean-cast` and
  `x === true` to `@typescript-eslint/no-unnecessary-boolean-literal-compare`.
- Identifier casing (`nitpicker/naming-convention`, which wraps
  `@typescript-eslint/naming-convention`): types and type parameters in PascalCase; functions,
  variables and parameters in camelCase; constants may be UPPER_CASE; a leading underscore is
  allowed. A schema constant may be PascalCase when its initializer starts from a binding imported
  from `zod`, `valibot` or `yup`, under any name (`const Order = z.object(...)`, then
  `type Order = z.infer<typeof Order>`, or a bare `object({...})` imported from valibot), or from
  another schema constant (`const CreateOrder = Order.omit({ id: true })`), or from an imported
  PascalCase binding through a schema method such as `.extend`, `.omit`, `.pick` or `.array`
  (`const Event = BaseEvent.extend({...})`), and so may a parameter typed as a component
  (`ComponentType`, `FC`, `ElementType`) or named `*Component`. PascalCase functions and variables
  are allowed in a React project. When the project depends on a framework with file-based route
  handlers (`next`, `@sveltejs/kit`, `astro`, `@solidjs/start`), an exported function named
  `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE` or `OPTIONS` is allowed. Names a destructuring
  takes from external data are not checked.
- Exported production functions declare their return type
  (`@typescript-eslint/explicit-module-boundary-types`): `export function total(rows: readonly Row[]): number`;
  a React component returns `ReactElement`. A function typed by its variable
  (`export const handler: Handler = ...`) counts as typed. Tests and JavaScript files are exempt.
- No deprecated API (`@typescript-eslint/no-deprecated`, type-aware, from the `strictTypeChecked`
  set): a call, import or type that its declaration marks `@deprecated` (`new Buffer`, `url.parse`,
  `fs.exists`, a deprecated React type) is reported with the replacement the deprecation names.
  The check is the TypeScript counterpart of the Java preset's `javac/deprecation` and
  `javac/removal` lint. A deprecation without a replacement, or an API the project must keep
  calling, takes an exception for the rule in `nitpicker.config.json`.
- No magic numbers (`nitpicker/no-magic-numbers`, which wraps
  `@typescript-eslint/no-magic-numbers`): name the number with a module-level constant; any number
  in its initializer is allowed (`const SECONDS_PER_DAY = 24 * 60 * 60;`,
  `const RETRY_STATUSES = [429, 503] as const;`). `-1`, `0`, `1`, `2`, `10`, `100` and `1000`
  (so `Math.round(x * 100) / 100`), an HTTP status code in the status argument of a response or
  error call (the first argument of `status`, `sendStatus`, `code`, `writeHead` and a bare `error` or
  `fail`, the second of `text`, `json`, `body` and `html`, either of `redirect`, `throw` and a
  callee named `...Error` or `...Exception`: `res.status(404)`, `c.json(body, 201)`,
  `new HttpException('gone', 410)`), the digits of `toFixed(2)` and `toPrecision(3)`, default parameter values, array indexes, numeric literal types
  and object property values are allowed. `x % 7` is reported: name the divisor. Tests are exempt.
- No generic names (`nitpicker/no-generic-name`, production code of both presets, both lint engines;
  tests are exempt). A file, a folder, or a class, interface, type alias, enum or namespace whose
  last name word is `util`, `utils`, `utility`, `utilities`, `helper`, `helpers`, `manager`,
  `managers`, `common`, `commons`, `misc` or `miscellaneous` is reported (`string-utils.ts`,
  `user.helper.ts`, `common/`, `OrderHelper`, `Utils`). Words are split at case changes, hyphens,
  dots and underscores; trailing digits and version words such as `v2` are ignored; a closing
  `functions`, `methods`, `module`, `mixin`, `base`, `classes` or `Impl` is dropped first
  (`helper-functions.ts`, `UserManagerImpl`); and role suffixes of a file name (`.config`,
  `.service`, `.module`, `.controller`, `.types`, `.d` and the like) are dropped, so
  `utils.config.ts` and `common.module.ts` are reported. `AuthenticationManager`,
  `TransactionManager`, `CacheManager`, `EntityManager`, `SessionManager`, `ConnectionManager`,
  `LockManager` and `ResourceManager` pass, and so does a type that extends or implements a type
  whose last word is the same (`class ModelManager extends EntityManager`). A manager that is a
  domain term of the project (`PackageManager`) takes the exception. Allowed form: a name that says
  what the code does (`price-rounding.ts`, `PriceRounder`); pure logic shared between features goes
  in the shared folder under such a name. The word list is shared with Python, Kotlin and Go
  (`shared/naming/smell-words.mts`); Java reports the same as `pmd/GenericTypeName` and
  `pmd/GenericPackageName`. An exception fits only for a name a tool or framework requires.
- No repeated string literals (`nitpicker/no-repeated-string-literal`, production code of both
  presets, both lint engines; tests are exempt). A string of five characters or more with a letter
  or digit that appears three times or more in a file (a template literal without expressions counts
  too) is reported from the third use on: name it once as a constant and use the constant. Not
  counted: import and export sources, `require()`, `import()` and `vi.mock`/`jest.mock` arguments,
  directives, object, class and enum member keys, the value under a `type`, `kind`, `tag` or
  `variant` key, a string compared with `===`, `!==`, `==` or `!=` to a member named `type`, `kind`,
  `tag` or `variant` (`node.type === "Identifier"`), the elements of an array literal or a
  `new Set([...])` whose `includes` or `has` is called with such a member, the `"error"` severity of
  a lint config entry (`"nitpicker/rule": "error"` or `["error", { ... }]` under a key that holds a
  `/` or `-`), computed member keys (`row["customer_id"]`), the left side of `in`, `case` labels,
  string literal types, JSX attribute values, strings inside a `className` expression or a `cn`,
  `clsx`, `classnames` or `twMerge` call, the initializer of a `const` or an enum member, a `typeof`
  comparison (`typeof x === "undefined"`), decorator arguments, the event name of `on`, `once`,
  `off`, `emit`, `addListener`, `addEventListener` and their removals, the first argument of a
  translation call (`t`, `formatMessage`, `getTranslations` and the like), tagged templates, and
  idiomatic text (encodings, HTTP methods, MIME types, time formats). The lists and the thresholds
  are shared with the Python, Kotlin and Go counterparts in
  [`shared/literals/repeated-literal-exemptions.mts`](../../shared/literals/repeated-literal-exemptions.mts).
  An exception fits only for text that must stay inline. Java reports the same through PMD
  `AvoidDuplicateLiterals`, Kotlin as `kotlin-source/RepeatedStringLiteral`, Python and Go as
  `repeated-string-literal`. Python, Kotlin and Go exempt the discriminant comparison the same way;
  the membership lists and the lint severity are TypeScript and JavaScript only, because the other
  presets have no ESLint rule table and test a discriminant through `when` or `match`.
- Security: no `eval` (`no-eval`); no regular expression with nested or overlapping quantifiers
  that backtracks super-linearly (`regexp/no-super-linear-backtracking`, from `eslint-plugin-regexp`);
  no shell command built from a variable or template (`nitpicker/no-shell-string-command`: `exec`
  and `execSync`, also through `promisify(exec)`, take a string literal or a `const` holding one,
  otherwise `execFile(program, [args])`; `shell: true` is reported, also in a `const` options
  object or a spread of one, and so is `sh`, `bash`, `zsh` or `cmd` run through
  `spawn`/`execFile` with `-c` (`/c`) and a command that is not a string literal); no
  `Math.random` for ids
  or tokens (use `crypto.randomUUID()` or `crypto.randomInt()`, or take the value as a parameter);
  no `fs` call on a path built from a parameter after its first segment (`path.join`,
  `path.resolve`, a template literal `` `${dir}/${name}` `` or `+`, also inside
  `path.normalize`/`path.resolve`, through a `const` or `let` variable, or a call on a parameter
  such as `c.req.param('file')` or `req.query.name`) unless the function checks containment on
  the variable in an `if` that returns, throws, `continue`s or `break`s before the call, or wraps
  the call in the `if`'s passing branch (`nitpicker/no-unsafe-path-join`:
  `const full = path.resolve(base, name); if (!full.startsWith(base + path.sep)) return ...`, or
  `if (path.relative(base, full).startsWith('..')) throw ...`, or the same with
  ``relative === '..' || relative.startsWith(`..${path.sep}`)``; the second half alone is reported,
  because the parent of the base passes it). The prefix must end in a
  separator (`base + path.sep`, `` `${base}/` ``, `'/srv/'`): `full.startsWith(base)` also
  accepts `/srv-other`. The base itself may pass as well (`full !== base && !full.startsWith(base + path.sep)`,
  or `full === base || full.startsWith(base + path.sep)`), when both halves name the same variable or the same
  member of it (`this.root`). The check may also sit in a function of the same file that is called with
  the variable in an earlier statement and throws when the path is outside (an `async` one must be
  awaited); a function imported from another file is not followed. `const real =
realpathSync(path.join(base, name))` (also `await realpath(...)`) is accepted when the check on `real`
  comes next, with nothing in between but `const` values derived by `path` or `realpath` calls. The same goes
  for a `let real;` without a value that the last statement of a `try` sets, when there is no `finally` and the
  `catch` leaves. The check leaves when `real` is outside, or it is an `if` that proves it inside and holds every
  other use of `real` and of the values derived from it. A parameter as the first segment is the base and is fine
  (`path.join(dir, 'package.json')`). An entry of a directory listing is a single name, so it is
  fine when it is joined onto the directory that was listed
  (`readdirSync(dir).map((name) => path.join(dir, name))`, also `for (const name of
await readdir(dir))`, `opendir` and `Dirent.name`), also when a function of the same file returns the listing of
  its parameter (`listNames(dir).map((name) => path.join(dir, name))`); joined onto another base, or with another
  parameter after it, it is still reported. An entry of a list of text literals, written in place or held
  in a `const` that is not exported and only iterated, is also fine (`NAMES.map((name) => path.join(dir, name))`). So is a
  value with every dot replaced (`name.replaceAll('.', '/')`, or a `/\./g` replacement), which cannot hold
  `..`, in `path.join`, a template or `+`; in `path.resolve` it is still reported, as it can be an absolute path.
- `nitpicker/no-prefix-without-boundary` (production code): a text prefix, suffix or substring check on a
  path, route, package or host, where a sibling that only shares the text passes. It reports
  `a.startsWith(b)` when `b` is named like a path (`base`, `rootDir`, `basePath`, `packageName`, `route`,
  `pathname`, `host`, `getBase()`) or is built from a path-shaped literal and a value
  (`` `/repos/${owner}/${name}` ``, `'/repos/' + owner`) without a separator at the end, `startsWith` with a bare
  origin (`'http://localhost'`, `'https://example.com'`: `http://localhost.attacker.example` passes), `a.endsWith(b)`
  where either side is a host or domain without a leading `.` or `@` (`hostname.endsWith(domain)`), and
  with a host or domain name. A name `prefix` counts when the receiver is a directory or path. Allowed forms: `a === b || a.startsWith(`${b}/`)` (an equality test of
  the same two values in the same condition), `b + path.sep`, a value that ends in `/`, `\\`, `.`, `:` or `-`
  (also through a `const`), `withTrailingSlash(b)`, `host === domain || host.endsWith(`.${domain}`)`,
  `domain.startsWith('.') && host.endsWith(domain)`, a value normalised by a conditional or `+=` before the check, a check on
  the character or length after the prefix (`a[base.length] === '/'`), a bracket test (`host.endsWith(']')`), `includes('node_modules')`, `new URL(x).hostname === 'localhost'`, a regular
  expression anchored on separators, and `path.relative`. A plain string literal such as `'/api'` is left alone
  (a deliberate text prefix), and so is a `startsWith` with a position. The guard of `nitpicker/no-unsafe-path-join`
  covers only the check in front of an `fs` call; this rule covers URL paths, route matching, module ids,
  package names and domains. The same form runs as `pmd/AffixWithoutBoundary` (Java and Kotlin).
  A prefix taken from a list the file builds, never changes or hands on, and whose every element
  ends with a boundary is bounded.
- `nitpicker/no-unanchored-affix-replace` (production code): `x.replace(pattern, replacement)` with a string
  pattern (not `replaceAll`, not a regular expression) that removes a suffix or prefix, where the first occurrence
  anywhere is replaced: a constant that looks like a file or URL suffix with an empty replacement
  (`name.replace('.git', '')` turns `blog.github.io` into `bloghub.io`), a value read from a parsed URL
  (`url.replace(parsed.port, next)`, `url.replace(base.pathname, '')`), `os.homedir()` or `process.cwd()`, or a
  name ending in `Dir`, `Root`, `Base`, `Path` or `Prefix` (`file.replace(workspaceRoot, '')`). Allowed forms: an
  anchored pattern (`/\.git$/`), `endsWith` or `startsWith` with `slice`, setting the field on the parsed URL
  (`url.port = next`), and a replace in the passing branch of a `startsWith` or `endsWith` check of the same
  value, including the body of an `if` on that check, a `.map` after a `.filter` with the check, and a receiver that was
  built with that suffix (`` `${id}.json` ``). The same form
  runs as `pmd/AffixRemovedByReplace` (Java and Kotlin).
  A constant that holds a regular expression is not a string pattern.
- `nitpicker/no-case-mismatched-lookup` (production code): a lookup (`includes`, `has`, `get`, `indexOf`,
  `delete`) with a key from `toLowerCase()` or `toUpperCase()` (also the locale forms) in a collection that is not
  normalized the same way: an array, `new Set([...])` or `new Map([[...]])` of string literals of which one is not
  already in that case (`['GET', 'POST'].includes(method.toLowerCase())` never matches), a `const set = new Set(names)`
  copied from a parameter of the same function, and the reverse: a collection filled with `key.toLowerCase()`
  (`add`, `set`, `push`) in the same function (or class, for `this.field`) and looked up with `key` as written.
  Allowed forms: normalize both sides where the collection is built
  (`new Set(names.map((name) => name.toLowerCase()))`), a key normalized into a local before both the fill and
  the lookup, a collection of literals already in the key's case, and `localeCompare` or a case-insensitive
  comparison. A collection that arrives as a parameter or from a call is not reported (the caller owns its case).
  The same form runs as `pmd/CaseMismatchedLookup` (Java and Kotlin).
- `nitpicker/no-mismatched-precondition-message` (production code): `assert(x, 'msg')`, `assert.ok`,
  `invariant(x, 'msg')`, and `if (!x) throw new Error('msg')` or `if (x == null) throw ...` (also `=== undefined`,
  `=== null`) whose message starts with `<word> must`, `<word> is`, `<word> cannot` and the like, where
  `<word>` (also with a lower-case first letter) is a parameter, local or class member in scope that is not the
  checked expression. The checked names are the identifiers of `x` (`user.id` gives `user` and `id`). Allowed forms:
  a message that names the checked value, a message about its type or concept (the last word matches:
  `TimeUnit` for `targetTimeUnit`), a function name at the start of the message
  (`useThing must be used inside a provider`), a first word that is an import, a class or a function (`Stripe is not
configured`), a checked value derived from the named one (`const stripped = title.trim()` then `!stripped` with
  `title must be set`), a message that also names the checked value, and conditions that read more than one value.
  The same form runs as `pmd/PreconditionMessageNamesOtherValue` (Java and Kotlin).
- `nitpicker/no-malformed-query-text` (production code): query text that is malformed once its literal parts are
  joined. The text is a string, a template (interpolations are opaque) or a `+` chain that starts with a query keyword
  (`SELECT`, `INSERT INTO`, `UPDATE ... SET`, `DELETE FROM`, `MERGE INTO`, `WITH`) or a fragment (`AND`, `OR`,
  `WHERE`, `ORDER BY`, `JOIN`...). Reported: a comparison operator, `LIKE`, `IN` or `BETWEEN` that ends the text
  with no operand (the text is returned as a query, passed to `query`, `execute`, `run`, `prepare`, `raw` and the
  like, or assigned with `=` or `+=` and the next statement does not use the variable: `where += ' AND g LIKE ';`),
  an operator followed by `AND`, `OR`, `ORDER`, `GROUP`, `LIMIT`, `HAVING` or `UNION`, an `INSERT` whose literal
  column list and `VALUES` list differ in length, and two literal parts joined into a run-together word next to a
  query or Lua keyword (`'FROM t' + 'WHERE a = ?'`, `'... then' + 'redis.call(...)'`). Allowed forms: a bind
  placeholder or value after the operator, a space at the start of every appended fragment, and a fragment that
  the next statement continues. Builder chains (`qb.append(...)`), loops and dialect syntax are not checked. The
  same form runs as `pmd/MalformedQueryText` (Java and Kotlin).
- `nitpicker/no-unpaged-listing` (production code): an object-store or search listing read once. `new
ListObjectsV2Command(input)`, `ListObjectsCommand` and `ListObjectVersionsCommand` (AWS SDK v3), and an
  `s3.listObjectsV2({ ... })` call (AWS SDK v2) whose function never mentions a page marker
  (`NextContinuationToken`, `ContinuationToken`, `IsTruncated`, `NextMarker`, `Marker`, `StartAfter`,
  `paginateListObjectsV2`) and whose input has no `MaxKeys`; and a node-redis `client.ft.search(index, query)` with no
  options or options without `LIMIT`. The API returns one page (1000 keys, or 10 search documents) and the rest is
  silently ignored. Allowed forms: `paginateListObjectsV2(config, input)`, a loop on `NextContinuationToken` and
  `IsTruncated`, `MaxKeys: 1` for an existence check, a result only tested for presence (`r.KeyCount > 0`,
  `r.Contents?.length === 0`), a `LIMIT` option in a loop, and options passed as a variable.
  The same form runs as `pmd/UnpagedListing` (Java and Kotlin).
- Blocking calls in async code (`nitpicker/no-sync-node-api-in-async`, production code): a
  synchronous Node call inside an `async` function or a request handler blocks the event loop, so
  every other request waits. The calls are every `*Sync` function of `fs`, `fs-extra` and
  `graceful-fs` (also `realpathSync.native` and `fs["readFileSync"]`), `execSync`, `execFileSync`
  and `spawnSync` of `child_process`, `pbkdf2Sync`, `scryptSync`, `hkdfSync`, `generateKeySync`,
  `generateKeyPairSync`, `generatePrimeSync` and `checkPrimeSync` of `crypto`, every `*Sync`
  function of `zlib`, `hashSync`, `compareSync` and `genSaltSync` of `bcrypt` and `bcryptjs`, and
  `execaSync`/`execaCommandSync` of `execa`, found through the imports
  (named, default, namespace, renamed, `require` and destructured `require`, and
  `const { x } = fs`). A parameter or local that shadows the imported name is not the import. The
  module lists are shared with `nitpicker/report-module-load-effects`, which reports the same
  `*Sync` calls at import time. A request handler is a function passed to a route method (`get`,
  `post`, `put`, `patch`, `delete`, `all`, `use`, `route`, ...) of an app or router created from
  Express, Fastify, Koa, Hono, hapi, restify, connect, polka, h3 or itty-router (`const app =
express()`, `express.Router()`, `new Router()`, also through a chain such as
  `router.route("/").get(...)`, or a parameter typed with the framework's type, such as
  `app: Express`), inline or declared in the file, or a method decorated with a NestJS `@Get`,
  `@Post`, `@Put`, `@Patch`, `@Delete`, `@All`, `@Head` or `@Options`. A route method on any other
  receiver (a `Map`, an untyped parameter) is not a handler. Synchronous array callbacks (`map`,
  `forEach`, `filter`, ...) are looked through; any other nested function (a stored callback, an
  event listener, a returned closure) is not inspected. A handler registered in another file is
  known by its types: it has both a request and a response parameter typed with imports from
  `express`, `fastify` or `next` (`Request` and `Response`, `FastifyRequest` and `FastifyReply`,
  `NextApiRequest` and `NextApiResponse`), or it is typed, or returned by a function typed to
  return, `RequestHandler`, `ErrorRequestHandler` or `NextApiHandler`. A function of the same file
  that makes the call is reported when a request handler reaches it, directly or through other
  functions of the file, async or not, unless a call on the way is the right side of `??=` or `||=`
  or a function on the way writes state outside itself (it keeps what it read). A call that a handler
  itself makes on the right side of `??=` or `||=` is not reported either. A function that only
  an `async` function other than a handler calls is not reported. Not reported: module top level, an `async`
  function invoked in place at module top level (`(async () => { ... })()`), a file that has a
  shebang, a worker script (a file that reads `parentPort` or `workerData` from
  `node:worker_threads`), the worker branch of an `isMainThread` test
  (`if (!isMainThread) { ... }`, or the `else` of `if (isMainThread)`), config files, and an
  `async` function that is declared in the file, never exported and only ever called from startup
  code (a CLI `main`). Entry points are checked like any other file, because their request handlers
  run per request; their startup code is already left alone by the rules above. The message names
  the allowed form of the call: `await readFile()` from `node:fs/promises` (the call without
  `Sync`), `access` or `stat` for `existsSync`, a `FileHandle` from `open()` for the descriptor
  calls (`closeSync`, `readSync`, `fstatSync`, ...), `for await` over `glob()` for `globSync`,
  `pathExists` and the other promise functions of `fs-extra`, `promisify(execFile)` for the
  `child_process` calls, `promisify(...)` of the async `crypto` and `zlib` function, and `execa()`.
  A bounded read that must finish before the function can continue goes in a reviewed
  `exceptions` entry. Unlike Python, where Ruff's `ASYNC` family covers `time.sleep`, `open` and
  `requests`, nothing else in the TypeScript preset reports these calls, so no finding is shared.
  The JVM-only effects rules for an async method that does its blocking work and wraps the result
  (`Futures.immediateFuture(dao.find())`) and for sync code that waits on its async twin
  (`findByIdAsync(id).get()`) have no TypeScript rule: the first form with a Node call is
  `Promise.resolve(readFileSync(...))`, which this rule reports through its `*Sync` call, and a
  Promise has no blocking wait, so the second form does not exist.
  Limits: an untyped `app` parameter (`module.exports = (app) => { app.get(...) }`) is not
  recognized as a framework app, and a file that reads `parentPort` or `workerData` is skipped as a
  whole.
- Security sinks: SQL built from strings, weak hashes, disabled TLS checks, HTTP calls without a
  timeout and unsafe deserialization. All five apply to production code, not to test support files (`test-support/`, `mocks/`, `__mocks__/`,
  `__fixtures__/`, `fixtures/`, `stories/`, `.storybook/`, `*.stories.*`, `setupTests.*`); each message
  names the allowed form and the exception route. They follow `const` values, aliases
  (`import { createHash as digestOf }`, `const run = pool.query.bind(pool)`, `const { createHash } = crypto`),
  `require`, `require(x).default`, `import x = require(x)`, `await import(x)`, default and namespace
  imports, `enum` members, `readonly` class fields, and options objects held in a `const` or spread from one.
  - `nitpicker/no-sql-string-building`: SQL text made by `+`, a template literal, `concat`, `join`,
    `replace` or `util.format` with a runtime value in it. Text counts as SQL only with SQL context:
    it starts with an upper-case statement (`SELECT ... FROM`, `INSERT INTO`, `UPDATE ... SET`,
    `DELETE FROM`, `WITH x AS (`, DDL) or an upper-case clause (`WHERE id =`, `ORDER BY`, `LIMIT`),
    or it reaches a query call: one named like `query`, `execute`, `raw`, `run` or `prepare`, or a
    pg-promise method (`none`, `one`, `any`, `oneOrNone`, ...), where lower-case SQL and a fragment
    such as `where id = ` before a value count too. English text, errors, log lines and JSX text are
    not SQL. Query-builder sinks count any runtime value: knex `whereRaw`, `orderByRaw` and the other
    `*Raw` methods, `sql.raw`, `Sequelize.literal`; TypeORM `where`/`andWhere`/`having` on a query
    builder count a value after a comparison, and `orderBy`/`groupBy` any value that is not an alias
    prefix (`${alias}.created_at`). Allowed: bind parameters (`$1`, `?`, `:name`), the project's tagged
    template (`` sql`...` `` in drizzle-orm, kysely, postgres, `` prisma.$queryRaw`...` ``; the message
    names the one in `package.json`), placeholder lists built only from placeholders
    (`ids.map(() => '?').join(',')`, `rows.map(() => '(?, ?)').join(', ')`, `'?,'.repeat(n).slice(0, -1)`,
    `Array.from(ids, () => '?')`, `$${i + 1}`, `$${params.length + 1}`), the optional-filter builder
    (`conditions.push('name = ?')` joined with `' AND '`), a table or column from a fixed lookup
    (`COLUMNS[key]` into a `const` object of plain names, also in JavaScript and `Object.freeze`, or a
    `for (const table of TABLES)` loop over a `const` list), and values that cannot carry SQL:
    numbers, `Number(x)`, `ids.map(Number)`, `Math.*`, `.length`, `mysql.escape(x)`, and with type
    information a `number`, `number[]`, `boolean` or union of plain string literals (`table: 'users' | 'orders'`).
  - `nitpicker/no-weak-hash`: MD5, SHA-1, MD2/MD4 and RIPEMD-160 in `createHash`, `createSign`,
    `createVerify`, `crypto.hash`, `pbkdf2`, `hkdf`, WebCrypto `subtle.digest`, `sign` and `generateKey`, a
    call whose name says hash, digest or checksum (not a predicate such as `isWeakHash`), a `{ algorithm }`
    or `{ hashAlgorithm }` property, `crypto-js` `MD5`/`SHA1`/`algo.SHA1`, `@noble/hashes` and `hash-wasm`
    `md5`/`sha1`, and the md5 and sha1 packages. A string counts only when it is exactly an algorithm
    name (`'md5'`, `'SHA-1'`, `'RSA-SHA1'`), not a prefix such as `'md5-calculator'`. HMAC-SHA1
    (`createHmac('sha1')`, `HmacSHA1`, subtle `{ name: 'HMAC', hash: 'SHA-1' }`, TOTP options with
    `digits` or `period`) is allowed, since HMAC does not rest on collision resistance and TOTP and
    OAuth 1.0a fix it; HMAC-MD5 is reported with its own message. A `createHash`,
    `crypto.hash` or `digest` call in a function named for a cache key, shard, partition, bucket, dedup or stable
    id is allowed when nothing in the function or the names around it speaks of a secret, since the id must stay
    the same across releases. Signing and key derivation are still reported. Unlike the Java preset, a digest fed
    into a name-based UUID is not allowed by itself. Allowed: `createHash('sha256')` or
    stronger, `createHmac('sha256', key)`, and `scrypt`, argon2 or bcrypt for passwords.
  - `nitpicker/no-disabled-tls-verification`: `rejectUnauthorized: false`, `strictSSL: false`,
    `sslValidate: false`, a `rejectUnauthorized` set from the environment or a condition
    (`process.env.NODE_ENV === 'production'`, `!isDev`), MongoDB `tlsAllowInvalidCertificates`,
    `tlsAllowInvalidHostnames` and `tlsInsecure`, `NODE_TLS_REJECT_UNAUTHORIZED` set to `0`
    (assignment, `env` object, the whole string, or shell text given to `exec`/`spawn`),
    `?sslmode=no-verify` and the MongoDB flags in a URL, a `checkServerIdentity` that returns nothing,
    `ignoreHTTPSErrors`, `acceptInsecureCerts`, and `--ignore-certificate-errors` (also Electron's
    `appendSwitch('ignore-certificate-errors')`) outside a blocklist or comparison. Not reported: a
    server's `requestCert: true, rejectUnauthorized: false` (optional client certificates checked
    through `socket.authorized`), `--ignore-certificate-errors-spki-list`, and the same words in help
    or warning text. Allowed: trust the CA with `ca: readFileSync(caPath)`, `tlsCAFile` or
    `NODE_EXTRA_CA_CERTS`, and pin a browser certificate with `--ignore-certificate-errors-spki-list`.
  - `nitpicker/require-http-timeout`: a `fetch` without a `signal` or `dispatcher`, `axios` (`get`,
    `post`, `request`, `create`) and `got` without `timeout` or `signal`, and `http`/`https`
    `request`/`get` without `timeout`, `signal` or `setTimeout` (also after a chained `.on()`, on the
    variable or the field of `this` that holds the request, on the socket in a `socket` listener, and with a
    named callback). A request that other code destroys also passes, such as a timer or an abort listener
    that calls `req.destroy()`; a `destroy()` that runs only in the request's own `error` or `response`
    listener does not end a request that is never answered. A call whose options come from a parameter or a spread is not reported, options
    built in steps (`init.signal = ...`) count, and a client made by `axios.create({ timeout })` or
    `got.extend({ timeout })` covers its calls, as does an `axios.create()` instance whose every call
    passes its own timeout. A timeout set once for the project counts: `axios.defaults.timeout` with a
    non-zero value on the axios import or on the same instance, and undici
    `setGlobalDispatcher(new Agent({ headersTimeout, bodyTimeout }))`, in the same file or in any
    production module of the project. node-fetch 2's `timeout` option counts when the project's
    node-fetch is 2.x. `fetch(request)` passthrough (a service worker's `event.request`, an edge
    handler's `Request`), `data:` and `blob:` URLs and `new URL(path, import.meta.url)` are not
    reported, and `axios.getUri` sends nothing. `http.get(url)` with only an address counts when the
    address is written as text or a `URL`, or its type says so (`url: string`). A superagent request
    (`get`, `post`, `put`, `patch`, `delete`, `del`, `head`) that is awaited or gets
    `.then`, `.catch` or `.end` needs `.timeout(...)` on the chain or on the variable that holds it;
    one that is handed on is not reported. For got
    and superagent a limit on one phase that can still hang (`{ connect }`, `{ timeout: {} }`) is not
    enough; got's `{ socket }` is. In browser projects (React, Preact, Vue, Svelte, Solid, Angular, read from
    `package.json`) `fetch` is checked only in code that runs on the server: a file with
    `'use server'`, an `app/**/route.*` or `pages/api/**` file, or a file that loads a Node module
    (other than ones with a browser twin, such as `path`) or a server framework, type-only imports
    left out. A file with `'use client'` or one that asks where it runs (`typeof window`,
    `'window' in globalThis`, `globalThis.window`) is not server code, and an address that starts with one
    slash (`fetch('/api/orders')`, `fetch(new Request('/api/orders'))`) is a page's own call. Allowed:
    `fetch(url, { signal: AbortSignal.timeout(10_000) })`.
  - `nitpicker/require-client-timeout`: a database or AWS SDK client built without a timeout, whose
    default wait has no limit. An AWS SDK v3 client (any client class from `@aws-sdk/client-*`, such as
    `S3Client` or the aggregate `S3`)
    needs a `requestHandler` (an options object, `new NodeHttpHandler(...)`, `NodeHttp2Handler`,
    `FetchHttpHandler` or `NodeHttpHandler.create(...)`) with a non-zero `requestTimeout` or
    `socketTimeout`. From `@smithy/node-http-handler` 4.4.0 `requestTimeout` alone only logs a warning,
    so there it needs `throwOnRequestTimeout: true` beside it or a `socketTimeout`; the rule reads the
    version the client uses and stays silent when it is unknown. Clients that use `NodeHttp2Handler` by
    themselves, such as Kinesis and Bedrock Runtime, need no such option, and neither does browser code
    (a `.tsx` or `.jsx` file, or a project with React, Preact, Vue, Svelte, Solid or Angular), where the
    client uses `fetch`. A PostgreSQL client needs a statement timeout: node-postgres `Pool` and `Client`
    (`pg`, `pg-pool`) take `statement_timeout`, `query_timeout`, an `options` string with
    `statement_timeout` or a connection string that carries one; postgres.js takes
    `connection.statement_timeout`; a TypeORM `postgres` or `cockroachdb` data source (`new DataSource`,
    `TypeOrmModule.forRoot`, a `forRootAsync` factory, an exported options object) takes them under
    `extra`, Sequelize with the `postgres` dialect (option or URL) under `dialectOptions`, and Knex with a
    PostgreSQL client in `connection` or through a `pool.afterCreate` hook. A zero value sets no limit. A
    connection string read from the environment does not count, since the code cannot show that it carries
    a timeout; when the timeout comes from `PGOPTIONS` or the database role
    (`ALTER ROLE ... SET statement_timeout`), add an exception. Not reported: options the rule cannot read
    (a parameter, an imported object, a helper call, a spread of either, a driver `type` from
    configuration) and a `pg` pool or client with a `connect` listener, which can set the timeout itself. Kysely and Drizzle take a `pg` pool, which is checked where it is
    built. Left out on purpose: boto3, the AWS SDK for Java, nodemailer and ImapFlow (their defaults
    already bound each wait) and mysql2 (no pool-wide query timeout exists). Allowed:
    `new Pool({ statement_timeout: 30_000 })`,
    `new S3Client({ requestHandler: { connectionTimeout: 5_000, requestTimeout: 30_000, throwOnRequestTimeout: true } })`.
  - `nitpicker/timeout-abandons-operation`: `Promise.race([operation(...), timeout])` where one
    entry is a timeout and a losing entry is a call that gets no abort signal. `Promise.race` settles
    with the first entry and never cancels the others, so when the timeout wins the operation keeps
    running, holds its connection or lock and repeats its side effect if the caller retries. A
    timeout entry is a timer that rejects: a `new Promise` whose executor passes its `reject`
    parameter to `setTimeout` (also `globalThis.setTimeout` or `window.setTimeout`), a call to a
    function of the same file that does nothing but wait and rejects (through such an executor, a
    `throw` after an awaited timer in an `async` function, or `Promise.reject`), an imported helper
    named `rejectAfter`, `rejectAfterTimeout`, `rejectOnTimeout`, `timeoutAfter` or `timeoutPromise`,
    a constant bound to one of these, and a `.then()`, `.catch()` or `.finally()` chain on one. A
    timer that only resolves (`new Promise((resolve) => setTimeout(resolve, ms))`, `setTimeout` from
    `node:timers/promises`, `once(AbortSignal.timeout(ms), 'abort')`) is a hedge or a sleep, not a
    timeout, and is not reported; it becomes one when a `.then()` on it throws or returns
    `Promise.reject(...)`. The race is `Promise.race` on the global `Promise`, also through
    `globalThis.Promise` or a constant (`const P = Promise`); `const { race } = Promise` is not
    recognized, since calling it unbound throws a `TypeError` before any race starts. The losing
    operation is each call among the other entries, looking through a `const` that holds the call,
    a `.then()` chain, both branches of a `? :`, the calls a `new Promise` executor makes, the
    callbacks of `Promise.resolve().then(...)`, and `Promise.all`, `allSettled`, `race` and `any`
    lists; a loser that is itself a timer is skipped. The call passes when an argument is, or
    resolves to, an object with a `signal`, `abortSignal` or `cancelToken` key (an object with a
    spread counts, since its keys are unknown), a value named `signal`, `controller`,
    `abortController`, `cancelToken` or `*Signal`, `x.signal`, `AbortSignal.timeout(...)`,
    `AbortSignal.any(...)` or `AbortSignal.abort(...)`; an argument named `options`, `opts`, `init`
    or `settings` is unknown and passes. A `timeout` key on an unknown function does not pass, since
    nothing says the callee stops on it. It also passes when the callee is a function of the same
    file that uses such a signal from its enclosing scope, or when `.abort()`, `.cancel()`,
    `.destroy()`, `.kill()`, `.terminate()` or `.dispose()` is called on the operation's receiver or
    one of its arguments anywhere in the function holding the race, or on anything in the timeout
    path: the `catch` or `finally` of a `try` around the race, a `.catch()`, `.then()` or
    `.finally()` callback on the race, or the timeout entry itself. A callee of the same file that
    has a signal parameter (by name, or typed `AbortSignal`) the call leaves out gets the second
    message, which names the parameter. HTTP client calls that `nitpicker/require-http-timeout`
    recognizes (`fetch`, `axios` and an `axios.create(...)` instance, `got` and a `got.extend(...)`
    instance, `http`/`https`) are left to that rule: without a timeout it reports them, so the code
    gets one finding, and with one (`axios.get(url, { timeout })`, `axios.create({ timeout })`, a
    project default) the call has its own deadline. A browser project's `fetch`, which that rule
    does not check outside server code, is checked here, also in server code. Allowed: create an `AbortController`, abort it in the timeout
    path and pass `{ signal: controller.signal }`, or pass `AbortSignal.timeout(ms)` to an API that
    takes `signal` and remove the race. Production source only: tests, stories and support files are
    not checked. Not recognized (so never reported): a race built from a spread or a computed array,
    an operation held in a parameter or a `let`, an inline async function, a timeout helper that is
    imported under another name, a timer that resolves with a sentinel the caller then checks
    (`sleep(ms).then(() => TIMEOUT)`), and a race on `Promise.any`. Whether a callee honours a signal
    it receives, and whether a losing call is pure (`parse(text)`), are not checked: a pure loser is
    reported like any other, and needs an exception. An intentional background task needs an
    exception for the rule with its paths and a reason.
  - `nitpicker/no-unsafe-deserialization`: `node-serialize`, `funcster` and `cryo` (they rebuild
    functions, also through `import x = require(...)` and `import()`), `v8.deserialize` (and the
    `v8.deserialize(v8.serialize(x))` copy, whose allowed form is `structuredClone(x)`),
    `vm.runInNewContext`, `runInThisContext`, `new vm.Script` and `compileFunction` with text that is
    not a string literal, js-yaml `DEFAULT_FULL_SCHEMA` (imported, destructured or re-exported), js-yaml
    3 `load`/`loadAll` without a `schema` (the installed major is read from the project), BSON
    `evalFunctions: true` and libxmljs `noent: true`. Allowed: `JSON.parse` checked against a schema,
    `yaml.load(text)` with the default schema in js-yaml 4, and `yaml.safeLoad(text)` in js-yaml 3.
- `nitpicker/require-abort-signal-forwarding` (production files): a function with an `AbortSignal` in scope (a parameter or
  local typed `AbortSignal`, in an enclosing function too) that awaits a call without giving it the signal, and an endless
  loop that never reads it. With types, an awaited call is reported when its resolved signature has an `AbortSignal`
  parameter that is not supplied, or an options parameter with a `signal` property (`sleep(ms, { signal })`, `fetch(url,
{ signal })`) that is missing, not an object literal with `signal` or a spread, or not passed. An endless loop
  (`while (true)`, `for (;;)`, `do ... while (true)`) that awaits and has no reference to the signal in its body is
  reported too; without types the loop check runs for a parameter named `signal` or `abortSignal`. Calls that are not
  awaited, calls with a spread argument, bounded loops and loops that read `signal.aborted`, call `throwIfAborted()`,
  pass the signal on, await a value derived from a request made with the signal (a reader of a `fetch(url, { signal })`
  response), or belong to a function that listens for the signal's `abort` event are not reported. Allowed forms: pass
  `{ signal }` on, test `!signal.aborted` in the loop condition.
- `nitpicker/no-use-after-await-when-disposed` (production files): an `async` method (or async arrow field) of a class whose
  `dispose`, `close`, `destroy` or `ngOnDestroy` sets a flag (`this._isDisposed = true`, `this.closed = true`,
  `this.destroyed = true`) that fires an event (`this._onDidStart.fire()`, `this.emitter.emit(...)`) or starts a timer or
  process (`setTimeout`, `setInterval`, `spawn`, `fork`, `createModel`, `createTerminal`, also as `window.setTimeout`,
  `cp.spawn` or `this.modelService.createModel`) after an `await` on the same path, with no read of the flag (or of a name with
  `dispos`, `destroy`, `closed`, `cancel`, `abort` or `unmount` in it, such as `token.isCancellationRequested`) between
  that `await` and the use. Plain field writes after the `await`, `_register` calls, an awaited `setTimeout` (the promise
  form), calls inside nested callbacks, methods only called from
  the constructor and classes whose teardown sets no flag are not reported. Allowed form: `if (this._isDisposed) return;`
  after the `await`, before the state change.
- `nitpicker/no-falsy-error-check` (production files): a caught or rejected value tested by truthiness, so a thrown
  `undefined`, `null`, `0` or `''` counts as no error. It reports `if (e)`, `if (!e)`, `e ? a : b`, `while (e)` and
  `!!e` (also `state?.error ? a : b`) for a
  `catch` clause variable and for the parameter of a `.catch(...)` handler or the second argument of `.then(...)` that has
  no type or is `unknown` or `any`, unless the branch reads a member of it (`e ? e.message : ...` guards a property read);
  `typeof e === 'object'` for those values without a `null` check, `instanceof` or `e &&` in the same function; and, with
  types, an `error` or `cause` property typed `unknown` (or a declared `any`) tested the same way or used as the left
  side of `||` (`props.error || state.error`). `e && e.code === 'X'`, `e instanceof Error`, `e !== undefined`, `??` and
  Node-style callbacks (`(err, data) => { if (err) ... }`) are not reported. Allowed forms: a separate presence flag,
  `!== undefined` when `undefined` means no error by contract, `'cause' in error`.
- `nitpicker/no-send-without-return` (production files): a branch that gives the final answer of its function and then lets
  the function go on to work that was meant for the runs without an answer (a second response, or the work the branch
  meant to refuse). Every way through the function is followed. The branch is an arm of an `if`, a `catch`, or the
  callback of an awaited `.catch(...)` or second argument of `.then(...)`: a `return` in that callback leaves only the
  callback. A final answer is a call on `res`, `response` or `reply` (a parameter of a function) that sends, such as
  `send`, `json`, `end`, `redirect`, `render` or `sendStatus`, also behind `status(...)`, `set(...)` and the like; a call of
  the continuation the function was given (`next`, `callback`, `cb`, `done`); or `reject(...)` of a `new Promise(...)`.
  Work is a call, an `await`, or a write that outlives the function, and it counts only when a run without an answer
  reaches it too. Not reported: logging, metrics, timers and clean-up after the answer; code in a `catch` or `finally`
  met later; code that a condition known from the branch rules out; work after an answer that every run gives; a check
  whether the answer is still open (`res.headersSent`, `ctx.response.sent`, or a flag that is switched next to the
  answer); and a success answer (`202`) with work and no second answer after it. When no second answer follows, these are
  not reported either: a flag that a listener switches once it is too late to answer
  (`if (!connected) reject(error)`), unless the function refuses its own request and does not ask for the flag again;
  a setting that only decides whether a failure is passed on (`if (options.throwError) done(error)` inside `if (error)`); and an
  other run that has already begun its response with `writeHead` or `write`. A loop over a list that is empty for the
  refused run is no work, and a run that was given no callback has nothing to answer. In a function with too many ways
  to follow, the later branches are left alone. Allowed forms: `return res.status(400).json(...)`, `return next()`, a
  `return;` after the call, an `else` around the rest, or a check of the result of the awaited `.catch(...)`.
- `nitpicker/no-error-response-without-status` (production files): a `catch` block of a request handler that answers
  with an error body and no status, so the failure is sent as `200 OK`: the caller's `response.ok` is true, a scheduler
  records the run as succeeded and nothing retries. Reported inside a `catch` (not in a function nested in it):
  `NextResponse.json(body)` (imported from `next/server`) or the global `Response.json(body)` with no second argument,
  or with an object literal that has no `status` and no spread; `json` or `send` on `res`, `response` or `reply` (a
  parameter of an enclosing function), also behind chained calls other than `status(...)`, `sendStatus(...)`,
  `code(...)` and `writeHead(...)`; and `c.json(body)` with one argument on the context parameter (`c`, `ctx`,
  `context`) of a file that imports `hono`. The parameter forms are not reported when the `catch` calls `status`,
  `sendStatus`, `code` or `writeHead`, assigns `status` or `statusCode`, or passes the response to another call
  (`fail(res, error)`), or when the function sets a status as a statement of its own. The body is an object literal with
  an `error`, `errors` or `err` property (not `null`, `false`, `undefined` or `[]`), no spread or computed key, and no
  outcome field of its own: `status`, `statusCode`, `code`, `success`, `ok`, `data`, `result`, `jsonrpc` or `id` next to
  the error means the project answers with an envelope or by a protocol and is not reported. A file that mentions
  GraphQL is skipped, because GraphQL over HTTP answers a failed operation with 200 and `errors`. Allowed forms:
  `NextResponse.json({ error }, { status: 500 })`, `res.status(500).json({ error })`, and a status written out when 200
  is meant, for example for a webhook sender that must not retry (`{ status: 200 }`).
- `nitpicker/no-utc-date-as-local-date` (production files): the calendar date cut out of `toISOString()`, which is the
  date in UTC, used as today's date for a person: for part of every day it is yesterday or tomorrow for them (already
  tomorrow in the evening in the Americas, still yesterday in the morning in Asia), so a date field opens on the wrong
  day and a record gets the wrong issue date. The expression is `<now>.toISOString()` followed by `.split('T')[0]`,
  `.slice(0, 10)`, `.substring(0, 10)` or `.substr(0, 10)`, where `<now>` is `new Date()`, `new Date(Date.now())` or a
  `const` initialized with one of them and never changed with `setTime` or a `setUTC...` method. It is reported only
  where its use makes it a date the person sees or enters, directly or through a `const` it initializes: inside the
  argument of `useState`, `useReducer`, `useForm` or `useFormik` (also in an object or array literal, a conditional, a
  `||` or `??`, or the lazy initializer `useState(() => ...)`); as `value`, `defaultValue`, `min` or `max` of a JSX
  element with `type="date"`; and as the value for a date that was not given, which is the right side of `||` or `??`
  whose left side is named `date` or ends in `Date` (`opts.issueDate || ...`). Not reported: a file name, log label,
  cache or partition key, sitemap date, a comparison, a plain object property, a parameter default, and a date that is
  not the current instant (`row.createdAt.toISOString().slice(0, 10)`, a date built with `Date.UTC`). Allowed forms:
  `new Intl.DateTimeFormat('en-CA').format(new Date())` (local `YYYY-MM-DD` in a browser or command line tool; with
  `timeZone` on a server) or `format(new Date(), 'yyyy-MM-dd')` of the date library in use.
- `nitpicker/no-placeholder-implementation` (production files): code that a comment calls a stand-in for the real work
  and that is one by its shape, so the stand-in ships: a fixed delay instead of a request, a constant instead of a
  query, an amount that is never converted. Both conditions are needed. The comment holds one of these phrases, in any
  letter case: "in a real app / application / implementation / scenario / world", "simulate (an / the) API / network /
  backend / server / HTTP / database / db", "simulate (a / the) request / delay / latency", "mock data / implementation
  / response for now", "placeholder implementation", "replace (this / it) with (a / the / your) real / actual", "for now
  (we) (just) return a dummy / mock / fake / hardcoded / placeholder / stub". The statement that ends on the comment's
  line, or the one that starts on the line after the comment (or after the comments that directly follow it, or after a
  comment on the opening line of the block), is a `return` of a literal or of an array or object literal that holds only
  literals, as a direct statement of a function body; a `const`, `let` or `var` initialized with a non-empty array or
  object literal that holds only literals; a bare `await` of `sleep(...)`, `delay(...)`, `wait(...)`, `setTimeout(...)`
  or `new Promise((resolve) => setTimeout(resolve, ...))`; an assignment or declaration whose value is one plain name
  (`convertedBalance = balance;`); or the comment is all a function body holds. Not reported: the comment alone, the
  code alone, "for now" on its own, a comment about someone else's behaviour ("in a real browser the event fires
  twice"), a `return` inside an `if` or a loop, a copied member (`config.domain`, `process.env.KEY`), and files whose
  path below the working directory has a `test`, `tests`, `__tests__`, `spec`, `stories`, `story`, `storybook`,
  `example`, `fixture`, `mock`, `__mocks__`, `seed`, `doc`, `documentation`, `template`, `demo`, `sample`, `e2e`,
  `playground`, `cypress` or `playwright` part (also in the plural). Allowed forms: do the real work, or throw an error
  that says the function is not implemented. Deleting the comment leaves the stand-in in place. The same check runs as
  `pmd/PlaceholderImplementation` on Java sources.
- `nitpicker/no-known-value-widening` (production files, type-aware): a `const` whose type TypeScript knows is not
  annotated with a wider type that throws that knowledge away, and a value whose type is known is not passed to an
  `unknown` type predicate. Reported: an annotation `Record<string, T>`, `Record<number, T>`, `Record<PropertyKey, T>`
  or `{ [key: string]: T }` on an object literal whose keys are all written out (no spread, no computed key), unless
  the variable later gets keys written, deleted or assigned (`deps['@effect/cli'] = 'latest'`, `Object.assign(deps,
extra)`) or is indexed with a key that is not a literal (`handlers[command]`), both of which need the open type, or
  is exported, where the annotation is the type other modules see; an
  annotation `unknown`, `object` or `{}` on a value whose type is known (not `any`, `unknown` or `never`; without the
  type checker, an object, array, string or number literal, a function, a class or `new`); and a call of a type
  predicate declared in the same file that takes one `unknown` parameter (`(value: unknown): value is User`) with an
  argument whose type is already assignable to the predicate's type, so the check can never fail. Not reported: an
  empty `{}` or `[]` that is filled later, a `Record` over a finite key union (`Record<'a' | 'b', T>`, `Record<Kind,
T>`), an annotation on `let`, a value that is `any` or `unknown` (`JSON.parse`, `await res.json()`), and a predicate
  call on a union it narrows. Allowed forms: let TypeScript infer the type, check it with `satisfies Record<string,
Handler>` instead, and call the predicate where the value arrives unparsed.
  Not reported: an annotation without which a later use of the value does not type check, and a
  dictionary whose keys are read through a `??`, `||` or conditional alias.
- Effect-TS idioms (production files), only where the nearest `package.json` with dependencies, or the root one,
  depends on `effect` or `@effect/schema`:
  - `nitpicker/effect-no-manual-error-tag`: a `_tag` comparison with a string, or a `switch` on `_tag`, inside a
    function passed to `Effect.catch`, `catchAll`, `catchIf`, `catchSome` or `catchAllDefect`. Allowed form:
    `Effect.catchTag("Tag", ...)` or `Effect.catchTags({ ... })`.
  - `nitpicker/effect-no-manual-tag-comparison`: the same `_tag` tests anywhere else (comparisons between two `_tag`
    values are not reported). Allowed forms: `Match.value(x).pipe(Match.tag(...), Match.exhaustive)`,
    `Predicate.isTagged(x, "Tag")`, or the `$match` and `$is` helpers of a `Data.taggedEnum`.
  - `nitpicker/effect-no-manual-tagged-construction`: an object literal with `_tag: "..."`, except a pattern
    passed to a `Match` function (`Match.when({ _tag: "Start" }, ...)`). Allowed form: the constructor of a
    `Schema.TaggedClass`, `Schema.TaggedError`, `Data.TaggedError`, `Data.TaggedClass` or `Data.taggedEnum` case.
  - `nitpicker/effect-no-service-constructor-imports`: a value import of `make<Name>` from a relative module that
    also provides `<Name>` through a `Layer` (the module mentions `Layer.` and the name `<Name>`), outside
    `*.test.*` and `*.spec.*` files. Allowed form: provide the Layer and `yield* <Name>`.
  - `nitpicker/effect-prefer-match`: a chain of ternaries that compares the same expression with one literal after
    another (`s === "a" ? A : s === "b" ? B : C`). Allowed form: `Match.value(s).pipe(Match.when("a", ...), ...)`.
- `nitpicker/require-readable-spacing` (production files, fixable): a blank line separates the structural steps of
  the code, when the project's own files mostly do (`typescript.blankLines`, measured: a file with at least three
  boundaries votes `padded` when 90% of them have a blank line; off by default). Reported
  where no blank line is: between the imports and the code after them; between top-level statements when one of them
  is a declaration (a function, class, interface, type, enum or namespace, or a binding that spans several lines);
  around a binding that spans several lines, in any block; before `if`, `for`, `while`, `do`, `switch`, `try` and
  `return`, unless the statement before it is a one-line `if` (a guard clause); and after a statement that ends with
  a block over several lines. Not reported: adjacent imports, a group of one-line `const`, `let` or `type` bindings
  at the top level (unless one has its own comment above it), the overload signatures of a function and its body,
  statements on one line, and declaration files. A comment above a statement belongs to it, so the blank line goes
  above the comment. `--fix` inserts the line and never removes one; Prettier keeps it. A project without a padded majority
  is `compact`, and the rule is off.
- Child processes the code waits for have a deadline (`nitpicker/require-process-timeout`, production
  files; test files have `nitpicker/require-test-process-timeout`). From `child_process`, `execa` and
  `cross-spawn`: `execSync`, `execFileSync`, `spawnSync`, `execaSync` and `execaCommandSync` need a
  positive `timeout` (also cross-spawn's `spawn.sync` and execa's `$.sync`); `exec` and `execFile` (with a
  callback, or through `promisify`, also declared inside a function or called at once) need a `timeout`
  or a `signal`; `execa`, `execaCommand`, `execaNode` and execa's template tags (`` $`cmd` ``,
  `` $({ timeout })`cmd` ``) need a `timeout`, `cancelSignal` or `signal` when the result is awaited or
  `.then`-ed; `spawn` and `fork` need a `timeout` or `signal` when the
  code waits for the child to end: an `'exit'` or `'close'` listener registered inside a
  `new Promise` executor, or `await once(child, 'exit')`. A child held in a variable that is passed
  elsewhere, returned or `kill()`-ed (a hand-made deadline) is not reported, nor are options from a
  parameter, a call result or an unknown spread. A long-running child that nothing waits for (a dev
  server, a worker) is not reported, and neither are module bindings made inside a function
  (`require` there, `await import()`), zx, or a child whose end is awaited through a helper or by
  reading its stream to the end. `stdio: 'inherit'` gets no pass: an interactive child still
  hangs the program. A program whose purpose is to run a child to completion, such as a build
  wrapper, takes an exception. The rule reads no types, so it behaves the same in the JavaScript
  preset.
- An option built from a list that can be empty is guarded (`nitpicker/no-unguarded-option-list`, production files).
  With an empty list a tool gets `--dir ''` or takes the next flag as the value, and most tools then fall back to
  their default (the working directory, every file) or reject the run. Reported: in the argument list of `spawn`,
  `spawnSync`, `execFile`, `execFileSync`, `fork` or execa, a flag (`-x`, `--name`) followed by `list.join(...)`,
  and an object with `files` and a configuration key (`rules`, `languageOptions`, `plugins`, `settings`,
  `linterOptions`, `processor`) that is pushed or put into an array with `files` taken from such a list (ESLint
  rejects an empty `files`). Only lists that the same function builds with `filter` or `flatMap` or from a file
  listing or glob are reported, and only when the join is the only read of the list, so a size check or any other
  use of it (a loop, a destructuring, a second join) keeps it from being reported. Not reported: lists from a
  parameter, literal lists, a `map` of a list, `--flag=${...}` in one argument, and a flag followed by a spread
  (`'--fix', ...files`), since the rule cannot tell a flag that takes a value from one that does not. The Java
  preset has the same rule as `pmd/UnguardedOptionList`.
- A list that grows with the project is not passed as process arguments (`nitpicker/no-growing-process-arguments`,
  production files). Linux limits one argument to 128 KiB and the command line to a few MiB, Windows the command
  line to 32,767 characters; past that the process does not start (`E2BIG`). Reported in the argument list of
  `spawn`, `spawnSync`, `execFile`, `execFileSync`, `fork` and execa (and in the `${...}` parts of an `exec` or
  `execSync` command): a spread of a file listing or glob result (`readdirSync`, `readdir`, `glob`, `globSync`,
  `fast-glob`, `globby`, `glob.sync`, a `readdir` on `fs` or `fs/promises`, also through `filter`, `map`, `flatMap`,
  `sort`, `concat`, `Array.from` or a `const`), and one argument that joins such a list or joins any list that is
  not a literal with `path.delimiter` (a class path or a path list). An array literal joined with `path.delimiter`
  is reported only when it spreads a listing. Not reported: lists the rule cannot trace to a listing
  (`...changedFiles` from a parameter), a `slice` of a listing, chunks, literal lists, the list in `env`
  (`CLASSPATH`) and an `@args` file. The Java preset reports the class-path form as `pmd/GrowingProcessArguments`.
- A subprocess deadline stops the work, not only a wrapper around it (`nitpicker/no-wrapper-only-timeout`,
  production files). A `timeout`, `signal` or `cancelSignal` kills only the process that was started; when that is a
  shell, a launcher or a script, the real work runs in its child and keeps running after the call returns. Reported:
  a `child_process` or execa call with such a deadline whose command is a launcher (`npx`, `npm`, `yarn` or `pnpm`
  running a script (`run`, `exec`, `dlx`, `test`, `start` and the like), `gradlew.bat`, `mvnw.cmd`, `cmd`,
  `powershell`, `pwsh`, a `.sh`, `.bat`, `.cmd` or `.ps1` file, or `sh`, `bash`, `zsh`,
  `dash` or `ksh` running a script file or a `-c` script that is itself compound or a launcher), an `exec`/`execSync`
  command string that starts with one or holds a list, a pipe or a background job (`cd app && make`), or a
  `shell: true` command with one. Not reported: plain executables (`git`, `node`, `java`), a single command in
  `sh -c` or `exec` (POSIX shells run it in place), execa's `execaCommand` (no shell), options from a parameter or a
  spread, and a call with `detached: true` in a function that kills the group (`process.kill(-child.pid)`,
  `taskkill`, `tree-kill`). The Java preset has the same rule as `pmd/DestroyLeavesDescendants`.
- Tool output is not cut to its start in an error (`nitpicker/no-head-cut-error-output`,
  production files). Reported: `text.slice(0, n)`, `substring(0, n)` or `substr(0, n)` of a value named for output
  (`stderr`, `stdout`, `stack`, `stackTrace`, `errorOutput`, or a name ending in one of them, such
  as `buildStderr` or `error.stack`; also through `toString()`, `trim()` or `String(...)`) when the cut text goes,
  directly or through a template, a `+`, a ternary, an object property or a `const`, into `new XError(...)` or
  `XError(...)`, a `throw`, `reject(...)`, `fail(...)`, or a `.error(...)` or `.fatal(...)` log call. Build tools,
  compilers and test runners print the cause at the end, so the kept part is the banner. Not
  reported: cuts that keep the end (`slice(-4000)`, `substring(start)`), an error that also holds such a cut (start
  and end with a marker between them), cuts of other text (titles, previews, hashes), cuts to a literal length under
  40 and cuts that go elsewhere. Cuts that
  can split a character are `nitpicker/no-surrogate-splitting-cut`. The Java preset has the same rule as
  `pmd/HeadCutErrorOutput`.
- The TypeScript compiler API is given the real file name of its input (`nitpicker/require-compiler-file-name`,
  production files). Reported: `ts.transpileModule` without `fileName` in its options (or with a string literal),
  `ts.transpile` without a file name argument (or a literal), `ts.createSourceFile` and
  `ts.createLanguageServiceSourceFile` with a literal file name, when the enclosing function has a parameter or local
  named for a file name or path (`fileName`, `filename`, `file`, `path`, `filePath`, also with a one-letter prefix such
  as `pFileName`). Without the name the compiler treats every input as the same file: relative imports resolve against
  it (a file importing `./module` imports itself) and the extension picks TSX or the module format. Not reported: a
  function with no file name to pass, options from a variable, a spread or a computed key, a name that is the
  `node:path` module (`import` or `require`), a parameter typed `File`, a `ts` that is not the `typescript` module (a
  parameter or local of that name), Babel, esbuild and SWC (not covered yet). `typescript` is found through `import`,
  `import ts = require(...)`, `require` anywhere in the file, and destructuring of it.
- A package.json field that npm accepts in several shapes is not read as only one of them
  (`nitpicker/no-single-shape-manifest-field`, production files). Reported: a list member (`includes`, `map`,
  `filter`, `forEach`, `some`, `every`, `find`, `reduce`, `flatMap`, `join`, `push`, `indexOf`, `length`) of
  `bundleDependencies` or `bundledDependencies` (a list or `true`) or `workspaces` (a list or an object with
  `packages`), `.packages` of `workspaces`, or a list method of `man` (a string or a list), read from a value
  named `manifest`, `pkg`, `packageJson` (or ending in `Manifest` or `PackageJson`), from `JSON.parse` of a read of a
  `package.json` file, or typed `PackageJson`, also through a variable, a destructured name
  (`const { bundleDependencies } = pkg`) or `a || b` / `a ?? []`. A manifest in the other shape throws
  `includes is not a function` or reads `undefined`. Not reported: code in the same function that checks the value
  (`Array.isArray`, `typeof`, `instanceof`, `in`, a comparison with `true` or `false`, a call named `is...`, `has...`,
  `assert...` or `ensure...` on it, or an assignment to the field), `workspaces?.packages ?? workspaces`, a manifest
  whose declared type lists the field as an array, and other values. `bin`, `browser`, `exports` and `directories`
  are not covered yet.
- A project staged in a temporary folder keeps the `node_modules` of its parent folders
  (`nitpicker/require-staged-parent-node-modules`, production files). Reported: a `mkdtemp` or `mkdtempSync` folder
  that receives the entries of another folder (`symlink`, `cp` or `copyFile` in a `for...of` or `forEach`/`map` over
  `readdir` of it) when, in the same function, a `tsconfig*.json` is written into it, or it follows `--tsconfig`, `-p`
  or `--project` of a spawn call, or it is the `cwd` of a `spawn`, `exec`, `execFile`, `fork` or `execa` call that
  starts a module-resolving tool (`tsc`, `eslint`, `oxlint`, `tsgolint`, `node`, `vite`, `webpack`, `rollup`, `esbuild`,
  `jest`, `vitest`, or `npx` of one of them; a tool that is not a string literal is not known; `npm pack`, `tar` and
  `git` are not).
  Module resolution in the copy walks up from the temporary folder, so packages in a parent `node_modules` (a hoisted
  workspace) are not found. Not reported: a function (or one of its callers in the file) that mentions `node_modules`,
  `NODE_PATH`, `typeRoots`, `paths` or `--preserve-symlinks`, a `package.json` written alone, and a copy that is only
  read.
- A tsconfig that extends another and is written to a temporary folder sets `typeRoots`
  (`nitpicker/require-moved-tsconfig-type-roots`, production files). Reported: an object literal with an `extends` key,
  serialized with `JSON.stringify` and written with `writeFile` or `writeFileSync` under `os.tmpdir()` or a `mkdtemp`
  folder (followed through `const` variables and `path.join`) as a file named `tsconfig*.json`, whose `compilerOptions`
  has no `typeRoots` or `types` key or is missing. TypeScript derives the default `typeRoots` from the folder of the
  config it opens, so from a temporary folder the project's `node_modules/@types` are not found. Not reported: a
  `typeRoots` or `types` key, a spread or a `compilerOptions` value that is not an object literal, an `extends` that
  is a literal starting with `./`, an object assigned to or passed to `Object.assign` later, other file names
  (`.eslintrc.json`), text written as it is, and folders outside the temporary directory.
- A tool's config file is not looked up in one folder only (`nitpicker/no-single-folder-config-lookup`, production
  files). Reported: `existsSync`, `statSync`, `accessSync`, `stat`, `access`, `pathExists` or a `readFileSync` or
  `readFile` in a `try` of `path.join(directory, name)` where the name is a fixed config file that the tool itself
  searches for in the parent folders too (`tsconfig.json`, `jsconfig.json`, `.eslintrc*`, `eslint.config.*`,
  `babel.config.*`, `.babelrc*`, `.prettierrc*`, `prettier.config.*`, `pyproject.toml`, `.editorconfig`), when a
  missing file leads to a default: a ternary or `if` whose absent branch (or the `return` after an `if` that returns
  the found file) is a file-name string, a non-empty object literal, a constant in upper case or a `default...`
  value, or a `catch` that returns one; or that yields `undefined`, `null` or `false` while a same-file caller reads
  it as `lookup(...) ?? default` or `|| default`. A package covered by a config in a parent folder gets the default
  instead. Other strings, empty `{}` or `[]` and a result nobody defaults are not reported. Not reported: other names (`package.json`, lockfiles, `.git`), a directory
  named for the repository root, and a function or a same-file caller that walks the parent folders (`dirname`,
  `'..'`, `findUp`, `escalade`, or a helper named for ancestors, nearest or covering configs).
- One failing input does not discard a whole batch (`nitpicker/no-all-or-nothing-batch`, production files).
  Reported: `return`ed or stored `Promise.all(files.map(callback))` where the list is file paths (the result of
  `readdir`, `glob`, `fastGlob` or `globby`, or a value named `files`, `paths`, `filePaths`, `fileNames`, `modules`,
  `projects` or `packages`) and the callback (inline, or a function of the same file) calls `readFile`,
  `readFileSync`, `JSON.parse` or the `parse` of an imported YAML, TOML, JSON5 or JavaScript parser (`yaml`,
  `js-yaml`, `toml`, `@iarna/toml`, `smol-toml`, `json5`, `acorn`, `espree`, `esprima`, `@babel/parser`,
  `@typescript-eslint/parser`, `@typescript-eslint/typescript-estree`) outside a `try` with a `catch` and without
  `.catch(...)`. One unreadable or unparsable file rejects the call and loses every finished result. Not reported:
  other `parse` calls (`Date.parse`, `url.parse`, `path.parse`, `schema.parse`), loops (`for...of`, `forEach`) and
  `map` over a variable that is not a file list, Java (`pmd/AllOrNothingBatch`), `Promise.allSettled`, callbacks that catch per input, a `Promise.all` inside a `try`, results that are not
  collected, other collections and `throw` statements.
- Keywords of a programming language are not matched with a regular expression over raw source text
  (`nitpicker/no-keyword-regex-over-source`, production files). Reported: a regex (literal or `new RegExp` with a
  literal pattern, also held in a `const`) whose pattern has a keyword (`case`, `import`, `class`, `require`,
  `function`, `return` and similar) between word boundaries or followed by `\s` or `\(`, used with `match`,
  `matchAll`, `replace`, `replaceAll`, `split`, `search`, `test` or `exec` on a variable named `source`,
  `sourceText`, `sourceCode` or `sourceContent`, or on text read from a file whose literal name ends in a source
  extension (`.java`, `.ts`, `.js`, `.py`, `.kt`, `.go`; also the last literal segment of `path.join(dir, 'A.java')`).
  Comments, strings and text blocks match as well ("in this case" matches `case`). Not reported: other text, a
  function that calls a masking helper (a name with `strip`, `mask` or `blank` followed by `Comment`, `String` or
  `Literal`, `removeComments`, `tokenize`, `lex...`), a subject that comes from a call named `strip...`, `mask...`,
  `blank...` or `parse...` (not `JSON.parse`), a `source` parameter of a function whose same-file calls all pass such
  a value, and keywords that are not between word boundaries. A `parse` call elsewhere in the function (`JSON.parse`) hides nothing. The Java
  preset has the same rule as `pmd/KeywordRegexOverSource`.
- A tree-sitter field name must exist in the grammar (`nitpicker/no-unknown-tree-sitter-field`, production files).
  Reported: in a module that imports `web-tree-sitter` or `tree-sitter`, a constant field name in
  `childForFieldName("x")`, `childrenForFieldName("x")` or `cursor.currentFieldName === "x"` that no node type of the
  grammar defines. The grammar comes from the `node-types.json` of the grammar package (`tree-sitter-java`, found
  through the module's imports, a `tree-sitter-java.wasm` name or the nearest `package.json`) resolved from the linted
  file; it is read from `src/` and from `src/` of the package's direct subfolders (`typescript/src`, `tsx/src`), and the
  fields of all of them count. Where the node type is known from `node.type === "t"` (or `nodeType`), the field is
  checked against the fields of type `t` only: inside an `if`, a ternary or `&&`, in a `case "t":` of
  `switch (node.type)` (cases that fall through are all allowed), and after an early exit
  `if (node.type !== "t") return;` in the same block. A cursor lookup is narrowed the same way
  (`c.nodeType === "t" && c.currentFieldName === "x"`). The narrowing is dropped when the receiver is assigned between
  the check and the lookup. A field name that does not exist is not an error in the API, it is an empty answer. Not reported: field names
  from variables, modules for which no `node-types.json` can be found.
- A tree walked with tree-sitter decides what an error node does (`nitpicker/require-tree-sitter-error-check`,
  production files). Reported: in a module that imports `web-tree-sitter` or `tree-sitter`, a function that indexes
  `children` or `namedChildren` (`node.children[0]`), maps them with a callback that reads the structure of each child,
  or chains a member access directly on `childForFieldName(...)` (no `?.`), when neither the function nor a function in
  the same file that calls or references it mentions `hasError`, `isError`, `isMissing` or the type `"ERROR"`. A parser
  that recovers from errors puts an error node in place of any expected child, and the rest of the tree looks normal.
  Exported functions are reported too: only a check in the function itself or in a same-file caller counts, an export
  or a mention at the top level of the file does not (a top-level mention counts only when the top level of the file
  has a check). Not reported: `?.` access, text-only reads,
  and a walk over a value whose declared type is not a parser node: a type of the project that declares its own
  `children` and none of the parser's members (a plain `type: string` counts as one), or a type from a package other
  than tree-sitter. The type is followed through named, default and namespace imports, re-exports and `export *`.
- A positional element is tested before use in plain JavaScript (`nitpicker/no-unchecked-positional-element`,
  `.js`, `.mjs` and `.cjs` files without `@ts-check`). Reported: an element taken by position from an array that is a
  property of a parameter (`({ children: [first] }) => ...`, or a `map`/`flatMap`/`forEach`/`filter` callback
  `([, second]) => ...` over a member of a parameter) and passed to a call or read with `.` without a default and
  without any test of it (`=== undefined`, `if`, `?.`, `??`, `&&`). A declaration `const [first] = param.items;` (the
  array a member chain of a parameter, no computed member) is checked the same way, and so is an element that a `map`
  callback returns untested when the mapped list is kept in a `const` (also spread into an array literal) and a later
  `map`/`forEach`/`filter` callback over it passes its parameter to a call or reads it with `.` untested. A pattern
  with two or more elements (`[start, end]`, `([key, value]) =>`) has its shape by construction and is not reported,
  except `const [a, b] = param.children` (also `namedChildren`, `childNodes`), whose length the function does not
  control. A pattern with a default (`{ paths: [b] } = {}`, `[first = x]`) is not reported. TypeScript reports this with
  `noUncheckedIndexedAccess`; plain JavaScript has nothing. Not reported: `Object.entries` pairs, regular expression
  results, tuples documented in the function's comment, literal arrays.
- A finished child process is not judged by text on its standard error (`nitpicker/no-stderr-as-failure`,
  production files). Reported: an `if` or a ternary whose test (alone, or as one side of `||`) checks that the
  standard error is not empty (`stderr`, `stderr.length`, `stderr.length > 0`, `stderr !== ''`, also through
  `toString()`, `trim()` or `String(...)`) and whose branch throws, calls `reject` (`Promise.reject` included) or
  calls `process.exit` with a non-zero code. The text must come from a subprocess: the `stderr` of a `spawnSync` or
  execa result (held in a `const` or read inline), a `stderr` destructured from one or from an awaited `promisify`-ed
  `exec`/`execFile`, or the third parameter of an `exec`/`execFile` callback. Not reported: a test joined with `&&`
  (`status !== 0 && stderr`), a search for a specific text (`stderr.includes('fatal')`), a branch that only logs, a
  child's `stderr` stream (`child.stderr`) and `process.stderr`. Standard error carries warnings and notices too
  (the JVM's `Picked up JAVA_TOOL_OPTIONS`, Node.js deprecation warnings), so decide by the exit status and keep
  standard error for the message. The Java preset has the same rule as `pmd/StderrAsFailure`.
- A `spawnSync` result is not judged by its `status` alone (`nitpicker/no-status-only-spawn-check`, production
  files). `spawnSync` (also cross-spawn's `spawn.sync`) does not throw when the child could not start, ran past its
  timeout, wrote more than `maxBuffer` or was killed by a signal: it returns `status: null` with `error` or `signal`
  set. Reported when the code reads neither `error` nor `signal` of the result and passes `status` to `process.exit`
  or `process.exitCode` (`null` exits with 0), puts it in a message (a template or a `+` with text: "exited with
  null"), or tests it so that `null` lands with exit code 0 (`status > 0`, `if (status)`, `!status`). The same holds
  for execa with `reject: false` and its `exitCode`, unless the code reads `failed`, `signal`, `timedOut`,
  `isTerminated`, `isCanceled`, `killed` or `cause`. Not reported: `status !== 0` and `status === 0` (null counts as a
  failure), a check of `status` against `null` or `undefined`, `status ?? 1`, and a result passed whole to a helper.
  The allowed form handles `result.error` and `result.signal` first.
- Output that grows with the project is not read through a fixed-size buffer
  (`nitpicker/no-buffered-growing-output`, production files). `execSync`, `execFileSync`, `spawnSync`, `exec` and
  `execFile` (with a callback or through `promisify`) and the buffered `execa` calls keep the whole output in memory, up
  to `maxBuffer` (1 MiB in Node.js, 100,000,000 bytes in execa); past it the child is killed and the call fails with
  `ENOBUFS`. Reported when the output is read (the returned text, `.stdout`, `.output` or `.all` of the result, a
  destructured `stdout`, or the callback's second parameter) and either the command's output grows with the project
  (`git ls-files`, `ls-tree -r`, `diff`, `log`, `rev-list`, `status` and `grep`; `find`, `rg`, `du`, `tree`, `npm ls`,
  `ls -R` and `grep -r`) while `maxBuffer` is left out or a constant, or `maxBuffer` is a constant and the output is
  parsed whole (`JSON.parse`, `split`). Not reported: output that is ignored or not piped (`stdio: 'inherit'` or
  `'ignore'`, `stdio` from a variable), execa's `buffer: false`, `maxBuffer: Infinity` or a computed size, options
  from a parameter or a spread, bounded forms (`git log -1`, `-n`, `--max-count`, `--max-parents`, `git diff --quiet`,
  `--shortstat`, `rev-list --count`, `-q`, `--version`, `--help`, `du -s`, `find -maxdepth 0`, single files after
  `--`), argument lists with a spread, and shell commands with a pipe, a
  redirection or a list (`git log | head -5`). Allowed forms: `spawn` with the output read as a stream, `stdio` set
  to a file descriptor, or a tool that writes its report to a file.
- A list that grows with the input is not turned into one string before it is written or after it is read
  (`nitpicker/no-whole-list-json-text`, production files). A string holds at most about 512 million characters: past
  that `JSON.stringify` and `join` throw `RangeError: Invalid string length` and the output is lost exactly when it is
  largest, and below it the process holds the whole text next to the objects (500 MB of JSON for 360,000 findings
  peaks at 2.0 GB, against 0.45 GB read one record per line). Reported: `JSON.stringify(x)` or `x.join(...)` whose
  result (alone, in a template or a `+`, or through a `const`) is the data of `writeFileSync`, `writeFile`,
  `appendFileSync`, `appendFile`, `writeSync` or a `.write(...)` call, when `x` is a list that grows with the input: a
  name or field whose last word is `findings`, `results`, `files`, `rows`, `entries`, `items`, `records`, `issues`,
  `diagnostics`, `violations`, `lines` or `paths`, an empty array filled with `push` in a loop, an object or array
  that holds one of those, or `map`, `filter`, `flatMap`, `sort` and the like of one; and
  `JSON.parse(readFileSync(...))` (or an awaited `readFile`) whose result is read through such a field. Not reported:
  a value of fixed shape (a summary, a config, a `const` set to an object literal or a string), a list cut with
  `slice` first, and an array literal of fixed items. Write one element per line (JSON Lines) or in batches, and read
  the file back line by line.
  A list cut with `slice(0, N)` to a fixed length, and what is built from it, is bounded.
- A list that grows with the input is not mapped into a new array only to be walked once
  (`nitpicker/no-mapped-copy-for-single-pass`, production files). The copy and every object in it stay alive next to
  the original until the walk ends, long enough to reach the old generation: with 360,000 findings each report file
  added 100 to 300 MB to the process. Reported: `list.map(...)`, `list.filter(...)`, `list.flatMap(...)` or
  `[...list]` passed straight to a function of the same file whose parameter is read exactly once, as the source of a
  `for...of` loop, in `yield*` or in `Readable.from`, when `list` grows with the input (the same lists as
  `nitpicker/no-whole-list-json-text`). Not reported: a copy that is stored, sorted, read twice or returned, a
  parameter walked inside another loop or callback, a list cut with `slice` first, and functions from other files. Map
  each item as it is consumed: a generator over the list, or the mapping inside the loop.
- A long-running Go-built server or checker is started with a collector setting
  (`nitpicker/require-go-collector-setting`, production files). With Go's default `GOGC=100` the heap grows to twice
  its live size before each collection, which is gigabytes for a server that keeps a whole program in memory (the
  TypeScript 7 API server peaked at 4.6 GB with a live heap of 3.0 to 3.6 GB, and at 4.2 GB with `GOGC=50`, same wall
  time). Reported: `spawn`, `spawnSync`, `execFile`, `execFileSync` and execa calls whose command is `tsgo`,
  `tsgolint` or `gopls` (a literal, a path ending in one of them or in the `@typescript/native-preview` package, or a
  binding named like `tsgoPath`), or whose arguments include `--api` while the command is a binding or a `tsc` path,
  when the options pass no `env`, or an `env` object without `GOGC` or `GOMEMLIMIT` (`env: process.env`, a spread of
  `process.env` alone or a key set to `undefined` does not count). Not reported: `--version` and `--help` runs,
  options or an `env` the rule cannot read (a parameter, another spread). Pass `env: { ...process.env, GOGC:
process.env.GOGC ?? '50' }`.
- JVMs started in a loop or pool get a heap goal next to their heap ceiling (`nitpicker/require-jvm-heap-goal`,
  production files). A ceiling is not a size: with the default throughput goal a JVM grows its heap toward `-Xmx` or
  `-XX:MaxRAMPercentage` instead of collecting, and does not give it back, so several at once hold far more than their
  live data (4.0 GB for about 1.6 GB of live data on a 15 GB machine). Reported: `spawn`, `spawnSync`, `execFile`,
  `execFileSync` and execa calls on `java` (a literal or a path ending in `java` or `java.exe`, or a binding named
  like `javaPath`) whose argument array sets `-Xmx`, `-XX:MaxRAMPercentage=` or `-XX:MaxRAM=` and none of
  `-XX:GCTimeRatio=`, `-XX:SoftMaxHeapSize=` or `-XX:MaxHeapFreeRatio=`, and any child whose `env` sets such a ceiling
  without a goal in `JAVA_TOOL_OPTIONS`, `JDK_JAVA_OPTIONS` or `_JAVA_OPTIONS`, when the call sits in a loop, in a
  callback given to `map`, `forEach`, `flatMap`, `Promise.all`, `pMap`, `mapLimit` or a `limit` function, or in a
  function of the same file called from one. Not reported: a JVM started once per run, argument arrays with a spread
  (arguments from user configuration), and arrays with an element the rule cannot read whose name looks like a flag
  (`goalFlag`, `jvmArgs`); the ceiling and the goal count together across the arguments and the options variables. Add
  `-XX:GCTimeRatio=4` (or `-XX:SoftMaxHeapSize` with ZGC) next to the ceiling.
- A whole file list that grows with the project is not handed to one type-aware run
  (`nitpicker/no-unbatched-heavy-run`, production files). A type-aware linter or compiler builds one program over
  every file it gets, so its memory grows with the project: 5.4 GB for a 4,400-file web app, against under 2 GB for
  runs of at most 500 files with identical findings. Reported: a spread of a function parameter named like a file list
  (`files`, `paths`, `allProjectFiles`) or of a file listing or glob result (as in
  `nitpicker/no-growing-process-arguments`) in the argument array of `spawn`, `spawnSync`, `execFile`, `execFileSync`
  or execa, when the command is `tsc`, `tsgo`, `tsgolint` or `vue-tsc` or the arguments include `--type-aware`,
  `--type-check` or `--typecheck`, and the call does not sit in a loop, in a callback given to `map`, `forEach`,
  `Promise.all` or a pool, or in a function of the same file called from one. Not reported: lists cut with `slice`,
  literal lists and other commands. Split the list into bounded batches and run once per batch; splitting only by
  command line length does not bound memory.
- A function does not wait for a child process after in-process work the child does not read
  (`nitpicker/no-child-wait-after-local-work`, production files). V8 does not give back the pages the in-process work
  grew, so the parent sits at its high-water mark while the child runs and the machine holds both peaks at once (a
  runner at 1.6 GB, 250 MB of it live, next to a 4.4 GB type-checker server; running the server first took the peak
  from 6.72 GB to 5.49 GB with identical findings). Reported: in one function body, a `const` set from a call (awaited
  or not) that starts a child process (`spawn`, `spawnSync`, `execFile`, `exec`, `fork`, execa and the like, directly
  or in the body of a function of the same file) after a `const` set from a plain function call (not a method such as
  `path.join` or `process.cwd`) that does not, when the child statement does not read the earlier binding and both
  bindings are later put together in one array literal (`[...local, ...typed]`). Not reported: a child step that reads
  the earlier result, results used apart or only gathered in an object, and two child steps. Run the child step first
  and the in-process step after it.
- A second TypeScript program is not built while the first is still in use
  (`nitpicker/no-overlapping-typescript-programs`, production files). A program holds its syntax trees, binder symbols
  and checker caches; while a binding still reads it, a full collection cannot free it, so the process needs room for
  both, and on a machine with less memory than the heap limit it is killed. Reported: a call to `createProgram`,
  `createWatchProgram`, `createLanguageService` or `createSemanticDiagnosticsBuilderProgram` imported from
  `typescript` (namespace, default or named import) when an earlier such call in the same function was bound to a
  variable that is read after it, before that variable is reassigned, directly or through a `const` set from its
  `getTypeChecker()`. Not reported: a first program last read before the second build, builds in separate functions,
  and functions of the same name from other packages. Read what you need from the first program before building the
  second, or build each in its own function that returns plain data.
- A long-lived map does not get one entry per loop item that is only read for that item
  (`nitpicker/no-per-item-cache-growth`, production files, a broad rule). Each item adds an entry used only while that
  item is processed, but the map lives as long as its owner, so memory grows with the number of items instead of
  staying at the size of one (0.8 GB of token lists in one typed lint run). A `WeakMap` does not help when its keys
  stay reachable from the same long-lived owner. Reported: `cache.set(key, value)` inside a `for...of` or `for...in`
  loop, where `cache` is a module-level `const` or a class field initialised to an empty `new Map()` or `new
WeakMap()`, `key` reads the loop variable, a `cache.get(...)` with the same key follows in the same iteration, and
  every other use of the map is inside that loop and none of them is `delete` or `clear`. Not reported: a map read or
  handed on outside the loop (a lookup table), exported, reassigned or returned, a function-local map, and a loop over
  an array literal. The cost only matters when the loop is long and the cached value is large; keep the value in a
  local of the loop body, or delete the entry once the item is done.
- A function called from a loop or from many places does not scan an unchanging collection for its parameter
  (`nitpicker/no-scan-per-call-over-fixed-collection`, production files). Each call walks every element, so the
  calls together cost the number of calls times the size of the collection, where an index built once answers each
  call at once. Reported: `find`, `findIndex`, `findLast`, `findLastIndex`, `some` or `filter` with a
  one-parameter callback that compares (`===`, `==`) a side reading the element with a side reading a parameter of the
  enclosing function, and a `for...of` whose body returns from an `if` with such a test, over a class field that only
  the constructor sets or changes (or its `values()`, `keys()`, `entries()`), or over a module-level `const` that is
  not exported and never changed; the enclosing function or method is called from a loop or an iteration callback, or
  from three or more places in the file. Not reported: a scan that itself runs in a loop (another rule covers it), a
  collection changed outside the constructor, a collection written out in the source (an array or object literal, or
  `new Map` or `new Set` of an array literal), and a test against a constant. Build a `Map` from the compared value to
  the element where the collection is filled and look the parameter up in it.
- A cache is not created again on every pass of a loop when nothing it is built from depends on the pass
  (`nitpicker/no-cache-per-inner-unit`, production files). Each pass then starts with an empty cache and works out the
  same answers again (per class of a file where the answers hold for the whole file). Reported: a `const` set to
  `new SomethingCache(...)` (a class named `...Cache`, `...Caches`, `...Memo`, `...Memoizer` or `...Shared`) with at
  least one argument, inside a loop body or an iteration callback, when no argument calls anything or reads the loop
  variable, the callback parameters or a variable the pass declares, assigns or updates, and the cache is only used
  through its own members (`cache.get(...)`; never passed, stored, returned or captured). Create it once before the
  loop, or once per enclosing unit, and share it.
- A z3 solver created for one check is released after it
  (`nitpicker/no-unreleased-solver`, production files). z3-solver frees a solver's WebAssembly memory only when its
  JavaScript object is garbage collected; a worker with a small JavaScript heap rarely collects, so every solver it
  made stays in native memory, which does not shrink. Reported: a `const` set to `new ctx.Solver()`,
  `new ctx.Optimize()` or `new ctx.Fixedpoint()` that is only used through its own members and is not released
  (`release()` or `delete()`) in a `finally`, or before each `return` and at the end of its block, in a loop body, a
  callback given to `map`, `forEach`, `flatMap`, `Promise.all` or a `limit` function, a listener given to `on`, `once`
  or `addEventListener` (or assigned to `onmessage`), or a function of the same file called from one. Not reported: a
  solver kept in a field or a module cache, returned, or passed to another function. Call `release()` in a `finally`
  after the check.
- A whole-project parse is not kept alive while the same files are read again
  (`nitpicker/no-parse-held-across-project-read`, production files). A local built by `files.map` or `files.flatMap`
  with a `parse*`, `read*` or `JSON.parse` call per item stays reachable until the function ends, so a second
  whole-project read below it (a `parse*`, `read*`, `load*`, `scan*`, `exec*` or `spawn*` call that is given the same
  file list) adds its peak on top of the parse's. Reported: that local, when the second call does not use it and
  nothing reads it from the second call on. Not reported: a second read that needs the parse, a different file list, or
  a literal list. Move the parse and the facts taken from it into their own function and run the second read after
  it returns.
- A whole tool package is not loaded to use one member that ships as its own package
  (`nitpicker/no-aggregate-package-for-one-member`, production files). `typescript-eslint` loads its parser, its
  plugin and every rule definition; loading it to use only the parser costs about 0.5 CPU seconds more than
  `@typescript-eslint/parser`, once per project in a monorepo run. Reported: `require`, a `createRequire(...)`
  function, `await import(...)` and a static `import` of `typescript-eslint` whose result is used only through
  `parser` (load `@typescript-eslint/parser`) or only through `plugin` (load `@typescript-eslint/eslint-plugin`): read
  as a member of the call, destructured, imported by name, or a binding read only through that member. Not reported:
  two or more members used, a binding used whole, and type-only imports. Load the member's package, resolved from the
  location of the aggregate package when it is not a direct dependency.
- Waits without a timeout (`pmd/UnboundedWait`, `unbounded-wait`, `pmd/ReactorBlockWithoutTimeout` in the JVM and
  Python presets) have no TypeScript or JavaScript counterpart: nothing blocks a thread on a promise, and a promise
  that never settles is a missing deadline for `await`, which `nitpicker/require-client-timeout` and
  `nitpicker/require-process-timeout` cover where the call is made.
- Time values in one unit meet only values in the same unit (`nitpicker/time-unit-mismatch`, production
  files). Units come from the API (`Date.now()`, `getTime()`, `Date.parse`, `Date.UTC` and `performance.now()`
  in milliseconds, `process.uptime()` in seconds, `process.hrtime.bigint()` in nanoseconds, the JWT claims
  `exp`, `iat`, `nbf` and `auth_time` in seconds) and from name suffixes (`Ms`, `Millis`, `Milliseconds`,
  `Seconds`, `Secs`, `Nanos`, `Micros`, `Minutes`, in camel case, `snake_case` or `UPPER_CASE`; a ratio
  such as `MS_PER_SECOND` has no unit). A `const` takes the unit of its initializer, and `* 1000`, `/ 1000`
  (also through a unit-less `const`), `Math.floor` and the like convert or keep it. Reported: a `+`, `-` or
  comparison of two units; a variable, property, class field, default or destructured name in one unit that
  gets a value in another; an argument of one unit where the call takes another (`setTimeout` and
  `setInterval` delays, `node:timers/promises` `setTimeout`, `AbortSignal.timeout`, `new Date(epochMs)`,
  a function of the same file, or, with type information, any function whose parameter is named with a
  unit); and an epoch time cut to 32 bits (`| 0`, `>> 0`, `<< 0`, `>>> 0`, `^ 0`, `~~`). The message names both units,
  the factor and the conversion. A name with the wrong unit is fixed by renaming it. The same rule runs as
  `time-unit-mismatch` (Python), `pmd/MixedTimeUnits` and `pmd/EpochNarrowedToInt` (Java) and
  `kotlin-source/TimeUnitMismatch` (Kotlin).
- Named exports list their names: no `export *`, which makes every internal export of a feature's
  `index.ts` public (`export { name } from './domain/x.js'`).
- Cognitive complexity of at most 15 per function, tests included (`nitpicker/cognitive-complexity`).
  Each `if`, ternary, `switch`, loop and `catch` costs 1 plus its nesting level; `else`, `else if`,
  labelled `break`/`continue` and each run of like `&&`/`||` cost 1. Unlike the published algorithm,
  every function, callbacks included, is scored on its own with nesting starting at 0, and code
  outside any function is not scored. A function that must stay complex gets an exception for the
  rule in `nitpicker.config.json`.
- Config files are exempt from the loop, `forEach` and promise-chain bans; `eqeqeq` still applies.
- `nitpicker/report-module-load-effects` does not report a member definition: an assignment to a
  member of a function, class or fresh object declared at the top of the same file
  (`Foo.prototype.bar = function ...`, `Foo.prototype = { ... }`, `Foo.create = function ...`,
  `app.init = function ...` after `var app = module.exports = {}`), and `Object.assign`,
  `Object.defineProperty` or `Object.defineProperties` on such a member, when every value is a
  function, a class, a literal, a member of such a binding, or an object literal of those. A
  definition on an imported or global object (`Array.prototype.last = ...`) patches shared state
  and is still reported, and so is a value that calls something. An array of such values and
  arithmetic on them are values too.
- `nitpicker/report-module-load-effects` does not report a CommonJS export of such values
  (`module.exports = { PATTERN, LIMIT: 60 * 1000 }`, `exports.NAMES = ['a']`). An export that
  calls something (`module.exports = load()`) or spreads is still reported.
- `nitpicker/report-module-load-effects` also reports work done by a module-level `const`
  initialiser (`Date.now()`, `performance.now()`, `Math.random()`, `crypto.randomUUID()`, `fetch`,
  timers, a `...Sync` call from `fs`, `child_process`, `crypto` or `zlib` such as `readFileSync`
  (a project's own `buildTableSync()` is fine), any `process.*` call, `new Date()` with no
  argument, `new Worker`, `new WebSocket`) and any top-level `await`. Pure initialisers
  (`z.object(...)`, `new RegExp(...)`, `path.dirname(...)`) are fine. A main guard is not module
  load work: an `if` with no `else` runs its body only when the file is started as a script, so
  neither the `if` nor what it runs is reported, when its condition is exactly one of
  `import.meta.main`, `require.main === module`, or `import.meta.url` compared with
  `process.argv[1]`, `pathToFileURL(process.argv[1]).href`,
  `pathToFileURL(realpathSync(process.argv[1])).href` or `` `file://${process.argv[1]}` ``,
  optionally joined by `&&` with `process.argv[1]` or `process.argv[1] !== undefined`. The allowed
  form, which also holds when the script is started through a symlink, is:

  ```js
  if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
    await run();
  }
  ```

  `process`, `require`, `module` and `undefined` must be the globals (an import of `node:process`
  counts) and `pathToFileURL` and `realpathSync` the imports from `node:url` and `node:fs`, by name
  or through the module (`url.pathToFileURL`), not a local binding of the same name. Any other condition, such as `import.meta.env.DEV`, a bare
  `import.meta.url`, a call or a comma expression inside the comparison, is still reported.

- `nitpicker/no-production-console` reports every reference to `console`, not only calls:
  `console.log()`, `console['error']()`, `const log = console.log`, `const { log } = console`,
  `items.forEach(console.log)`, `const c = console` and `globalThis.console`. `typeof console` and a
  local binding named `console` are not findings.
  It also reports every reference to `process.stdout` and `process.stderr` outside the composition
  root, not only `.write()`: an alias (`const out = process.stdout`, `const p = process`,
  `const g = globalThis`), a destructured `stdout`/`stderr` (also nested, assigned, or through a
  `...rest`), an import or re-export from `node:process` (`export * from "node:process"` too), a
  `require` or `await import()`, `globalThis.process`, a `as`, `satisfies`, `!` or `<T>` wrapper
  around `process`, and an argument handed to a helper. A local binding named `process` is not the
  global one, and type-only imports and exports are not findings. Code outside the root takes a
  `{ write(text: string): void }` parameter; the composition root passes `process.stdout` and
  `process.stderr` (or writes to them), and that line is not a finding. Files listed in
  `layout.entryPoints` (and the detected framework entry) may reference the streams the same way;
  `console.*` stays a finding there. Reading `isTTY`, `columns`, `rows` or `hasColors()` is a
  reference too: the root reads the fact once and passes it down as a value, like the environment.
  The JavaScript preset runs the same rule. The hop needs no coverage or mutation exemption: a test
  calls the exported `main` with `vi.spyOn(process.stdout, 'write')` (as the eval fixtures do), so the
  arrow that forwards to the stream is covered and killed.
- Named functions use the `function` keyword; arrow functions only as callbacks.
- `type`, never `interface`, except in a `declare module` or `declare global` augmentation, or at
  the top level of a global declaration file with no imports or exports (such as `ImportMetaEnv` in
  `vite-env.d.ts`), which can only merge interfaces. No `enum` (use unions of string literals) and
  no `namespace`.
- Classes only for `Error` subclasses.
- Named exports only; config files and `declare module` blocks (`declare module '*.svg'`) are
  exempt.
- Early returns; no `else` after a branch that always leaves (report-only after `throw`, `continue` and `break`); no nested ternaries.
- A `switch` over a discriminated union must handle every case.
- `nitpicker/no-decided-condition` (type-aware, production code and tests of both presets): a
  condition that the guards before it in the same function already decide. Reported: an `if`,
  `while`, `do`/`while` or `for` test, a ternary test, or one operand of an `&&`/`||` chain that is
  always true or always false given an earlier `if` that returned, threw, broke or continued, the
  `if` or `else` branch it sits in, the test of the loop it sits in, the `case` of a `switch` over a variable it sits in, an earlier `node:assert` call (`assert(c)`, `assert.ok(c)`, `assert.strictEqual(x, literal)`) or call of a project function with an `asserts c` signature, the branch of a ternary it sits in, a function it
  sits in (for names that are never reassigned), a `const`/`let` initialised or assigned a literal
  until it is written again, or the operands before it in
  the same chain (`if (count > 10) return; if (count > 20) ...`). The message names the guard that
  decides it. A fact is dropped when a name it reads is assigned (also as a loop variable or a
  `catch` parameter); a fact that reads a member is dropped on any member write and on any call
  that is not pure (`await`, `yield`, `new` and `import()` count as calls); and a fact that reads a
  variable written elsewhere, an import or an unresolved global is dropped on such a call. The
  conditions are decided by the shared logic module: a truth table first, and the solver when
  values are compared; the type checker tells it that `.length` (of a string, array or typed array),
  `.size` (of a `Map` or `Set`) and the result of `indexOf`, `lastIndexOf`, `findIndex` and
  `search` are whole numbers (at least 0, and at least -1), that `Math.abs(x)` is not negative and
  that `Math.random()` is in `[0, 1)`. A call of a module-level function (a declaration, or a
  `const` arrow or function expression) whose body is a single `return` of a side-effect-free
  expression is read as that expression with the arguments bound, through at most 2 levels and
  never through recursion, and the message names the helper; methods, helpers that read a variable
  the call site does not see and helpers in other files stay opaque. An order comparison counts as a number comparison only when both operands
  are number-typed; otherwise it is an opaque fact, since `'10' < '9'`. The same facts decide a
  coercion of the tested value: `x ? Boolean(x) : d`, `x ? !!x : d`, `if (x) return Boolean(x)` and
  `x && Boolean(x)` are always `true` (in the other branch, always `false`), so either the coercion
  or the test is wrong; the message says to use the value itself or fix the test. Not reported: a check on a
  value whose type is still a union, because TypeScript may need it to narrow; a truthiness test of
  one value or its comparison with `null` or `undefined`, which TypeScript narrows itself and
  `@typescript-eslint/no-unnecessary-condition` reports; an operand repeated
  in the same chain, which `nitpicker/no-operand-slip` reports; anything the solver does not
  answer within 20 seconds; and files without type information. Java's SpotBugs
  `UC_USELESS_CONDITION` covers part of this; the Java, Python and Kotlin counterparts on the shared
  logic module are not built yet.
- `nitpicker/exhaustive-union-predicate` (type-aware): no `||` chain of `===` (or `&&` chain of
  `!==`) that compares one plain reference (`kind`, `props.kind`) with some string or number
  literals of a union that has at least three members, when the chain is a predicate's value: an
  arrow body, a `return`, or a value stored in a variable or assigned (also inside `!`, another
  `&&`/`||` or a ternary branch). A chain used as the condition of an `if`, `while`, `for` or
  ternary is ordinary narrowing and is not reported, and neither is a call argument. The same
  subset written as membership in an array or `Set` of literals (`['open', 'pending'].includes(s)`,
  `new Set(['open', 'pending']).has(s)`, also negated, with `as const`, or inside an `||` chain of
  comparisons) is reported. So is a `switch` over the union that lists at least two members whose
  cases return the same `true` or `false` while its `default` returns the other, so adding a
  `default` that returns `false` does not clear the finding. A list declared once
  (`const OPEN: Kind[] = ['a', 'b']`, then `OPEN.includes(kind)`) is one classification point and
  is not reported. Project `enum` declarations are not checked, since the preset bans `enum`.
  Allowed forms: a `switch` over the union with no `default`, or a
  `Record<Union, boolean>` lookup, so adding a member fails to compile. A subset check such as
  `status === 'open' || status === 'pending'` on a project union of three or more members is the
  case this reports. The message names the union by its alias (`Kind`) when the value's declared type
  has one, also after the value was narrowed or when it is `Kind | undefined`; an inline union is
  reported as "the union". It is not reported when the union comes from a library (its alias, or the
  property it is read from, is declared in `node_modules` or the default library, including a local
  binding or destructured parameter that holds a library value), when the comparison is on a
  property of a union-typed object (`event.type === 'a' || event.type === 'b'`, which narrows a
  discriminated union), or inside a function whose return type is a type predicate (`kind is
'a' | 'b'`), which names the subset in its type. The type is read at the first comparison, so an
  earlier guard that already narrowed the union can shrink it below three members. Add an exception
  for the rule when a partial test is intended.
- `nitpicker/no-singular-and-plural-prop`: two optional inputs `tag?: string` and
  `tags?: string[]` offer two ways to pass the same data. The rule reports the plural when both are
  optional (`?` or a default value) and the plural is an array (`T[]`, `readonly T[]`, `Array<T>`,
  `ReadonlyArray<T>`) of the singular's type; keep the plural and pass a single item as a
  one-element array. The names may differ by `-s`, `-es`, `y`/`ies` or an irregular plural of the
  last word (`selectedChild`, `selectedChildren`). It checks the parameters of an exported function,
  of the public methods and constructors of an exported class (not `private`, `protected`, `#name`
  or `override` ones), the properties of their parameter types, a component's props type, an
  exported type or interface whose name ends in `Props`, `Options`, `Opts`, `Params`, `Parameters`,
  `Args`, `Arguments`, `Input`, `Request`, `Config` or `Settings`, and the entries of an object
  schema from zod, valibot, superstruct or TypeBox
  (`z.object({ tag: z.string().optional(), tags: z.array(z.string()).optional() })`;
  `.optional()`, `.nullish()`, `.default()`, `optional(...)`,
  `nullish(...)`, `Type.Optional(...)` and `pipe(...)` count, and so do `X.array()` and length
  checks on the array). Required inputs (`contains(role: string, roles: string[])`), inputs that
  differ in type, a member typed `never` in a discriminated union and members in different union
  branches are not reported. `| undefined` and `| null` are dropped from both types before they are
  compared. Aliases and interfaces in the same file are followed; types imported from other files
  are not. JavaScript files carry no type annotations, so there only the schema entries are checked.
  Two members whose meanings differ (`owner?: User` for the main owner beside `owners?: User[]` for
  the co-owners) are the case for an exception with a reason.
- `nitpicker/no-unmapped-exception` (type-aware, TypeScript preset only): a NestJS handler (a
  method with a route or GraphQL decorator such as `@Get` or `@Query` in a `@Controller` or
  `@Resolver` class) that can throw a project exception class no exception filter in scope maps, so
  the client gets a 500. The walk follows calls into project functions and methods, resolved by the
  type checker, four levels deep, and the message names the call path. A `throw` inside a `try`
  that has a `catch`, or in the promise chain before a `.catch(...)`, is not followed, and neither is
  a function stored in a variable (a callback passed to a call is followed). A class is mapped when it or a superclass is a framework
  status class (`HttpException` and its subclasses, `RpcException`, `WsException`, `GraphQLError`,
  `ApolloError`) or a filter in scope catches it or a superclass: `@UseFilters` on the method or
  the class, `app.useGlobalFilters(...)`, or an `APP_FILTER` provider. A `@Catch()` or
  `@Catch(Error)` filter maps only the classes it checks with `instanceof`, since the rest fall
  through to a generic response. Exceptions from libraries, `throw error` of a variable, plain
  `Error` and a class whose base is a call (a mixin) are left out. The JavaScript preset does not run it, since it has no type information. Allowed:
  `class OrderNotFound extends NotFoundException {}`.
- `nitpicker/no-forwarding-wrapper` (type-aware): a module-level named function or `const` arrow
  whose body is one `return` (or an expression body) of a call that passes exactly its own
  parameters, in order, unchanged (`export const loadUser = (id: string) => fetchUser(id)`; an
  `async` one may `await` the call, and is flagged only when the callee is itself declared `async`,
  since an `async` wrapper turns a synchronous throw of any other callee into a rejection, as the
  Python preset decides) is flagged when its parameter types and return type are identical to the callee's, so a wrapper that
  brands, narrows or widens a type passes. The callee must be a module-level binding or an import
  that the file could re-export or the caller could import directly. Not flagged: member callees
  (`repo.find(id)`, `Math.abs(x)`, `api.get(url)`), callees that are parameters or closure variables
  (injected dependencies), functions declared inside a component, factory or other function,
  overload implementations, type-predicate and `asserts` functions (on either side), parameters
  whose optional or rest form differs from the callee's (`b?: number` over `b: number | undefined`),
  methods, generator functions, an `async` function over a callee that does not return the same
  promise type, functions with type
  parameters, calls with type arguments, optional calls, PascalCase names (components), functions
  without parameters, default, destructured or transformed parameters, and a `const` with a type
  annotation. A wrapper around a hook (`useUser(key)` over an imported `useQuery(key)`) is reported
  like any other when the callee is module-level. For an exported wrapper (an `export` declaration,
  `export default`, or an export list) the message gives the re-export under the exported name,
  `export { fetchUser as loadUser }` or `export { fetchUser as default }`; for a local one it says to
  call the callee directly and delete the wrapper.
- `nitpicker/no-forwarding-method-alias` (type-aware, same rule in the JavaScript preset): the
  member counterpart of the rule above. A method of a class declaration whose body is one
  `return this.target(a, b)` (or the same call as a statement when both methods return `void` or
  `Promise<void>`, or `return await` in an `async` method) that passes exactly its own parameters,
  in order and unchanged, to another method of the same class is flagged when the parameter types,
  optional and rest forms and the return type are identical. Static methods that forward through
  `this` and `#private` targets count. Not flagged: methods with decorators, an `override`
  modifier or a `@deprecated` tag, `of` and `from`, overloads, generators, type parameters, type
  predicates, getters, setters and constructors, default or destructured parameters, calls with
  type arguments, optional calls, `async` wrappers around a callee that is not `async`, a target
  inherited from a base class, class properties holding an arrow function (they bind `this`), class
  expressions and object literal methods. Also not flagged: a parameter decorator, a bare call in
  an `async` method (a floating promise), an `abstract` target, a name that a merged
  interface declares, and a name the class writes through `this` (`this.sum = ...`, or any
  computed `this[key] = ...`). A method whose name exists on a base class or an implemented interface is an
  override or implementation and passes, and so does every method of a class whose base class or
  interface the compiler cannot resolve (a structural interface the class does not declare with
  `implements` cannot be seen; a base-class alias that subclasses override is reported). Callback
  parameters count as equal when their function types are mutually assignable, and string-literal
  keys are matched by name. When two methods forward to each other only the later is reported.
  The message says to call the target directly and delete the alias; when the target is `private`,
  `protected` or `#private` and the alias is more visible it says to rename the target to the alias
  name instead. Add an exception for a public alias that must stay.
- `nitpicker/no-boolean-flag-parameter`: a `boolean` parameter that an exported function or a public
  class member or a method of an exported object literal branches on (an `if`, `while`, `for`,
  `switch` or ternary test, or `urgent && run()` as a statement, also through `!`, `&&`, `||` or
  `=== true`) makes the call `send(order, true)` unreadable. Reported for a parameter typed `boolean`
  or defaulted to `true` or `false`; the JavaScript preset also reads `@param {boolean}`. Not reported:
  a parameter that is only passed on, stored or reassigned, an optional parameter (`urgent?: boolean`,
  the tri-state rule's), a function that is not exported, a `private`, `protected`, `#private`,
  `override`, getter, setter or constructor member, a member of a class that `extends` or `implements`
  another type (the supertype dictates the signature), a `static create*` or `valueOf*` factory, a nested function, and the builders `set*`, `with*`,
  `from*`, `of` and `builder`. The message names two functions, an options object or a union of string
  literals.
- `nitpicker/no-tri-state-boolean`: a `boolean` that can also be `undefined` or `null` has three
  states that the type does not name. Reported as the whole type of a parameter, return type
  (also inside `Promise<...>`), type member or class field (`force: boolean | undefined`,
  `true | false | undefined`), for an optional boolean parameter (`force?: boolean`, including in
  function types and `declare` signatures) and for an optional boolean property
  (`{ force?: boolean }`). Not reported: an optional property of a type named `*Props` (a React
  component's props), a union with another type (`boolean | string`), a local variable, and a
  method with `override`. The message names a required `boolean` or a union of string literals.
  In the JavaScript preset the rule reads JSDoc types, so the type-aware rules need JSDoc types to
  see anything: `@param {boolean|undefined}`, `{boolean=}`, `{?boolean}`, a bare
  `@param {boolean} [force]` with no default, and `Promise<boolean|undefined>` in `@returns`.
  `[force=false]` (a default given), `@property` tags and dotted option names
  (`@param {boolean} [options.verbose]`) are not reported.
- `nitpicker/no-truncating-pair-split`: `const [key, value] = text.split(':')` (two names, no rest element,
  also an assignment or a default) and `text.split('=')[1]`, on a separator of `:` or `=`. The split keeps every
  part, so a value that contains the separator (a URL, a message with colons, a base64 `=`) loses everything after
  its second one; `split(sep, 2)` drops the rest the same way in JavaScript. Allowed forms: cut at the first
  separator with `indexOf` and `slice`, `[key, ...rest]` with `rest.join(sep)`, or a regular expression with a
  group for the rest. A constant receiver, a receiver named like a clock text (`time`, `clock`, `duration`,
  `hhmm`, `ratio`, `aspect`), destructured names such as `hours` and `minutes`, a part that is only compared to a
  string literal (`row.split('=')[1] === 'true'`) and a receiver that a `startsWith` check on the same text
  in the same function already tied to the key (`arg.startsWith('--scope=')`) are not reported, and a split on
  another separator is not. The same form runs as `pmd/PairSplitDropsRest` (Java),
  `kotlin-source/PairSplitDropsRest` (Kotlin), `pair-split-drops-rest` (Python, with `partition` and `split(sep,
1)` as the allowed forms) and `go-rules/pair-split-drops-rest` (Go, with `strings.Cut`), which skip the same
  clock-like names.
  Reading one part of coordinates (`coordinates.split(':')[1]`, a `gav`) is not reported, in any preset.
- `nitpicker/no-ambiguous-lookup-key` (type-aware): a key of `Map` or `WeakMap` `set`, `get`, `has` and
  `delete`, of `Set` `add`, `has` and `delete`, or a computed key written into a `Record<string, ...>`
  (`groups[key] ??= []`), built from runtime values with a delimiter: a template with two or more
  interpolations separated by punctuation, `[a, b].join('-')` or `a + ':' + b`, directly or through a `const`.
  Reported when two parts have type `string` (not a literal, enum or literal union, and not named like an id,
  `hash`, `index` or `count`) or a part is an object, which becomes `[object Object]`. Different tuples then
  share one key (`'a-b'` with `'c'` and `'a'` with `'b-c'`), so one entry overwrites another. Allowed forms:
  `JSON.stringify([a, b])`, a nested `Map`, an encoder that escapes the delimiter, or parts that are numbers.
  One string part with numbers is not reported, since the number cannot hold the delimiter, and neither is a
  `toString()` of a value typed `number | bigint`, or a key that holds `Date.now()`, `Math.random()` or a
  generated id, since it is unique anyway. The same form runs as `pmd/DelimitedLookupKey` (Java),
  `delimited-lookup-key` (Python) and `go-rules/delimited-lookup-key` (Go).
  A lookup is not reported when the collection is built in the file, is not handed to another
  function and no value stored in it is joined here (literal ids or strings read from outside).
  NUL is a safe delimiter. A path that grows by one step is not reported either: `` `${owner.key}.${field}` `` kept as
  `key` again, in a collection whose keys the file splits on the same delimiter, in place
  or in a function that is given the same collection
  (`[...paths].map(([key]) => key.split('.'))`). A key of two values that is split back into them is still reported.
- `nitpicker/no-host-port-colon-split`: `host.split(':')` (with or without a limit) or
  `host.slice(0, host.indexOf(':'))` on a value named `host`, `hostname`, `authority`, `origin` or `*Host` (also
  as a property), or on a read of the `host`, `x-forwarded-host` or `:authority` header (`req.get('host')`,
  `headers.get('host')`, `req.headers.host`, `req.headers['x-forwarded-host']`). An IPv6 literal (`[::1]:3000`)
  has colons of its own, so the host becomes `[` and the port is lost or wrong. Allowed: ``new URL(`http://${host}`)``
  with `hostname` and `port`, or cutting after the closing bracket. A function (or module) that mentions `isIPv6`
  or a `'['` or `']'` literal is skipped, `lastIndexOf(':')` is not reported, and `address` and `addr` are not
  host names here, since a MAC or IPv6 address is split on `:` legitimately. The same form runs as
  `pmd/HostPortColonSplit` (Java), `kotlin-source/HostPortColonSplit` (Kotlin), `host-port-colon-split`
  (Python) and `go-rules/host-port-colon-split` (Go). A cut at an index read first
  (`const i = host.indexOf(':'); host.slice(0, i)`) is reported like the inline form.
- `nitpicker/no-newline-only-line-split`: `split('\n')`, `split(/\n/)`, `indexOf('\n')` or `lastIndexOf('\n')` on text
  read from a file (`readFile`, `readFileSync`, `readTextFile`, `Bun.file(..).text()`, awaited, `toString()` or
  trimmed, directly or through a `const`) or on a comment's `.value`. With CRLF line endings every line keeps a
  trailing `\r`, and text that uses a lone `\r` is not split at all. Allowed: `split(/\r\n|\r|\n/)`, `split(/\r?\n/)`,
  `os.EOL`, or normalising the line endings once where the file is read; a function that mentions `\r` or `EOL` is
  skipped, and text the program built itself is not reported. The write side (joining with `'\n'` and writing back)
  is not checked. The same form runs as `pmd/NewlineOnlyLineSplit` (Java) and `kotlin-source/NewlineOnlyLineSplit`
  (Kotlin).
- `nitpicker/no-surrogate-splitting-cut`: `text.slice(0, n)`, `substring(0, n)` or `substr(0, n)` of a string
  (checked with the type checker; without types only a cut joined to a `...` or `…` literal) guarded by
  `text.length > n` (also `>=`, a flipped comparison, `&&`, a conditional, or an earlier `if (text.length <= n) return`)
  with the bound in the cut (`max - 3` counts). It counts UTF-16 code units, so a cut between the halves of a
  surrogate pair (an emoji, many CJK characters) leaves a lone surrogate that renders as a replacement character
  and fails strict UTF-8 encoding. Allowed: `Array.from(text).slice(0, n).join('')`, `Intl.Segmenter`, or stepping
  back over a high surrogate; arrays, a cut of 0 or 1 characters, names like `hash`, `hex`, `uuid`, `token`, `id`,
  and functions that use `charCodeAt`, `codePointAt`, `Segmenter` or `Array.from` are not reported. The same form
  runs as `pmd/SurrogateSplittingCut` (Java) and `kotlin-source/SurrogateSplittingCut` (Kotlin). Python strings are
  code points, so Python has no rule. Go reports the byte form as `go-rules/byte-cut-splits-rune`: `s[:n]` of a
  string under the same length guard, only when the cut is joined to a `...` or `…` literal or the text is named
  like prose (`title`, `description`, `message`, `text`, `summary`, `label`, `body`, `content`), and not when the
  cut is compared to a literal or placed in an error text.
- `nitpicker/no-unhandled-url-parse`: `decodeURIComponent(text)` and `decodeURI(text)` (also through `globalThis`) on
  text that is not constant or built by `encodeURIComponent` throw `URIError: URI malformed` on a stray `%`, so a
  `try` with a `catch` around the call in the same function is required (a decode inside a `.then(...)` callback
  with a `.catch(...)` or a second argument, or after a `/%/.test(text)` on the same text in the same function,
  is accepted; `.map(decodeURIComponent)` as a bare reference is not reported; the Java and Kotlin presets report `URLDecoder.decode` the same way under
  `UriCreateDynamic`). Also: `new URL(text)` or `new URL(text, base)` (also
  `new globalThis.URL`) where `text` or `base` is neither a constant string (a literal, a template
  or `+` of constants, or a `const` holding one) nor a `URL` value (a `new URL(...)` constant, a
  name annotated `URL`, an already parsed `.href`, `.url` or `.origin`) throws a
  `TypeError` on text that is not an absolute URL, so one odd stored, user or header value turns
  the call into an error response. The allowed forms are `URL.parse(text)` (`null` for bad text),
  a `URL.canParse(text)` check on the same text in the same or an enclosing function, and a `try`
  with a `catch` around the call in the same function (arrow callbacks inside the `try` count; a
  nested `function` does not). A module path against `import.meta.url`, or against a URL built from
  it, is not reported. The rule reads no types, so a `URL` parameter without an annotation is
  reported; `new URL(url.href)` passes. The Java and Kotlin presets report `URI.create(text)` the
  same way (`pmd/UriCreateDynamic`, `kotlin-source/UriCreateDynamic`); Python has no counterpart,
  since `urllib.parse` does not raise on such text.
- `nitpicker/reusable-object-per-call`: `new Intl.DateTimeFormat`, `NumberFormat`, `Collator`,
  `PluralRules`, `RelativeTimeFormat`, `ListFormat`, `DisplayNames`, `DurationFormat` or
  `Segmenter` (also called without `new`, or through `globalThis.Intl`), and `new Ajv(...)`
  imported from `ajv`, with arguments that are all constants, inside a function that runs on every
  call. Building one loads locale data or compiles schemas each time, and with fixed options one
  shared instance does the same work. Allowed: module scope, a class field, a static block, a
  constructor, a module-level IIFE, a `useMemo`, `useState`, `once`, `memoize` or `lazy` callback, a
  function that returns it (also inside a returned object literal, or through a local that a returned
  object or function uses), `??=`/`||=`, an assignment to a member or an outer variable, and
  `map.set(key, ...)` (also of a local, the get-or-create cache). Arguments that read a parameter or local (a locale from the request) are not
  reported. `new RegExp(constant)` is not reported: engines cache compiled patterns, and
  `nitpicker/no-shared-stateful-regex` wants a `g` or `y` regex created where it is used. The Java,
  Kotlin and Python presets report the same mistake as `pmd/ReusableObjectPerCall` and
  `reusable-object-per-call`.
  The same rule reports two more kinds of work. First, a schema or template built from fixed parts
  and used at once. `z.object`, `strictObject` and `looseObject` of `zod` that are only parsed with
  are reported where the file shows that they are built again: in a request handler or a function of
  the file that one reaches, in a loop or list callback, or in a component or hook. In any other
  function they are not reported, and neither is a schema that reads a parameter, a local, a `let`
  of the file or a global that changes, that calls anything outside `zod` while it is built (a
  translated message, `new Date()`), that is returned, stored or handed to another function, that
  sits below `useMemo` or another once-only callback or in a `useEffect` with an empty dependency
  list. `Handlebars.compile`, `ejs.compile`, lodash `_.template`
  (also imported by name or from `lodash/template`) and `MarkdownIt`, with or without `new`, are
  reported with constant arguments in any function that runs on every call; a parser that gets a
  plugin is not. Second, `toLocaleString`, `toLocaleDateString`, `toLocaleTimeString` or
  `localeCompare` with constant `Intl` options in a loop, a list callback or a comparator, when the
  locale is the same for every element: build one `Intl` formatter or collator and use it for every
  element. A list or counted loop of up to 20 elements written in the file, a call in a `return` or
  `throw` that ends the loop, a call without options and code that runs once when the file loads are
  not reported.
- `nitpicker/no-undefined-only-env-check` (production code): an environment variable tested only
  for being missing counts an empty value as set. `API_URL=` gives `''`, which passes
  `process.env.API_URL !== undefined`, so the feature turns on with nothing to use. Reported: an
  `===`, `!==`, `==` or `!=` against `undefined`, `null` or `void 0`, `typeof ... === 'undefined'`,
  `'API_URL' in process.env`, `Object.hasOwn(process.env, 'API_URL')` and
  `process.env.hasOwnProperty('API_URL')`, on `process.env.X` (also `process.env['X']` and
  `globalThis.process.env.X`), `import.meta.env.X`, `Bun.env.X`, `Deno.env.get('X')`, or a `const`
  holding one (`const url = process.env.API_URL`, `const { API_URL } = process.env`, or `env.X`
  after `const env = process.env`); a local named `process`, `Bun` or `Deno` is not the global.
  Also reported: `process.env.X ?? fallback`, `process.env.X ??= fallback` and a destructuring
  default (`const { PORT = '3000' } = process.env`), which keep the empty value and skip the
  fallback; a fallback of `''`, `undefined`, `null` or `void 0` gives the same result and passes,
  and so do these fallbacks in a composition root, which `nitpicker/no-branch-in-composition-root`
  already reports. The allowed forms test for a value: `if (!process.env.API_URL)`,
  `process.env.API_URL || fallback`, or a test of the value next to the missing-value test in the
  same `&&`/`||` condition (`url !== undefined && url !== ''`, `.length`, `Boolean(url)`, `url`
  itself, `.trim()` first, or any method call on it, such as `url.startsWith('https')`), or a
  schema that rejects empty strings (`z.string().min(1)`). The rule reads no types. When an empty value is
  a real setting, add an exception for the rule. The Java and Kotlin presets report the same mistake
  on Spring configuration (`pmd/SpringNullOnlyConfigCheck`) and the Python preset on `os.environ`
  (`env-none-only-check`).
- `nitpicker/no-parameter-mutation` (type-aware): a mutating method (`push`, `pop`, `splice`,
  `sort`, `reverse`, `add`, `set`, `delete`, `clear` and the other array, `Set`, `Map` mutators of
  `no-mutating-method-in-domain`) called on a parameter, or an assignment, `++` or `delete` on an
  index or `length` of a parameter whose type has a writable index signature (arrays, typed
  arrays, records), is flagged, also through `grid[0]!.push` and `counts['a']!++`. Only exported
  functions and public methods are checked: a function that is not exported, a nested function and
  a `private` or `#` method are helpers. Not flagged: a rest parameter, a copy
  (`const copy = [...items]`, or `items = items.slice()` / `[...items]` / `structuredClone(items)`
  before the call), an accumulator (the first parameter of a `reduce` or `reduceRight` callback,
  inline or named, and a parameter defaulted to `[]`, `{}`, `new Set()` or `new Map()`), an immer
  draft (a parameter inside `produce`, `produceWithPatches`, `createSlice`, `createReducer`,
  `useImmer` or `useImmerReducer`) and a `readonly` type (the compiler rejects the write).
  A write to a named property of a parameter object is flagged too: `options.retries = 3`,
  `options.length ??= 8` (also `||=`, `&&=`, `+=`, `++`), `delete item.id`, a nested
  `options.retry.count = 3` and `Object.assign(options, defaults)`, also through a simple alias
  (`const o = options`, `const o = options ?? {}`, `options = options ?? {}`). Only an object
  whose type is declared in the project or is an anonymous object type counts (an interface, a
  type alias, `Partial<Options>`, a record, a JSDoc `@typedef` or `{{ ... }}` type), and every
  member of a union must be one; a class instance, a class itself (`typeof Counter`), an enum, a
  function or callable type, a type from a library or `lib.*.d.ts` (`Error`, `RegExp`, a
  framework request), and an interface or intersection that extends one are left alone, since
  middleware writes to those are the norm. `as`, `satisfies` and `!` around the target count as
  the parameter (`(options as Options).size = 1`). The allowed form is a new object
  (`{ ...options, retries: 3 }`) or a copy first
  (`const next = { ...options }`, `options = { ...options }` or `Object.assign({}, options)`).
  A parameter is reported once per function, at its first change. A parameter named `out`, `acc`, `state`, `ctx`,
  `context`, `cache`, `builder`, `draft`, `result`, `errors` or `diagnostics`, or ending in `State`, `Context`,
  `Cache` or `Builder` (by name or by type name), is a context the function is meant to change and is not
  reported. A call whose result is assigned back to the argument (`opts = normalize(opts)`) and `config ??= ...`
  in a function named `resolve...`, `normalize...`, `sanitize...`, `apply...` or `fill...` are not reported.
  A function that fills another object its caller hands it takes a config exception.
  The same aliases and nested named properties apply to the indexed and mutating-method forms
  (`const list = items; list.push(x)`, `input.items.push(x)`, `input.items[0] = x`), with the
  same project or anonymous type check on each named step.
  Four more shapes are followed. `Object.defineProperty` and `Object.defineProperties` on a parameter
  or alias count like `Object.assign`. A `let` alias (`let init = options`) stays an alias on the paths
  where it was not reassigned: a write in the other arm of an `if`/`else`, or after the mutation outside
  a loop, does not clear it. A parameter, or a property of one (`options.args`), passed to a function of
  the same file that is declared at the top level, is not exported and changes that argument in place
  (`removeFlags(options.args)` with a helper that splices it) is reported at the call. A shallow copy
  (`const merged = { ...defaults, ...options }`, `Object.assign({}, options)`, or a same-file helper
  that only returns such a spread) protects only its top level: `merged.lib.entry = x` or
  `merged.args.push(x)` writes to the parameter's own `lib` or `args`, unless the copy sets that property
  itself or the function reassigns `merged.lib` first. The lib.dom init dictionaries (`ResponseInit`,
  `RequestInit`, `EventInit` and the other `*Init` interfaces) count as project object types.
  `domain/` files keep the stricter
  `no-mutating-method-in-domain` and do not get this rule.
- `nitpicker/no-falsy-default` (type-aware): `limit || DEFAULT_LIMIT` and `limit ? limit : DEFAULT`
  on a parameter that is optional, defaulted to `undefined` or `null`, or typed
  `| undefined` / `| null`, when its type also has a falsy value that is not absent (`number`,
  `string`, `boolean`, `bigint`) turns `0`, `''` and `false` into the default. Write
  `limit ?? DEFAULT_LIMIT`, or test `limit === undefined`. Not reported: a fallback equal to the
  falsy value (`name || ''`, `count || 0`, `flag || false`, where `??` gives the same result), a
  fallback of `undefined` or `null` (except a boolean member, where `options.unique || undefined`
  drops an explicit `false`), a condition (`if (a || b)`), and a value that is neither a parameter
  nor a member read. The same test on a member of an options, config or request object
  (`options.forceObject || config.forceObject`, `options?.unique || undefined`,
  `options.ipv6Subnet || 64`, `update.referrer || this.referrer`, `query.expression ? query.expression : d`)
  is reported when the member's type is optional or nullable and also has a falsy value; a text member with a
  string literal fallback (`options.prefix || 'app'`) is not, because an empty text rarely means a value there.
  Also not reported on a member: a text member whose name or fallback names an identifier or label
  (`name`, `title`, `url`, `path`, `mode`, `token`, `id`, `scope`), a fresh-value fallback (`randomUUID()`),
  a boolean member in a chain of flags (`a.network || b.network || c`), and an index read (`alias[type] || type`).
  When `0`, `''` or `false` must take the default (a page size of 0 meaning "unset"), keep `||` with an
  exception or normalise first. In the JavaScript preset the type comes from JSDoc; without JSDoc types the
  rule sees nothing.
  fallback of `undefined` or `null`, a condition (`if (a || b)`), and a value that is not a
  parameter. In the JavaScript preset the type comes from JSDoc; without JSDoc types the rule sees
  nothing.
- `nitpicker/no-null-branch-fall-through`: `if (x === null)`, `x == null`, `x === undefined` or
  `x == undefined` (also `x === null || x === undefined`, and `this.field`) with no `else` whose
  body does something (a call, a write, a log, an assignment of a placeholder to another variable)
  and does not leave, followed in the same block by `x.foo`, `x.foo()`, `x[i]`, a destructuring or
  spread of `x`, `for (... of x)`, or `x` passed to a call the branch also made with a placeholder
  (`out.append('null')` then `out.append(String(x))`), in all production code. On the null path the
  later use throws a `TypeError` or handles the value twice; add `return` (or an `else`). It is
  reported on the `if` test, and the message names the first later use (`x.foo()`, shortened to 40 characters), not its line. Not reported: a branch that returns, throws, breaks, continues, calls
  `process.exit` or assigns `x` (`x = ...`, `x ??= ...`), an empty branch, `if (!x)`, a later use
  that is guarded (`x?.foo`, `x && x.foo`, `x ? ... : ...`, `if (x != null)`) or that follows another
  null check of `x`, and a function that only mentions `x` unless it is called on the spot. The rule
  stays quiet when x is a field (`this.x`) or a module-level variable and the branch calls a
  function or method other than a logger or a writer given literals (`this.connect()`, `init()`),
  since that call may set it. It also stays quiet when the branch leaves through `process.abort()`,
  `fail`, `abort`, `die`, `panic`, `unreachable`, `assertNever` or a same-file function that only
  throws, or assigns x by destructuring (`({ x } = load())`), and when `assert(x)`,
  `assert.ok(x)`, `invariant(x)`, `expect(x)`, a `switch (x)` or a one-argument guard call
  (`if (isNil(x))`) comes before the use. A use inside `try` is still reported. The rule
  reads syntax only, so it does not overlap with `no-unnecessary-condition` (which needs types and
  never looks at the branch); with `strictNullChecks` TypeScript reports the use as an error too,
  but only on a typed value, so the rule matters most in JavaScript and in `any` or non-strict
  code, and its message names the missing `return`.
- `nitpicker/strict-boolean-expressions` (type-aware, wraps typescript-eslint's
  `strict-boolean-expressions`; production and test files): a number tested for truthiness
  (`if (count)`, `retry ? a : b`, `!id`, `index && ...`, `cells[0] || ''`, `end - start ? a : b`, a
  `filter` callback that returns a number), where `0` reads as false or missing. Write the
  comparison: `count > 0`, `index !== -1`, `items.length > 0`, `id !== undefined` for an optional
  number, and `value ?? fallback` for a default. A union that mixes a number with another type
  (`string | number`) is reported too. Strings, objects, `any`/`unknown` and nullable booleans and
  strings stay allowed here (`allowString`, `allowNullableString`, `allowNullableObject`,
  `allowNullableBoolean`, `allowAny`): `nitpicker/no-presence-truthiness` reports the part of those
  that is a presence test, as notes. Not reported: a
  link of a sort comparator chain (`a.rank - b.rank || a.name.localeCompare(b.name)`, a `compare...`
  call), when the chain ends in another comparison rather than a literal; a bit test
  (`flags & MASK`); an operand whose `||` chain falls back to `0` (`count || 0`, `(ready && count) ||
0`), which gives the same result as `?? 0`; and a condition that is always true or always false,
  which `@typescript-eslint/no-unnecessary-condition` reports. A number on an optional parameter
  with a non-zero `||` default is also reported by `nitpicker/no-falsy-default`; the fix is the
  same. When `0` must take the same path as a missing value, add an exception for the rule. In the
  JavaScript preset the type comes from JSDoc and inference (`checkJs`); an untyped value is `any`
  and is not reported.
- `nitpicker/no-presence-truthiness` (type-aware, production code and tests; report-only: its
  findings print as design notes and never fail the change): an optional string
  (`string | undefined | null`), an optional boolean or an unconstrained type parameter tested for
  truthiness as a presence check, where `''` or `false` reads as missing. It reports only when the
  project shows that falsy value is valid there, and the message names the evidence: the value's
  type is a type parameter (`items.filter((item) => item)` in a generic helper) or a literal union
  that contains `''` or `false` (`'' | 'auto'`), or the same variable, property or parameter
  receives a literal `''`, `0` or `false` elsewhere in the project (a call argument, an object
  property, an assignment to a property of another object), tests included. A declaration
  initialised to `''`, `0` or `false`, a parameter default and a reassigned local are the "not set
  yet" value and are not evidence. An optional `string` read from a
  request, with no such evidence, is not reported. Reported: a conditional
  or `if` whose test is the value and whose true branch uses it (`x ? f(x) : d`,
  `if (x) out.k = x`, `serverState ? () => serverState : undefined`), `x || d`, and
  `.filter(Boolean)`, `.filter((v) => v)` or `.filter(([, v]) => v)` over elements of such a type.
  Write `x !== undefined`, `x != null`, `typeof x === 'string'`, or `x ?? d` for a default. Not
  reported: a plain `string` or `boolean`, a string union of non-empty literals, `x || ''` and
  `x || false` (where `??` gives the same result), and a parameter tested as `x ? x : d` or `x || d`,
  which `nitpicker/no-falsy-default` reports. When an empty string or `false` must take the same
  path as a missing value, add an exception for the rule. In the JavaScript preset the type comes
  from JSDoc and inference (`checkJs`).
- `nitpicker/no-in-presence-check` (type-aware, production source): `'key' in obj` used as a presence check
  (an `if`, `while` or `?:` test, a `&&`/`||`/`!` operand of one, `Boolean(...)`, or a `filter` callback body) where
  the type of `obj` declares the key as optional or `| undefined`, or is a `Record` or index signature whose
  values include `undefined`. `in` is true for a key that exists with the value `undefined`, so a form that
  cleared a field, a `{ _id: undefined }` user or a URL-state snapshot takes the "present" branch and
  forwards `undefined`. Write `obj.key !== undefined` (or `!= null`), or `Object.hasOwn(obj, 'key') && obj.key !== undefined`
  when an own key and a defined value are both meant. Not reported: `in` as a union discriminant (a member
  without the key, or a member that declares the key only as `undefined`), a condition that also reads
  `obj.key` (`'k' in o && o.k !== undefined`), a ternary that passes the value on or gives `undefined`
  (`'k' in o ? o.k : undefined`), a branch that throws or type-checks the value, a type without the key,
  `unknown` and `any`. When an explicit
  `undefined` must count as present (a patch that clears a field), add an exception for the rule. In the
  JavaScript preset the type comes from JSDoc and inference (`checkJs`).
- `nitpicker/no-lookup-as-presence` (type-aware, production source): a stored value read to decide whether its
  key is present, where a stored value can itself read as missing. Reported: the cache shape on a `Map`,
  `WeakMap` or `ReadonlyMap` (`let v = m.get(k); if (!v) { ...; m.set(k, v); }`, `if (v === undefined)`,
  `if (v == null)`, `if (v) return v; ...; m.set(k, ...)`, `m.get(k) || compute()` or `?? compute()` followed by
  `m.set(k, ...)` for the same map and key) when the value type can be falsy (`string`, `number`, `boolean`,
  `0`, `''`, `false`, `null`, `undefined`, `unknown`, an unconstrained type parameter) for a truthiness test, or
  holds `undefined`, `null` or `unknown` for a comparison; and `record[key] !== undefined` (also `===`, `!=`, `==`)
  with a non-literal key on a record whose values are `unknown`, used as a condition or returned, which cannot
  tell a missing key from a stored `undefined`. Write `m.has(k)` for the cache (`if (!m.has(k)) m.set(k, make());
const v = m.get(k)!;`) and `key in record` or `Object.hasOwn(record, key)` for the record. Not reported: a
  value type that cannot be falsy (objects, functions), a map whose `get` result is only read, a miss branch
  that stores another key or map, `any` values, a `|| 0`, `|| ''` or `|| false` fallback (same result), a
  text or number map whose stored values are never empty (a non-empty literal or template, `emitFile()`,
  `randomUUID()`), a `!= null` test on a record, a record test whose branch throws or returns a "missing"
  message, a comparison with `undefined` on a value type without it, and
  a condition that also tests the key with `in` or `has`. When a stored empty value must be computed again,
  add an exception for the rule.
- `nitpicker/no-shadowed-spread-key` (type-aware, production source): a key written next to a spread of an object
  whose type can carry the same key, where one of the two silently wins. Reported: a function parameter written
  before the spread (`{ id: idOrSelector, ...data }`, `{ id, ...data }`, and the JSX form
  `<Button disabled={loading} {...props} />`) when the spread's type declares the key as optional (a required
  key is TypeScript's TS2783), so a caller's `data.id` or `disabled={false}` replaces the explicit value; and a
  string or number literal written after a spread of a parameter, or of a member of a parameter, whose type is
  named `*Options`, `*Config`, `*Settings` or `*Props` and declares the key as optional
  (`{ ...start.codexConfig, model_reasoning_summary: 'detailed' }`), so the caller's value is ignored. Write the
  spread first for the first form (`{ ...data, id: idOrSelector }`), and the default before the spread or
  `mode: options.mode ?? 'detailed'` for the second. Not reported: a literal or constant before the spread (a
  default), a value that reads the spread (`id: data.id`), a boolean or `undefined` after the spread (a forced
  flag or a cleared key), a key the spread type lacks, a spread named `overrides` or `defaults`, a spread of
  an object literal that lacks the key, a file under `testing`, `test-utils` or `__fixtures__`, and a spread
  of a local variable. An exception fits when the
  spread is meant to override or the explicit key is meant to win.
- `nitpicker/no-empty-every-signal` (type-aware, production source; report-only: its findings print as design
  notes and never fail the change): `xs.every(...)` over an array that can be empty, used as an all-done signal,
  because `every` is `true` for an empty array. Reported: the call is assigned to a name that starts with `all`,
  `every` or `each` (`const allToolsCancelled = tools.every(...)`), or is the test of an `if` or `?:` whose branch
  calls `stop`, `finish`, `complete`, `cancel`, `delete`, `remove`, `send`, `close`, `end`, `abort`, `resolve`,
  `dispose`, `shutdown`, `terminate` or `kill`; and the array is a function parameter, a property read, the result
  of `.filter(...)` or a variable holding one. Write `tools.length > 0 && tools.every(...)`. Not reported: a
  tuple, a local array literal, and a function that also reads `xs.length`, `xs[0]`, `xs.some`, `xs.find`,
  `xs.findIndex`, `xs.at` or `isNonEmpty(xs)`, which counts as an empty-list guard (so `xs.length === 0 || xs.every(...)`
  and `xs.length > 0 && xs.every(...)` both pass here). When an empty list should count as done, keep `every`
  and add an exception for the rule.
- `nitpicker/no-blank-number-coercion` (type-aware, production source): `Number(x)` or `+x` of a string that can be
  empty (`string`, `string | undefined`, or an untyped `process.env.X`, `req.query.x`, `searchParams.get(...)`,
  `formData.get(...)`, `config.getString(...)`) whose only validity check is `isNaN`, `Number.isNaN` or
  `Number.isFinite`, on the call itself or on the variable that holds it. `Number("")` and `Number("  ")` are `0`,
  not `NaN`, so a blank setting, env var or form field passes as the number 0. Reject blank text first
  (`if (!x?.trim())`), use `Number.parseInt(x, 10)` or `parseFloat` (NaN for `""`), or write the blank case out
  (`x.trim() === "" ? 0 : Number(x)`). Not reported: a function that tests the same text for blankness (`!x`,
  `x ? ... : ...`, `x.trim()`, `x.length`, `x === ''`), a result that is also checked against the zero boundary
  (`> 0`, `>= 1`, `<= 0`, `< 1`), text taken from a destructured `split(...)` part, an `x || 'text'` default, text that is a non-blank literal union, and `unknown`
  values outside the input shapes above.
  from JSDoc and inference (`checkJs`); a type parameter needs `@template`, and the literal
  evidence works the same without types.
- `nitpicker/no-shared-stateful-regex`: a regex with the `g` or `y` flag keeps `lastIndex` between
  calls, so `test()` and `exec()` on one that is reused start where the previous call stopped and
  return order-dependent results. Reported: `test()` or `exec()` (and, for a `y` regex without `g`,
  `match()` and `replace()`) on a `g` or `y` regex held in a `const`, `let` or `var` that is never
  reassigned, a class field (also one set in the constructor, static or `#private`) or a property of
  a `const` object literal, when the call runs in another function than the one that created the
  regex (a module-level regex used in a function, a callback), inside a loop that does not create
  it, or after an earlier call in the same function that is not in another branch of the same `if`,
  `?:` or `switch`. The regex is a literal, or `RegExp` called with or without `new` and constant
  flags (`new RegExp(/x/g)` keeps the literal's flags). Not reported: a call in a loop condition,
  also after `&&` (`while ((match = pattern.exec(text)) !== null)`, which runs to the end and leaves
  `lastIndex` at 0), a call in a function that assigns `pattern.lastIndex` (before the call, as a
  sticky tokenizer does, or after it, as cleanup in `finally`), `match`, `replace`, `replaceAll`,
  `search` and `split` with a `g` regex (they reset or ignore `lastIndex`), `matchAll` (it works on
  a copy and leaves the regex as it is; the copy starts at the current `lastIndex`, so it is safe
  once nothing else advances the regex), and a regex passed in as a parameter (its flags are the
  caller's; that case was too noisy to report). A regex reached through an alias, an import or a
  getter is not followed. The `let match = pattern.exec(text); while (match) { ... }` form is
  reported for a shared regex: walk the matches with `matchAll` instead. A `g` flag that a regex
  used once in its own function does not need is `regexp/no-useless-flag` (from
  `eslint-plugin-regexp`, on for `g` and `y` only), so the two rules do not overlap. Allowed: create
  the regex where it is used, drop `g` when one match is enough, or `text.matchAll(pattern)` for
  every match.
- Regular expressions with a part that never changes what they match or does not do what it looks
  like (`eslint-plugin-regexp`, in production code). A part that can never match, always matches or repeats another part is either
  a bug or dead weight, and tests seldom reach the input that tells which: an assertion that always
  accepts or always rejects (`/a\bb/`), an alternative or quantifier an assertion rules out, a
  duplicate alternative (`/a|b|a/`) or class member (`[\w_]`), an empty group, alternative or
  lookaround, a lazy quantifier at the end of the pattern, a backreference that is always empty, a
  zero quantifier, a capturing group that captures less than it reads, a set operand that never
  changes the set, `[\b]`, a `$2` replacement with one group and a `replaceAll`/`matchAll` regex
  without `g`. Forms with a shorter equivalent are reported too, with the fix: `a{1}`, `a{2,2}`,
  `(?:a+)*`, `\w+\d*`, `(?:ab)c`, `[a]`, `[a-ab]`, `a{3}?`, `(?=(?=b))`, `a(?!\w)` (`\b`), and a
  range such as `[ -~]` whose characters are not obvious (write `[\x20-\x7E]`). The rules are the
  `regexp/` ids listed in `eslint-config/regexp/regexp-rules.mts`. `regexp/no-super-linear-move` is
  off: it reports the common trailing trim `replace(/\/+$/u, '')` and cannot tell bounded input
  from attacker-controlled input.
- `nitpicker/no-string-as-regex` (type-aware): `match()`, `matchAll()` and `search()` compile a
  string argument as a regex, so a string-typed argument on a string receiver is reported (also a
  literal: `text.match('a.b')`); use `includes`, `startsWith`, `indexOf` or `===` for plain text, or
  pass a RegExp. It also reports a value built into the pattern of `new RegExp(...)` or `RegExp(...)`
  through a template literal, `String.raw` or `+` without escaping, when its type is a wide `string`
  (or a template literal type) and it comes from a parameter of the function: directly, through a
  local `const`, a `for...of` variable or a callback parameter of a call on such a value. A pattern taken
  from an array literal by a `for...of` or a callback (`[typed, inferred].map((p) => new RegExp(p))`) is read
  as each of its elements. Module
  constants, string literal unions, numbers, the condition of a `?:`, an escape (`RegExp.escape`, a
  function whose name contains `escape` and `reg` or `pattern` such as `escapeRegExp` or
  `_.escapeRegExp`, also passed as `names.map(escapeRegExp)`, and the inline
  `value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')`) and a RegExp's `.source` are not reported, and neither is a value passed as the whole pattern
  (`new RegExp(pattern)`), which is meant as one: issue #749 asked to report that form too, but on
  this repository it flagged constant-derived patterns almost only, so the rule reports values
  built into a pattern and leaves whole patterns alone. Without types (plain JavaScript without JSDoc)
  the rule sees nothing.
- `nitpicker/no-unescaped-pattern-translation`: a chain of two or more `replace` or `replaceAll` calls on one
  value whose replacements are regex wildcards (`.*`, `[^/]*`, `.`) that is built into a `new RegExp(...)` or
  `RegExp(...)` (directly, through a template literal, `+`, or a variable used that way), or whose
  replacements are `LIKE` wildcards (`%` and `_`), when no step escapes the target language first: a root that
  is a call with `escape` or `quote` in its name (`escapeRegExp(value)`), a `replace` with `$&` or a
  backslash-prefixed `%` or `_` as its replacement, or a root that is constant text. A configured glob with a
  `.` in it then matches any character and a `%` becomes a wildcard. A single `replace`, a chain that does not
  reach a regex and a chain without a wildcard token are not reported. Allowed form: escape first
  (`escapeRegExp(value)`) and restore the wildcards from their escaped form (`\*\*` to `.*`), tokenise the
  pattern and map each token, or use a glob library. The same form runs as `pattern-translation` (Python and
  Go) and `pmd/PatternTranslation` (Java and Kotlin).
- `nitpicker/no-unescaped-filter-value`: a value that is not constant and not escaped, used as the pattern of
  a filter that reads `%`, `_`, `\` or regex characters as wildcards: a Prisma `contains`, `startsWith` or
  `endsWith` (and `equals` or `not` next to `mode: 'insensitive'`, which Prisma turns into `ILIKE`) in the
  `where` of `findMany`, `findFirst`, `count`, `deleteMany`, `updateMany`, `aggregate` or `groupBy`; the
  operand of `LIKE`, `ILIKE` or `NOT LIKE` in a `sql`, `Prisma.sql` or `$queryRaw` template; the value of a
  Knex `whereLike`, `whereILike` or `where(column, 'like', value)`, a Drizzle `like` or `ilike`, a TypeORM
  `Like` or `ILike`, a Sequelize `[Op.like]` or `[Op.iLike]`, a `$like`, `$ilike` or `$regex` key. A template
  or `+` around the value (`%${term}%`) is read through to the value. Reported: the first identifier or member
  inside the pattern that is not escaped. Allowed: a call with `escape`, `quote` or `sanitize` in its name
  (`escapeSqlLikePattern(term)`), a `replace` whose replacement holds `$&` or a backslash, an identifier named
  `escaped...`, a constant, a `new RegExp(...)` value and an exception when wildcards are an intended feature
  of the input. Not covered: a filter object built in another function, a value from a call that is not a text
  method, and `new RegExp(value)` (`nitpicker/no-string-as-regex`). The Java, Python and Go presets have no
  counterpart yet.
- `nitpicker/no-expanding-replacement-string` (type-aware): `replace` or `replaceAll` on a string with a
  replacement that is not a function and not constant. The replacement string reads `$&`, `` $` ``, `$'`, `$$`
  and `$1`, so a `$` in a value from a file, a URL, a config or a user (`css.replace(dep.placeholder, dep.url)`,
  `prompt.replace('{conversation}', text)`) is expanded instead of inserted. The pattern may be a string or a
  RegExp. Not reported: a constant string or a `const` holding one, a template or `+` whose constant text
  contains a `$` (the `$1` is meant), a function, a number, a boolean, a string literal union without `$`,
  `String(number)`, a call with `escape` or `quote` in its name, `value.replace(/\$/g, '$$$$')` and code inside
  `if (!value.includes('$'))`. Allowed
  form: a function (`text.replace(pattern, () => value)`) or escaping the dollars. Without types (plain
  JavaScript without JSDoc) the rule sees nothing. The same form runs as `expanding-replacement` (Python and
  Go) and `pmd/ExpandingReplacement` (Java and Kotlin).
  Text the file wrote itself keeps its `$` sequences: `String.raw`, and entries of constant tables
  that the file never changes or hands on.
- `nitpicker/no-unescaped-html-interpolation`: a template literal or `+` chain that holds an HTML tag (`<div`,
  `</a>`, `<td>`) and interpolates a value that is not escaped. A `<`, `&` or quote in a name, a title or a
  message breaks the markup or injects a tag into a page, an email or a report. Not reported: a literal, a
  number, boolean or string literal type without markup characters (when types are available), a value that
  is the result of a call with `escape`, `encode`, `sanitize` or `html` in its name, a name or property that says
  it is markup (`html`, `escaped`, `safe`, `nonce`, `color`), a variable whose every assignment is escaped or
  markup, a `.replace(...)` chain that writes entities, a nested markup fragment, `.map(...).join('')` of
  fragments, the text of `throw`, `new Error(...)`, `console.*` and `invariant`, a template with a component tag
  (`<Link`) and a tagged template. Allowed form: escape each value (`escapeHtml(title)`) or build the page with a templating
  library that escapes. The same form runs as `unescaped-html-value` (Python and Go) and
  `pmd/UnescapedHtmlValue` (Java and Kotlin).
  A `<word>` that follows a `--flag` in usage text is a placeholder, not markup.
- `nitpicker/no-compatibility-shim`: a doc comment with a `@deprecated` tag, and an exported
  `const Old = New`, `type Old = New` or `export { New as Old }` whose target `New` is also
  exported from the same module (two public names for one thing). Generic aliases, aliases of
  imports and of non-exported declarations are not reported, so `export { callee as wrapper }` of a
  function that is not itself exported (the form `no-forwarding-wrapper` recommends) stays
  allowed. Callers of a deprecated API are reported by `@typescript-eslint/no-deprecated`. In the
  JavaScript preset the `@deprecated` tag is already rejected as an unsupported JSDoc tag, so only
  the alias form is added.
- `nitpicker/untested-round-trip` (Python: `untested-round-trip`; Java and Kotlin:
  `pmd/UntestedRoundTrip`): two exported functions of one module, or two public methods of one
  exported class, that turn values into each other, when no test calls both. Pairs differ only by a
  direction word: `toX`/`fromX`, `dumps`/`loads`, `dump`/`load`, `encode`/`decode`,
  `serialize`/`deserialize`, `marshal`/`unmarshal`, `parse`/`format`, `pack`/`unpack`,
  `encrypt`/`decrypt`, `compress`/`decompress`, `escape`/`unescape`, alone or with the same rest
  (`encodeToken`/`decodeToken`, `parseDate`/`formatDate`); `toString`/`fromString` is not a pair. A
  test is one `it`, `test` or `specify` call (also `.each`, tagged `.each` tables, `.only` and the
  like) in a test file of the layout, with its callback inline or passed by name, counting the
  functions of test files that it calls, directly or through each other; names match by name.
  Abstract and `private` or `protected` methods, functions that are not exported, and CommonJS
  `module.exports` are not reported. The finding is on the later declaration. Allowed:
  `expect(decodeToken(encodeToken(value))).toEqual(value)` with values that need escaping or
  mapping. An exception goes in `exceptions` with the rule `nitpicker/untested-round-trip`.
- Naive datetimes have no rule in this preset. A `Date` is a UTC instant: it has no naive form and
  the standard library has no zone-aware replacement, so a check could only match literals. Reading
  the clock is already limited by `Date.now()` and `new Date()` in `domain/`, and a clock is passed
  in as a parameter.
- No `as`, `any`, or non-null assertions.
- `undefined` only for absent values. `null` only where a library or JSON requires it.
- No comments, except doc comments (`/** ... */`) on exported declarations and the members of
  exported types. They are allowed there, never required; the Java preset follows the same rule for
  Javadoc. Tool directives are allowed, except suppressions: ESLint's `noInlineConfig` blocks
  inline disables, and `@typescript-eslint/ban-ts-comment` bans `@ts-ignore`, `@ts-expect-error`
  (with or without a description) and `@ts-nocheck`. `noInlineConfig` alone does not cover
  TypeScript suppressions. A test that a type rejects a value asserts it with Vitest's
  `expectTypeOf(fn).parameter(0).not.toExtend<Value>()`, which counts as an assertion. Coverage and
  mutation ignore comments (`istanbul ignore`, `c8 ignore`, `v8 ignore`, `Stryker disable`) are
  suppressions too: `nitpicker/no-comments` reports them, and code that truly cannot be tested
  gets a reviewed exception for that rule in `nitpicker.config.json`. Even with that exception the
  comments never take effect: the coverage run strips `istanbul`/`c8`/`v8 ignore` hints before it
  measures, and a mutant a `Stryker disable` comment would hide is reported as an enforceable
  `mutation/mutant-ignored` finding that asks for the comment to go. Code that must stay out of
  mutation testing gets an `exceptions` entry for `mutant-ignored` with its paths instead.
- Test files get the suppression half of that rule: `noInlineConfig` is on, and `eslint-disable`,
  `@ts-*`, coverage and `Stryker` comments are reported. Ordinary comments stay allowed in tests.
- A doc comment has to say something the name does not. `nitpicker/no-comments` reports a doc
  comment on an exported declaration or exported type member whose description only restates the
  name: it splits the name into words (camelCase, PascalCase, snake_case, kebab-case, digits),
  drops stopwords (`the`, `a`, `of`, `get`, `returns`, `component`, `class`, `value`...), and reports when
  every remaining description word, with a crude `ing`/`ed`/`es`/`s` stem, is a word of the name
  (`/** Gets the user name. */ getUserName`, `/** The order id */ orderId`, `/** Button component */
Button`). `@param`, `@returns` and other tag lines are not part of the description, but a tag
  with text (`@param id the account`, `@returns the login name`, `@throws {RangeError} when ...`)
  says more, so a comment with one is not reported as restating; a tag with only a name or a
  type (`@param {string} id`, `@returns {string}`) is not text. Write the
  unit, the limit, the edge case or the reason (`/** Price in cents, rounded down. */`). A
  description longer than 10 lines for a member or 20 lines for a type, lists, tag lines, blank
  lines and code examples not counted (a fenced ` ``` ` or `~~~` block, or the body of an `@example`
  tag; a fence that is never closed counts as prose), is reported too: keep the non-obvious point
  and move the rest into names and types. Both
  checks are skipped in the JavaScript preset's JSDoc mode, which already bans JSDoc prose, and a
  doc comment that is needed as written gets an exception for the rule.
- The "no limit" integer overflow that the Java, Kotlin and Go presets report (`Integer.MAX_VALUE` plus an offset
  becoming a negative index) has no counterpart in the TypeScript and JavaScript presets: numbers are doubles, so a
  sum with `Number.MAX_SAFE_INTEGER` loses precision above 2^53 but never wraps to a negative value, and the
  sentinel idiom is `Infinity`, which stays an upper bound under addition; `Number.MAX_SAFE_INTEGER` arithmetic is not
  reported.
- `nitpicker/no-unchecked-response-json`: `await res.json()` (also `res.json()` returned, `(await fetch(url)).json()`
  and `.then((res) => res.json())`) on a response that comes from `fetch` (also `globalThis.fetch`), when nothing reads `res` before it: no `res.ok`, `res.status`, `res.headers`, no helper that is handed `res`.
  An error status from a proxy, a CDN or a gateway usually carries an HTML or empty body, so the call throws an opaque
  `SyntaxError: Unexpected token <` and the real status is lost. Not reported: a response received as a parameter (the caller owns the check), a read after any use of `res`, a read inside
  `try` with a `catch` or followed by `.catch(...)`, `res.text()` then a guarded `JSON.parse`, and clients that throw on a
  non-2xx status themselves (axios, ky, got). Allowed forms: `if (!res.ok) throw new Error(...)` first, or read `res.text()`
  and parse it in `try`. The same form runs as `UncheckedResponseBody` (Java and Kotlin), `unchecked-response-json`
  (Python) and `go-rules/unchecked-response-json` (Go).
- `nitpicker/no-nan-only-check`: `isNaN(x)` or `Number.isNaN(x)` used as a guard (the test of an `if`, `?:` or loop, a
  `!`, `&&` or `||` operand, a returned or assigned boolean) on a number that is the result of `Number(...)`,
  `parseFloat(...)`, a unary `+`, a division by something other than a non-zero literal, or a `*` or `**` of two
  non-literals (a local with one assignment, or the expression itself), when the enclosing function never mentions
  `isFinite`, `Number.isFinite` or `Infinity` and never compares the value with `<`, `>`, `<=` or `>=`. `Infinity` and
  `-Infinity` pass an `isNaN` check (`Number('1e309')`, `x / 0`), so the value goes on as a limit or an amount, or is
  written as `null` by `JSON.stringify`. `parseInt` and `Number.parseInt` results are not reported, since they are never
  infinite, nor is a function that also calls `parseInt`, `Math.min`, `Math.max`, `Number.isInteger` or
  `Number.isSafeInteger` (the value is clamped or truncated), a `+(value as Date)` conversion, or a probe on the
  parameter of a `.filter` callback. Allowed form: `Number.isFinite(x)`. The same form runs as `NanOnlyGuard` (Java and Kotlin), `nan-only-guard`
  (Python) and `go-rules/nan-only-guard` (Go).
- `nitpicker/no-negative-count`: `text.repeat(n)`, `new Array(n)` or `Array(n)` where `n` is a subtraction of two
  non-literals (also a sum that contains one, or a local with one assignment of that), with no guard. `String.prototype.repeat`
  and `Array` throw a `RangeError` for a negative count, so `' '.repeat(width - text.length)` fails once the text is wider
  than the column. Not reported: a right side that is a literal (`level - 1`), `Math.max(0, ...)` or `Math.abs(...)` around
  the subtraction, a sink inside an `if`, `?:` or `&&` whose test compares the two sides (or the local), an earlier `if`
  that leaves when it compares them, a subtraction of two literals, a left side named `max`, `largest`, `longest` or `lengths` or built with
  `Math.max`, and a right side computed with `Math.min`, `Math.round`, `Math.floor` or `Math.ceil`. Allowed forms: `Math.max(0, a - b)`, or compare
  first. The same form runs as `NegativeCountArgument` (Java and Kotlin) and `go-rules/negative-count` (Go); Python is not
  covered because `"x" * -1` returns an empty string.
- `nitpicker/no-index-bound-off-by-one`: a bounds check that lets `index === list.length` through before a read of
  `list[index]`. Rejecting form: `index > list.length` (also `list.size`, `list.count`, `list.size()`, or the reversed
  `list.length < index`) as an `||` operand or the test of an `if` whose branch leaves (`return`, `throw`, `continue`,
  `break`) and has no `else`, when `list[index]` is read in a later `||` operand or later in the same block. Accepting
  form: `index <= list.length` in an `&&` chain, `if`, `while` or `for` test whose later operand or body reads
  `list[index]`. `index` is a
  plain identifier and `list` an identifier or member chain. Not reported: insertion positions (`splice(index, 0, x)`,
  `slice(0, end)`, `list[index] = x`), reads of another array, a function that also checks `index >= list.length`,
  `index < list.length` or `index === list.length`, a function that reassigns `index`, and a branch that does not leave. Allowed form: `>=` to reject
  and `<` to accept. The same form runs as `IndexBoundOffByOne` (Java and Kotlin), `index-bound-off-by-one` (Python) and
  `go-rules/index-bound-off-by-one` (Go).
- `nitpicker/no-overflowing-backoff`: an exponential backoff delay that overflows for a large attempt count. Rejecting
  forms: `base * (1 << attempt)` wraps at 32 bits, so the delay turns negative or small, and `base * 2 ** attempt`
  grows to `Infinity` (`setTimeout` treats a delay above 2147483647 ms as 1 ms, so the retries spin), when `attempt`
  is a plain identifier that is not compared with a limit in the function and not capped by `Math.min`, and the product
  is not itself clamped by `Math.min`. An exponent such as `attempt - 1` counts as `attempt`. Not reported: a literal exponent, a bounded exponent and a
  clamped product.
  Allowed form: `Math.min(maxDelay, base * 2 ** Math.min(attempt, 10))`. The same form runs as `BackoffShiftOverflow`
  (Java and Kotlin) and `go-rules/backoff-shift-overflow` (Go).
- `nitpicker/no-wall-clock-elapsed`: elapsed time or a timeout measured with the wall clock. Rejecting form: a `const`
  or `let` assigned once from `Date.now()`, `new Date().getTime()`, `new Date().valueOf()` or `+new Date()` whose every
  read is a subtraction from another wall-clock read, when the difference is compared with `<`, `>`, `<=` or `>=` or
  passed to a `record`, `observe`, `timing`, `histogram` or `setTimeout` call. A field assigned from the wall clock
  (`this.start = Date.now()`, a name containing `start`, `begin` or `t0`) and later subtracted from a wall-clock read is
  reported on the subtraction. Not reported: a difference compared with a limit named for a gesture (`hold`, `tap`,
  `press`, `click`, `double`, `debounce`), a start that is also stored,
  sent or compared with a stored timestamp, and a variable that is reassigned. Allowed form: `performance.now()` for both
  ends. The same form runs as `WallClockElapsed` (Java and Kotlin), `wall-clock-elapsed` (Python) and
  `go-rules/wall-clock-elapsed` (Go).
