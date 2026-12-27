# Rust: nitpicker rules

The Rust rules nitpicker's own engine checks (`rust-rules/*`): forms of the shared design rules and rules from bugs fixed in the engine. This page lists 41 rules. [All pages](README.md).

The guide for these rules: [docs/rust-preset.md](../rust-preset.md).

Unless an entry says otherwise:

- **Presets:** Rust
- **Analyzers:** `rust`
- **Fix:** None: fix it by hand.

<a id="rust-rules-failed-read-as-empty"></a>

### `rust-rules/failed-read-as-empty`

Report-only. A read whose failure is turned into an empty answer (`unwrap_or_default`, `.ok()`, `if let Ok`, an `Err` arm that gives `None`), after which a removal is skipped although the function reports success, something is made a second time, or the stored value is overwritten.

- **Labels:** bug, persistence
- **Why it is on:** A database that does not answer then looks the same as "nothing found": the clean-up is reported as done, a second account is made, or settings are replaced with an empty list.
- **Allowed form:** Pass the failure on with `?`, tell the caller, stop the work, or return a result that tells "none" from "could not load". A log line alone is not enough. An insert that a unique key or `ON CONFLICT` refuses is fine.
- **Exception:** If this is intended, add `{"rule":"rust-rules/failed-read-as-empty","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-allocating-sort-key"></a>

### `rust-rules/no-allocating-sort-key`

Report-only. A `sort_by_key` or `sort_unstable_by_key` whose closure builds a new string, path or list, such as `|path| path.to_lowercase()` or `|row| row.name.clone()`.

- **Labels:** performance
- **Why it is on:** The sort calls the closure for both sides of every comparison, so a list of n items builds about 2 n log n keys. clippy has no lint for it.
- **Allowed form:** `sort_by_cached_key`, which builds one key per item, or `sort_by` on borrowed fields: `a.name.cmp(&b.name)`. Left alone: a clone whose type is not declared in the file, a closure with a call that is not known to be free of effects, and tests.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-allocating-sort-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-axum-path-syntax-mismatch"></a>

### `rust-rules/no-axum-path-syntax-mismatch`

A route whose parameters are written for another axum version: `/:id` with axum 0.8, `/{id}` with axum 0.7.

- **Labels:** bug
- **Why it is on:** Axum 0.8 panics on the old form when the router is built. Axum 0.7 takes `/{id}` as plain text, so the route never matches, and panics on `/{*rest}`.
- **Allowed form:** `/{id}` and `/{*rest}` from axum 0.8 on, `/:id` and `/*rest` before.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-axum-path-syntax-mismatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-blocking-call-in-async"></a>

### `rust-rules/no-blocking-call-in-async`

`std::thread::sleep`, or a `std::process::Command` run to its end, directly inside async code that runs on Tokio.

- **Labels:** reliability, performance
- **Why it is on:** Tokio runs many tasks on a few threads. A thread that sleeps or waits for a program runs none of them until it is done.
- **Allowed form:** `tokio::time::sleep(..).await`, `tokio::process::Command`, or `spawn_blocking`. The body of `#[tokio::main]` or of a `block_on`, tests, folders of command line tools and functions that print to the terminal are left alone. A blocking call inside a sync helper or closure is not seen.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-blocking-call-in-async","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-boolean-flag-parameter"></a>

### `rust-rules/no-boolean-flag-parameter`

Not run by the preset yet. A `bool` parameter of a `pub` or `pub(crate)` function that only picks what the function does, where every call writes `true` or `false` and both occur.

- **Labels:** simplification
- **Why it is on:** Not run by the preset: its findings are judged correct, but no real fix yet shows the gain (#5061).
- **Allowed form:** One function for each behaviour, or an enum that names them.
- **Exception:** The preset does not run this rule, so there is nothing to except.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-bypassed-collaborator"></a>

### `rust-rules/no-bypassed-collaborator`

A struct that is given a clock or a `reqwest::Client` and still reads the system clock or uses its own client in a method.

- **Labels:** bug, maintainability
- **Why it is on:** What the caller passes in, a test fake included, does not apply to that call.
- **Allowed form:** Use the field: `self.time.now()`, `self.client.get(..)`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-bypassed-collaborator","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `BypassedCollaborator`](java-pmd-nitpicker.md#pmd-bypassedcollaborator)

<a id="rust-rules-no-cancel-unsafe-select-in-loop"></a>

### `rust-rules/no-cancel-unsafe-select-in-loop`

A `tokio::select!` in a loop with a branch that reads or writes in several steps, such as `read_exact` or `read_line`, on a value that outlives the turn.

- **Labels:** bug
- **Why it is on:** When another branch finishes first the future is dropped with the bytes it already took, so the next turn reads from the middle of a message. A `write_all` dropped this way has sent only a part.
- **Allowed form:** Keep the future across turns (`pin!` it outside the loop), read in its own task and select on a channel, or use a cancellation safe call such as `read_buf`. Not reported when every other branch leaves the loop or gives the `select!` a constant such as `None`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-cancel-unsafe-select-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-dangling-raw-pointer"></a>

### `rust-rules/no-dangling-raw-pointer`

Not run by the preset yet. A raw pointer into a `Vec`, `String`, `VecDeque` or `BytesMut` read or written after the owner grew, was replaced or was dropped.

- **Labels:** bug
- **Why it is on:** Not run by the preset: no real bug fix that it reports has been found yet, only a seeded one (#3992).
- **Allowed form:** Take the pointer after the last change, or keep an index.
- **Exception:** The preset does not run this rule, so there is nothing to except.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-filtered-positional-pairing"></a>

### `rust-rules/no-filtered-positional-pairing`

A list that was filtered (`filter(..).collect()`, `retain`) paired by position with one that was not: zipped, read with one index, or read at a position found in the other.

- **Labels:** bug
- **Why it is on:** Filtering drops elements, so the positions of the two lists no longer line up and each item is paired with the wrong partner.
- **Allowed form:** Pair the lists before filtering, or filter the pairs.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-filtered-positional-pairing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `FilteredPositionalPairing`](java-pmd-nitpicker.md#pmd-filteredpositionalpairing), [TypeScript and JavaScript counterpart `nitpicker/no-filtered-positional-pairing`](typescript-nitpicker.md#eslint-nitpicker-no-filtered-positional-pairing)

<a id="rust-rules-no-formatted-sql-query"></a>

### `rust-rules/no-formatted-sql-query`

Text put between the quotes of an SQL string with `format!`, `+` or `push_str` (sqlx, tokio-postgres, postgres, deadpool-postgres, rusqlite, diesel).

- **Labels:** security, persistence
- **Why it is on:** A value with a quote in it ends the string, so the statement breaks or runs what the value says.
- **Allowed form:** Bind the value as a parameter, or double its quotes where the statement takes none (`CREATE ROLE ... PASSWORD`).
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-formatted-sql-query","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-handwritten-derive"></a>

### `rust-rules/no-handwritten-derive`

A hand-written `Clone`, `Copy`, `PartialEq` or `Hash` impl of a struct without generics that does, field by field, what `#[derive]` does.

- **Labels:** simplification
- **Why it is on:** The impl is code to read and keep in step, and a hand-written `eq` or `hash` silently skips a field added later.
- **Allowed form:** `#[derive(Clone, PartialEq, Hash)]` on the struct.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-handwritten-derive","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-hash-order-output"></a>

### `rust-rules/no-hash-order-output`

Items of a default-hasher `HashMap` or `HashSet`, in the order the hasher gave them, returned as a `String`, joined, written or compared in an assertion.

- **Labels:** reliability
- **Why it is on:** The hasher is seeded per process, so two runs of the same program give different text, and a test that compares it fails now and then.
- **Allowed form:** Sort the items before they are seen, or keep them in a `BTreeMap` or `BTreeSet`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-hash-order-output","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-http-client-per-call"></a>

### `rust-rules/no-http-client-per-call`

Report-only. A `reqwest` or `ureq` client built and used on every pass of a loop, in an iterator or stream closure, in an axum or actix handler, in a method, or in a function one of these calls.

- **Labels:** performance
- **Why it is on:** Each client has its own connection pool, so every request opens a new connection and repeats the TLS handshake.
- **Allowed form:** Build the client once and keep it in a field, the application state or a `LazyLock`. Left alone: constructors, `main`, command types, settings that come from a parameter or the item, cookie stores, a few fixed items and tests.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-http-client-per-call","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `SpringHttpClientPerCall`](java-pmd-nitpicker.md#pmd-springhttpclientpercall)

<a id="rust-rules-no-http-client-without-timeout"></a>

### `rust-rules/no-http-client-without-timeout`

A `reqwest` async client, a `ureq` agent, `reqwest::get`, a `ureq` request function or a `tonic` endpoint that connects, with no time limit.

- **Labels:** reliability
- **Library versions:** `reqwest` `<0.8.0 || >=0.10.0`: reqwest::Client and reqwest::get wait for an answer without a time limit (in 0.8 and 0.9 they block and give up after 30 seconds).
- **Why it is on:** A server that stops answering keeps the request, and the task that waits for it, forever. `reqwest::blocking` and `reqwest` 0.8 and 0.9 stop after 30 seconds on their own and are not reported.
- **Allowed form:** `.timeout(..)`, or `.connect_timeout(..)` with `.read_timeout(..)` for long downloads, on the client, the endpoint or the request, or `tokio::time::timeout(..)` around the request. When a client or a channel leaves the function, a limit on requests in the same file is accepted; a limit set only in another file is seen only when it is around every call of the function that sends.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-http-client-without-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `HttpWithoutTimeout`](java-pmd-nitpicker.md#pmd-httpwithouttimeout), [Python counterpart `http-without-timeout`](python-nitpicker.md#python-rules-http-without-timeout), [Go counterpart `go-rules/http-without-timeout`](go-nitpicker.md#go-rules-http-without-timeout)

<a id="rust-rules-no-ignored-failure-in-transaction"></a>

### `rust-rules/no-ignored-failure-in-transaction`

Report-only. A statement in a PostgreSQL transaction (sqlx, tokio-postgres, postgres, SeaORM, Diesel) whose failure is dropped or only logged before the transaction commits other writes.

- **Labels:** bug, persistence
- **Library versions:** `sqlx` `>=0.6.0 <0.10.0`: on PostgreSQL, a commit after a failed statement gives no error and keeps nothing (not checked). `tokio-postgres` `>=0.5.0 <0.8.0`: on PostgreSQL, a commit after a failed statement gives no error and keeps nothing (not checked). `postgres` `>=0.19.0 <0.20.0`: on PostgreSQL, a commit after a failed statement gives no error and keeps nothing (not checked). `sea-orm` `>=0.12.0 <3.0.0`: on PostgreSQL, a commit after a failed statement gives no error and keeps nothing (not checked). `diesel` `>=2.0.0 <3.0.0`: on PostgreSQL, a commit after a failed statement gives no error and keeps nothing (not checked). `diesel-async` `>=0.7.0 <0.11.0`: on PostgreSQL, a commit after a failed statement gives no error and keeps nothing (not checked).
- **Why it is on:** After a failed statement PostgreSQL refuses the rest of the transaction, and `commit()` still answers `Ok` while it keeps nothing. The function reports success and every write is gone.
- **Allowed form:** Pass the failure on with `?`, roll back and tell the caller, or run a statement that may fail in a savepoint (`tx.begin()`) or outside the transaction. `ON CONFLICT DO NOTHING` keeps an expected duplicate from failing.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-ignored-failure-in-transaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-ignored-global-init"></a>

### `rust-rules/no-ignored-global-init`

The result of a one-shot process-wide initialiser (`build_global`, `set_logger`, `set_global_default`, `try_init`) thrown away by `let _ =`, `.ok()`, a default or `drop`.

- **Labels:** reliability
- **Why it is on:** These calls fail when the process-wide instance was already set, and then the settings they carry never apply. Dropping the error hides that.
- **Allowed form:** Handle or report the error.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-ignored-global-init","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-inherited-git-environment-in-tests"></a>

### `rust-rules/no-inherited-git-environment-in-tests`

Test code that runs a writing or unreadable `git` command in another folder with the parent environment.

- **Labels:** tests, bug
- **Why it is on:** Under a git hook `GIT_DIR` wins over the folder, so the write lands in the repository the hook runs in.
- **Allowed form:** Call `env_remove` for every `GIT_` variable before the command runs. A file that names those variables or clears the environment is left alone.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-inherited-git-environment-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `GitWithInheritedEnvironmentInTest`](java-pmd-nitpicker.md#pmd-gitwithinheritedenvironmentintest), [TypeScript and JavaScript counterpart `nitpicker/no-inherited-git-environment`](typescript-nitpicker.md#eslint-nitpicker-no-inherited-git-environment)

<a id="rust-rules-no-io-in-loop"></a>

### `rust-rules/no-io-in-loop`

Not run by the preset yet. A database query (sqlx, diesel, tokio-postgres, sea-orm) or Redis read run once per item of a loop, iterator closure or stream, directly or through a project function or method, that one statement for all items could replace.

- **Labels:** performance, persistence
- **Why it is on:** Not run by the preset: new projects still bring up a few debatable or wrong findings (#5142).
- **Allowed form:** One statement for all items: `= any($1)`, `eq_any`, `is_in`, `unnest`, several `VALUES` rows, or `mget` for Redis.
- **Exception:** The preset does not run this rule, so there is nothing to except.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-lock-taken-twice"></a>

### `rust-rules/no-lock-taken-twice`

A method that locks a `Mutex` or `RwLock` field of `self` (std, parking_lot, tokio) while it, or a method that reaches it through calls on `self`, still holds the guard.

- **Labels:** bug, reliability
- **Why it is on:** These locks cannot be taken twice by one thread or task: the second call waits for the first guard, which is never dropped, so the method never returns.
- **Allowed form:** Drop the guard first (a block or `drop`), or pass the locked value to the method instead of locking again.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-lock-taken-twice","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-moving-image-in-tests"></a>

### `rust-rules/no-moving-image-in-tests`

A test starts a testcontainers image that a registry publishes, such as `redis` or `postgres`, at the tag `latest`.

- **Labels:** tests, reliability
- **Why it is on:** The registry decides which version runs, so the same commit starts passing or failing when a new image is published.
- **Allowed form:** Name the version you test against, such as `with_tag("17.2")`, or keep the one the module image pins.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-moving-image-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-opposite-lock-order"></a>

### `rust-rules/no-opposite-lock-order`

Two methods of one type, or two runs of one method, that take the same two `Mutex` or `RwLock` fields of `self` (std, parking_lot, tokio) in opposite orders, the second while the first is held.

- **Labels:** bug, reliability
- **Why it is on:** When two threads or tasks run the two methods at the same moment, each holds the lock the other waits for, and neither goes on. Tests that run the methods one after the other pass.
- **Allowed form:** Take the two locks in one order in every method, or drop the first guard before the second lock. Methods with `&mut self` and private helpers that only those call, locks that both sides only read, methods that a common third lock keeps apart, and `init` methods are not reported.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-opposite-lock-order","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-regex-compiled-per-call"></a>

### `rust-rules/no-regex-compiled-per-call`

A constant `Regex`, `RegexSet` or `Selector` compiled again for every item of a loop or iterator.

- **Labels:** performance
- **Why it is on:** Compiling costs far more than matching, and no loop is visible where the compile is.
- **Allowed form:** Compile it once in a `static` `LazyLock`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-regex-compiled-per-call","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-repeated-keyed-scan"></a>

### `rust-rules/no-repeated-keyed-scan`

Inside a loop over one collection, a scan of another (`find`, `position`, `any`, `filter`) for the entry whose key equals a key of the element, also in a function or method the loop calls.

- **Labels:** performance
- **Why it is on:** The scan runs once per element, so the loop is quadratic where one map lookup would do.
- **Allowed form:** Build a `HashMap` from the key once before the loop, or keep one beside the list, and look it up.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-repeated-keyed-scan","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `RepeatedKeyedScan`](java-pmd-nitpicker.md#pmd-repeatedkeyedscan), [TypeScript and JavaScript counterpart `nitpicker/no-repeated-keyed-scan`](typescript-nitpicker.md#eslint-nitpicker-no-repeated-keyed-scan)

<a id="rust-rules-no-replacing-collection-merge"></a>

### `rust-rules/no-replacing-collection-merge`

A map whose values are collections (`HashMap<K, Vec<V>>`) merged with `extend`, or by an unguarded `insert` of the values of another map.

- **Labels:** bug
- **Why it is on:** A key both maps hold keeps only the collection of the other map, so the values it had are lost.
- **Allowed form:** `into.entry(key).or_default().extend(values)`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-replacing-collection-merge","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `ReplacingCollectionMerge`](java-pmd-nitpicker.md#pmd-replacingcollectionmerge), [TypeScript and JavaScript counterpart `nitpicker/no-replacing-collection-merge`](typescript-nitpicker.md#eslint-nitpicker-no-replacing-collection-merge)

<a id="rust-rules-no-shadowed-untagged-variant"></a>

### `rust-rules/no-shadowed-untagged-variant`

A variant of a `#[serde(untagged)]` enum that an earlier variant always wins: every object it reads also reads as the earlier one, or the earlier one wraps a catch-all (`serde_json::Value`, `toml::Value`, `IgnoredAny`).

- **Labels:** bug
- **Why it is on:** Serde tries the variants of an untagged enum in order and keeps the first that reads the input, so the later variant is never produced and its extra fields are silently lost.
- **Allowed form:** Put the more specific variant first, and a catch-all last.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-shadowed-untagged-variant","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-shared-temp-path-in-tests"></a>

### `rust-rules/no-shared-temp-path-in-tests`

Two tests of one file remove a temp path that both build under the same name, from literals, the process id and the same arguments.

- **Labels:** tests, reliability
- **Why it is on:** Tests of one binary run at the same time in one process, so one test removes the file the other is about to read.
- **Allowed form:** Add a per-call counter to the name, or make a new folder for each call.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-shared-temp-path-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-shrinking-worklist-join"></a>

### `rust-rules/no-shrinking-worklist-join`

A work-list loop that queues a successor when its stored state changed, where the stored state is replaced by one predecessor's output, or joined while the transfer removes facts from a copy of the state depending on what it holds.

- **Labels:** bug
- **Why it is on:** The loop stops on "nothing changed", so a later, smaller contribution overwrites a larger one from another predecessor, and the loop can stop early or never.
- **Allowed form:** Join each contribution with the stored state, or keep the last output per edge and recompute the input of a node from all of them.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-shrinking-worklist-join","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `ShrinkingWorklistJoin`](java-pmd-nitpicker.md#pmd-shrinkingworklistjoin), [TypeScript and JavaScript counterpart `nitpicker/no-shrinking-worklist-join`](typescript-nitpicker.md#eslint-nitpicker-no-shrinking-worklist-join)

<a id="rust-rules-no-silent-error-drop"></a>

### `rust-rules/no-silent-error-drop`

Report-only. The error of a call made for what it changes thrown away: a file write, rename or copy, writing to a `File`, a `Command`, or a function of the project that returns a `Result`, behind `let _ =`, `.ok();`, a default, `drop`, an empty failure branch or a task nobody keeps.

- **Labels:** reliability
- **Why it is on:** The change may not have happened, and nobody knows.
- **Allowed form:** Return it with `?`, or log it. An `Err` arm that names the expected error is left alone, and so are removing a file, creating a folder, a send on a channel, the terminal and `Drop`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-silent-error-drop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-skipped-pool-settings"></a>

### `rust-rules/no-skipped-pool-settings`

Parallel work (`par_iter`, `rayon::join`) that runs outside the worker pool configured with `stack_size` or `num_threads`, or before `build_global()` sets up the global pool.

- **Labels:** reliability
- **Why it is on:** Work outside `pool.install(..)` runs on the global pool, and work before `build_global()` starts the global pool with default settings, so the larger stack or the thread count silently does not apply.
- **Allowed form:** Run the work inside `pool.install(..)`, and build the global pool before any parallel work.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-skipped-pool-settings","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-sleep-before-assertion-in-tests"></a>

### `rust-rules/no-sleep-before-assertion-in-tests`

`std::thread::sleep` or an awaited `tokio::time::sleep` in the body of a test, followed by an assertion. Left alone: tests that read `elapsed()` or pause tokio time.

- **Labels:** tests, reliability
- **Why it is on:** The fixed time is too short on a slow machine and wasted on a fast one.
- **Allowed form:** Join the task, read from a channel, poll with a deadline, or pause tokio time (`start_paused = true`).
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-sleep-before-assertion-in-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `FixedSleepInTest`](java-pmd-nitpicker.md#pmd-fixedsleepintest), [TypeScript and JavaScript counterpart `nitpicker/no-fixed-sleep-synchronization`](typescript-nitpicker.md#eslint-nitpicker-no-fixed-sleep-synchronization), [Python counterpart `sleep-in-test`](python-nitpicker.md#python-rules-sleep-in-test), [Go counterpart `go-rules/sleep-in-test`](go-nitpicker.md#go-rules-sleep-in-test)

<a id="rust-rules-no-test-without-assertion"></a>

### `rust-rules/no-test-without-assertion`

A test with no assertion, `?`, `unwrap`, index, `#[should_panic]`, `Result` return, checking helper, unknown macro or awaited handle.

- **Labels:** tests
- **Why it is on:** It passes whatever the code under test returns. A checking helper is one of the same file, one named for a check (`assert`, `check`, `verify`, `expect`) or one of a helper module (`common`, `support`, a `mod` of the file); an asserting function elsewhere under another name is not seen.
- **Allowed form:** Assert on the result or on the effect.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-test-without-assertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Python counterpart `test-without-assertion`](python-nitpicker.md#python-rules-test-without-assertion), [Go counterpart `go-rules/test-without-assertion`](go-nitpicker.md#go-rules-test-without-assertion)

<a id="rust-rules-no-unbounded-input-allocation"></a>

### `rust-rules/no-unbounded-input-allocation`

An allocation sized by a number of 32 bits or more decoded from input (`read_u32`, `get_u64`, `u32::from_be_bytes`, `u32::decode`) with no bound before it.

- **Labels:** security, reliability
- **Why it is on:** A peer that sends `0xFFFFFFFF` makes the process allocate gigabytes, or abort, before any payload arrives.
- **Allowed form:** Reject a size over a limit first, or take the `min` of it and a limit.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unbounded-input-allocation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unbuffered-file-io"></a>

### `rust-rules/no-unbuffered-file-io`

Report-only. A `std::fs::File` or `tokio::fs::File` written or read in small pieces, or given to `serde_json`, `bincode`, `ciborium` or `rmp_serde`, with no buffer in between.

- **Labels:** performance
- **Why it is on:** A file has no buffer of its own, so every small write or read is a system call. A serializer makes thousands of them.
- **Allowed form:** Wrap the file in `BufWriter` and call `flush()` after the last write, or in `BufReader`. Left alone: blocks of unknown size, a few fixed items, loops that wait, a flush or sync after every record, seeks, reads from a `&mut File` parameter and tests.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unbuffered-file-io","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unchecked-byte-slice"></a>

### `rust-rules/no-unchecked-byte-slice`

A string sliced at a byte offset that is not known to be a char boundary: an offset passed in, stored in a field, taken from a different string, or moved by arithmetic.

- **Labels:** bug
- **Why it is on:** Slicing a `str` panics when an end falls inside a multi-byte character. Offsets found in the same string (`find`, `char_indices`, `len`) are boundaries; offsets from elsewhere work on ASCII and panic on the first multi-byte text.
- **Allowed form:** `text.get(a..b)`, `char_indices`, or `floor_char_boundary`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unchecked-byte-slice","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unchecked-response-json"></a>

### `rust-rules/no-unchecked-response-json`

A `reqwest` answer decoded with `.json()` before its HTTP status is checked, as a type that has no field for an error.

- **Labels:** bug, reliability
- **Why it is on:** `send()` succeeds on a 4xx or 5xx answer. The error answer then fails as a decode error, or reads as empty fields, and the status is lost.
- **Allowed form:** `.error_for_status()?` before `.json()`, or a check of `.status()`. A type with a field such as `error`, `code` or `status`, an enum, a decode error that is dropped (`.ok()`, `if let Ok`) and a `reqwest-middleware` client, which may check the status itself, are not reported.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unchecked-response-json","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `UncheckedResponseBody`](java-nitpicker.md#pmd-uncheckedresponsebody), [TypeScript and JavaScript counterpart `nitpicker/no-unchecked-response-json`](typescript-nitpicker.md#eslint-nitpicker-no-unchecked-response-json), [Python counterpart `unchecked-response-json`](python-nitpicker.md#python-rules-unchecked-response-json), [Go counterpart `go-rules/unchecked-response-json`](go-nitpicker.md#go-rules-unchecked-response-json)

<a id="rust-rules-no-uncommitted-transaction"></a>

### `rust-rules/no-uncommitted-transaction`

A transaction (sqlx, tokio-postgres, postgres, rusqlite) that writes and reaches a success exit without `commit()`.

- **Labels:** bug, persistence
- **Why it is on:** Dropping a transaction rolls it back, so the function returns success and the writes are gone.
- **Allowed form:** Commit before the success exit, or call `rollback()` where undoing is meant.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-uncommitted-transaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unflushed-async-writer"></a>

### `rust-rules/no-unflushed-async-writer`

A `tokio::fs::File`, or a Tokio `BufWriter` or `BufStream`, that is written and then dropped without `flush`.

- **Labels:** bug
- **Why it is on:** The last write to a Tokio file still runs in the background when `write_all` returns, and a buffered writer keeps its bytes until it is flushed. Dropping either loses the error or the bytes, and a reader may see a short file.
- **Allowed form:** `flush`, `shutdown`, `sync_all`, `sync_data` or `into_std` after the last write, `tokio::io::copy` into the writer, or handing the writer on. A `flush` on only some of the paths is accepted.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unflushed-async-writer","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unreadable-skipped-field"></a>

### `rust-rules/no-unreadable-skipped-field`

A field of a type that derives both `Serialize` and `Deserialize`, left out by `skip_serializing_if` with no `default`, that is not an `Option`.

- **Labels:** bug
- **Why it is on:** When the field is skipped the output omits it, and reading that output back fails with "missing field".
- **Allowed form:** `#[serde(default, skip_serializing_if = "..")]`, or a type-wide `default`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unreadable-skipped-field","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unused-public-item"></a>

### `rust-rules/no-unused-public-item`

Report-only. A `pub` function, method, type, trait, constant or static in the library of a package that is not published (`publish = false`), named nowhere else in the repository.

- **Labels:** simplification
- **Why it is on:** rustc reports dead code only when no other crate could use it, so an unused `pub` item of a workspace library stays unseen. It is read, compiled and kept working for nobody.
- **Allowed form:** Delete it. Any mention of the name in another place of the repository silences the rule, and so do an attribute that may use the item (`#[no_mangle]`, `#[tauri::command]`), `#[allow(dead_code)]` and three or more constants of one type in a module.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unused-public-item","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-vec-front-shift-in-loop"></a>

### `rust-rules/no-vec-front-shift-in-loop`

`v.remove(0)` or `v.insert(0, x)` inside a loop on a vector declared outside it: a work list drained from the front, or leading items stripped or prepended one at a time.

- **Labels:** performance
- **Why it is on:** Each call shifts every element of the vector, so a loop of n passes costs O(n^2). clippy only covers `pop()` from the back.
- **Allowed form:** A `VecDeque` with `pop_front` or `push_front`, `drain(..k)` once after the loop, or push and `reverse()` once.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-vec-front-shift-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-work-before-early-exit"></a>

### `rust-rules/no-work-before-early-exit`

In a loop body or a per-element callback, an expensive call (file read, parse, lookup, collect) stored right before a cheap test that leaves the element without reading it.

- **Labels:** performance
- **Why it is on:** The expensive call is paid for every element the cheap test throws away.
- **Allowed form:** Make the cheap test first, then do the work.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-work-before-early-exit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `WorkBeforeEarlyExit`](java-pmd-nitpicker.md#pmd-workbeforeearlyexit), [TypeScript and JavaScript counterpart `nitpicker/no-work-before-early-exit`](typescript-nitpicker.md#eslint-nitpicker-no-work-before-early-exit), [Python counterpart `work-before-early-exit`](python-nitpicker.md#python-rules-work-before-early-exit)
