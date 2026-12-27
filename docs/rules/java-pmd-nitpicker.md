# Java and Kotlin: PMD rules nitpicker adds

The rules nitpicker writes for PMD and runs next to its own: the review rules for main and test sources and the Spring and JPA rules, for Java sources in the Java and Kotlin presets. This page lists 316 rules. [All pages](README.md).

The guide for these rules: [docs/java-preset.md](../java-preset.md).

In the Java preset, an entry of `exceptions` names a finding as it prints, `<tool>/<rule>` with one of the tools `pmd`, `spotbugs`, `errorprone`, `archunit`, `effects`, `google-java-format`, `palantir-java-format`, `jacoco`, `checkstyle`, `crap`, `duplicates`, `pit`, `structure`, `coupling`, `javac`, `forbiddenapis`, `dependencies`, `spring` and `test-runtime`, or one of these rules: `function-lines-limit`, `function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`, `function-complexity-limit`, `crap-score-limit`, `crap-coverage-unknown`, `changed-branch-coverage`, `mutant-survived`, `mutant-nocoverage`, `duplicate-clone`, `stability-direction`, `package-cycle`, `no-production-runtime`, `file-lines-limit`, `line-length-limit`, `folder-files-limit`, `slow-test`, `committed-env-file`, `committed-private-key`, `committed-binary`, `large-file`, `committed-build-output`, `committed-minified-bundle`, `migration-order`, `migration-hardcoded-name`, `migration-changed`, `migration-not-null`, `test-asserts-a-mock`, `start-schema-push`, `foreign-key-index`, `field-limit-mismatch`, `musl-default-allocator`, `lint-check-suppressed-everywhere`, `pmd-xpath-rule-mistake`, `only-end-to-end-covered`, `new-member-hits-default`, `co-change`, `duplicate-definition`, `exported-name-collision`, `sibling-copy-edit`, `near-duplicate`, `decided-condition`, `duplicate-branch`, `result-slip`, `integer-slip`, `shorter-condition`, `shared-used-by-one-feature`, `feature-internal-import`, `shared-imports-feature`, `feature-cycle`, `foreign-feature-persistence`, `test-only-export`, `doc-comment-content`, `test-console-output`, `mutable-state-escape`, `context-threading`, `caller-protocol`, `protocol-contract`, `forwarding-chain`, `disjoint-consumer-groups`, `data-clump`, `repeated-policy-decision`, `foreign-state-decision`, `shallow-module`, `refused-member`, `pass-through-module`, `repeated-format`, `restated-list`, `second-library`, `repeated-condition`, `conflicting-default`, `library-copy`, `repeated-conversion`, `repeated-block`, `unread-setting`, `folder-depth-limit`, `class-methods-limit`, `class-fields-limit` and `inheritance-depth-limit`. The Kotlin preset takes the same `<tool>/<rule>` form for the Java sources of a mixed module.

Unless an entry says otherwise:

- **Presets:** Java and Kotlin
- **Analyzers:** `java` (Java); `kotlin` (Kotlin)
- **Builds:** Gradle and Maven
- **Why it is on:** A PMD rule nitpicker defines: it names one allowed form where the language offers several, and reports the other forms.
- **Fix:** None: fix it by hand.

<a id="pmd-affixlengthmismatch"></a>

### `pmd/AffixLengthMismatch`

In main sources: a `String.substring` with a literal offset that does not match the affix tested just before on the same variable, in the branch of an `if`, a ternary or the right side of `&&`, or after an early `return` or `throw` on the negated test. Two forms: a scheme-like prefix (letters and digits ending in `://` or `:`, such as `file://` or `mailto:`) tested with `x.startsWith(...)` and cut with a one-argument `x.substring(N)` where `N` is exactly one less than the literal's length (`path.substring(6)` after `"file://"` keeps a slash); and both ends tested (`startsWith` or `charAt(0)`, and `endsWith` or `charAt(x.length() - 1)`) followed by `x.substring(a, x.length() - M)` with `a` of 1 or more where `a` or `M` differs from the length tested (`s.substring(1, s.length() - 2)` after the closing quote check drops a character of the value). The code runs and returns an off-by-one value. Cut `"file://".length()`, or `x.length() - 1` after one closing quote. Allowed: an offset computed from the literal, an offset equal to the literal's length or longer (`"Key:"` with `substring(5)` skips a space), a prefix ending in a dot or any other symbol (`"com."` with `substring(3)` keeps the dot), a prefix that is not scheme-like (`*.`, `/META-INF/`, `get`), any other test of the same variable in the same condition (a separator check after the prefix), a variable offset, and a variable that is assigned in the method. A suffix tested alone and lengths held in a variable (`length - 2`) are not read.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This substring cuts a different number of characters than the prefix or suffix the code has just tested, so the result keeps a piece of the affix or loses a character of the value (path.startsWith("file://") then path.substring(6) keeps a slash; a quoted string cut with substring(1, s.length() - 2) loses its last character). The code runs and returns a value that is off by one. Cut exactly what was tested: path.substring("file://".length()), s.substring(1, s.length() - 1), or keep the affix in a constant that both the test and the cut use. Right code is not reported: an offset taken from the literal ("file://".length()), an offset equal to the tested length, and a prefix followed by another test of the same value, such as a separator check.
- **Exception:** If this is intended, add `{"rule":"pmd/AffixLengthMismatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-allornothingbatch"></a>

### `pmd/AllOrNothingBatch`

In main sources: one failing input does not discard a whole batch. Reported: `files.stream().map(this::read).toList()` (or `.collect(...)`, `.toArray(...)`), and `forEach` over a stream or collection, where the collection is a variable, field or getter named `files`, `paths`, `filePaths`, `fileNames`, `modules`, `projects` or `packages` (or ending in one of them, as in `sourceFiles`) and the method reference (`this::read`, `Batches::read`) or lambda calls a method of the same class that rethrows a parse or read failure unchecked (`throw new UncheckedIOException(e)` or another `RuntimeException` inside a `catch` of an `IOException`, `ParseException`, `UncheckedIOException` or a `*ProcessingException`) or throws in the `default ->` branch of a switch. One bad input then aborts the stream and loses every finished result. Not reported: a stream inside a `try` with a `catch`, `map` whose result is not collected, other collections, helpers of another class or helpers that return a per-input result. TypeScript and JavaScript have `nitpicker/no-all-or-nothing-batch`. Limits: a helper reached through another method, and a failure thrown outside a `catch` or a `default ->` branch, are not followed.

- **Labels:** reliability
- **Scope:** Main and test sources.
- **Allowed form:** One input that fails here aborts the whole stream and discards the results of every other input, because the helper rethrows the failure as an unchecked exception. Decide per input: catch the failure in the lambda or helper and return a skipped-input or error result, then fail at the end if the caller needs that. An exception fits only when one bad input must void the whole batch.
- **Exception:** If this is intended, add `{"rule":"pmd/AllOrNothingBatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-alwaysfailingassertion"></a>

### `pmd/AlwaysFailingAssertion`

This assertion always fails. Call fail("reason") if the test must not get here, or assert the value the code produces.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/AlwaysFailingAssertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-annotationattributenotresolved"></a>

### `pmd/AnnotationAttributeNotResolved`

In main sources: in one method, two or more `String` or `String[]` attributes of the same annotation instance (`listener.topics()`, `listener.group()`) are passed through a call named `resolve*` or `evaluate*` (`resolveEmbeddedValue`, `resolveStringValue`, `resolvePlaceholders`), and another `String` or `String[]` attribute of that instance is passed on as a call or constructor argument without it, and is not resolved anywhere in the method. A placeholder or SpEL expression in that attribute is then used literally. Resolve it like its siblings. Reads that only test the value (`hasText`, `equals`, `isEmpty`, log calls) are not reported.

- **Labels:** bug, spring
- **Scope:** Main sources only.
- **Allowed form:** This annotation attribute is used as it is, while other attributes of the same annotation instance in this method go through resolve(...), resolveEmbeddedValue, resolveStringValue, resolvePlaceholders or evaluate(...). A property placeholder or SpEL expression in its value is then taken literally. Resolve it like its siblings: endpoint.setConsumes(resolve(listener.consumes())). An attribute that is meant to be literal (a class name, an id) can stay raw; then read it before the resolved ones or pass it to a method that documents it as literal.
- **Exception:** If this is intended, add `{"rule":"pmd/AnnotationAttributeNotResolved","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-assertionincontrolflow"></a>

### `pmd/AssertionInControlFlow`

Assert unconditionally: an assertion in a branch, loop or iterating callback (forEach, map, filter), also in a helper the test calls, does not run when the branch is not taken or the collection is empty. Assert the whole collection at once, use a parameterized test (@ParameterizedTest) for a table of cases, or assertAll(() -> ..., () -> ...). A loop with a literal count (for (int i = 0; i \< 3; i++), IntStream.range(0, 3)) and a do-while always run and are fine.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/AssertionInControlFlow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-assertnotnullwrongcheck"></a>

### `pmd/AssertNotNullWrongCheck`

In main sources: a call of Spring `org.springframework.util.Assert.notNull` or `isNull` whose first argument is a `boolean` or number (a primitive variable, a comparison, `!x`, `a && b`, `instanceof`), which is boxed and never null, so the assertion always passes; or a `notNull(text, "... must not be empty")` call on a `String`, `CharSequence`, `Collection` or `Map` whose message says it must not be empty or blank, which a non-empty check was meant for. Use `Assert.isTrue(count >= 0, "...")`, `Assert.hasText`, `Assert.hasLength` or `Assert.notEmpty`. `Assert.notNull(object, "...")` on a reference, a message that only says `null`, and the Guava and `Objects` forms (reported by `errorprone/UnnecessaryCheckNotNull`) are not reported.

- **Labels:** bug, spring
- **Scope:** Main sources only.
- **Allowed form:** The Spring methods Assert.notNull and Assert.isNull test for null, but this call checks something else: a boolean or number is boxed and never null, and a String, Collection or Map whose message says empty or blank passes when it is empty. The assertion always holds and the invalid value goes through. Test the condition with Assert.isTrue(count >= 0, "count must not be negative"), and use Assert.hasText(name, "name must not be empty"), Assert.hasLength or Assert.notEmpty for text and collections. Assert.notNull(name, "name must not be null") on its own is fine.
- **Exception:** If this is intended, add `{"rule":"pmd/AssertNotNullWrongCheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-atomicgetthenset"></a>

### `pmd/AtomicGetThenSet`

In main sources: a `set` call on an `AtomicInteger`, `AtomicLong`, `AtomicBoolean` or `AtomicReference` field (read by its bare name or through `this.`, not a local, outside `synchronized` and outside a method that takes a lock) whose argument reads the same field with `get()` (`x.set(Math.max(x.get(), v))`), or a `flag.set(true)` or `set(false)` statement in a block of two or more statements that an `if` runs (its then or else block) when its condition is `flag.get()` or `!flag.get()`. Each call is atomic, the pair is not: another thread writes in between, so an update is lost or two threads both run the guarded block. Use `incrementAndGet`, `addAndGet`, `updateAndGet`, `accumulateAndGet` or `compareAndSet`. A line that runs only in a framework start hook, such as a singleton bean's `@PostConstruct`, is not reported (see the tools and reports page), and on the engine neither is one in a start-up hook that runs once on one thread (a runner, `afterSingletonsInstantiated`, a start-up event listener, `Lifecycle.start`, a Play plugin's start hooks) or a private helper only such hooks call.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** This atomic field is read with get() and then written with set() in two steps: x.set(f(x.get())), or a check of !flag.get() whose block calls flag.set(true). Each call is atomic, the pair is not, so another thread can write between them: an update is lost, or two threads both pass the check and both run the block. Use one atomic call: incrementAndGet, addAndGet, updateAndGet(v -> f(v)) or accumulateAndGet for an update, and a check of flag.compareAndSet(false, true) for a check then act. An exception fits a field that only one thread writes.
- **Exception:** If this is intended, add `{"rule":"pmd/AtomicGetThenSet","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-backtrackingregex"></a>

### `pmd/BacktrackingRegex`

In main sources: the same literal patterns with nested or overlapping quantifiers that backtrack super-linearly (`"(\\s*\\w+)*x"`).

- **Labels:** performance, security
- **Scope:** Main sources only.
- **Allowed form:** Rewrite this regex without nested or overlapping quantifiers, or use a String method: it backtracks super-linearly on some inputs. An exception fits only when the input is bounded and trusted.
- **Exception:** If this is intended, add `{"rule":"pmd/BacktrackingRegex","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-bigdecimalexactdivide"></a>

### `pmd/BigDecimalExactDivide`

In main sources: a call of `BigDecimal.divide(BigDecimal)` (one argument, resolved signature) whose divisor is not provably a terminating decimal. Left out: a divisor that is `BigDecimal.TEN`, `ONE` or `TWO`, `BigDecimal.valueOf(n)`, `valueOf(unscaled, scale)` or `new BigDecimal("n")` of a literal whose only prime factors are 2 and 5 (`100`, `0.5`, `4`, `valueOf(25, 2)`, `"1E+2"`; an exponent is ignored), also when held in a local initialised that way, an upper-case constant with such a value declared in the same file (a constant declared in another file is left out, its value is unknown), a divisor that is, or is a local initialised from, `Math.pow(10, ...)`, `BigDecimal.TEN.pow(...)`, `BigDecimal.valueOf(10).pow(...)` or `scaleByPowerOfTen(...)` on `ONE`, `TEN`, `valueOf(1)` or `valueOf(10)` (a `pow(10)` or `scaleByPowerOfTen` on any other value is reported), and a call in the `try` body of a `try` that catches `ArithmeticException`, `Exception`, `RuntimeException` or `Throwable`. The one-argument `divide` returns the exact quotient and throws `ArithmeticException` (non-terminating decimal expansion) on `1 / 3`, so it passes round test values and fails on the first amount that does not divide evenly. Use `divide(divisor, 2, RoundingMode.HALF_EVEN)` or `divide(divisor, MathContext.DECIMAL64)`.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** BigDecimal.divide(divisor) with one argument returns the exact quotient and throws an ArithmeticException (Non-terminating decimal expansion) when there is none, as for 1 divided by 3. It passes every test with round amounts and fails in production on the first value that does not divide evenly. Pass a scale and a rounding mode: total.divide(parts, 2, RoundingMode.HALF_EVEN), or a MathContext. An exception fits a divisor that is always a power of ten, or a constant from another file that is known to terminate.
- **Exception:** If this is intended, add `{"rule":"pmd/BigDecimalExactDivide","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-blockingincompletionstage"></a>

### `pmd/BlockingInCompletionStage`

In main sources: a wait inside the lambda of a non-`Async` stage of a `CompletionStage` (`thenAccept`, `thenApply`, `thenCompose`, `thenRun`, `thenCombine`, `thenAcceptBoth`, `whenComplete`, `handle`, `exceptionally`, `applyToEither`, `acceptEither`): `join()` on a `CompletableFuture`, `get()` on a `Future` (also with a timeout other than a literal `0`), `CountDownLatch.await`, `BlockingQueue.take`/`put` (a `put` on a queue created as an unbounded `LinkedBlockingQueue`, `LinkedBlockingDeque` or `LinkedTransferQueue` does not wait), `Semaphore.acquire`, `Thread.sleep` (not `sleep(0)`). Such a stage runs on the thread that completes its source, often a Netty I/O thread or a client callback thread, so the wait stalls every other task queued there and can deadlock when the awaited work needs the same thread. Allowed: the `Async` variant with an executor (`thenAcceptAsync(fn, executor)`), `getNow`, returning the next stage from `thenCompose`. Not reported: a wait in a nested lambda or anonymous class (it runs elsewhere), a `get`/`join` on a future that the stage's own source chain mentions, on a lambda parameter or loop variable, on a future the method combines with `allOf`, `anyOf` or `waitForAll`, one the lambda checks with `isDone()`, or one initialised with `completedFuture`, `failedFuture` or `completedStage`. Waits inside project helpers and listener callbacks (Netty handlers, `Watcher.process`) are not followed.

- **Labels:** performance, async
- **Scope:** Main sources only.
- **Allowed form:** Hand the wait to an executor or compose instead of blocking: use the Async variant with an executor (source.thenAcceptAsync(value -> save(value), executor)), return the next stage from thenCompose instead of calling join() on it, or read an already completed future with getNow(null). A stage without the Async suffix runs on the thread that completes its source future, often a Netty I/O thread or a client callback thread, so a get(), join(), await(), take() or sleep() here stalls every other task queued on that thread and can deadlock when the awaited work needs the same thread. An exception fits when the source always completes on a pool made for blocking work.
- **Exception:** If this is intended, add `{"rule":"pmd/BlockingInCompletionStage","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-booleanflagparameter"></a>

### `pmd/BooleanFlagParameter`

In main sources: a public method of a public type whose primitive `boolean` parameter is the condition of an `if`, `while`, `do`, `for` or ternary (also through `!`, `&&`, `||` or `== true`), and is never assigned.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** This boolean parameter switches the method between two behaviors, so a call like send(order, true) does not say what it does. Split the method in two, one for each value of the flag, or pass an enum that names each behavior.
- **Exception:** If this is intended, add `{"rule":"pmd/BooleanFlagParameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-bufferneverreleased"></a>

### `pmd/BufferNeverReleased`

In main sources: a local variable of type `io.netty.buffer.ByteBuf` initialized from an allocating call (`alloc().buffer()`, `directBuffer`, `heapBuffer`, `ioBuffer`, a `ByteBufAllocator`, `Unpooled.directBuffer`, `retain()`, `readRetainedSlice`, `retainedSlice`, `retainedDuplicate`, or a method whose name starts with `encode` and returns a `ByteBuf`) whose every use in the block is a read or write call on it (`readableBytes`, `getByte`, `writeInt`, `toString`, `equals`, or as the argument of `equals`, `compareTo`, `writeBytes`). It is never released, returned, stored, passed to another call or written to a channel, so its (direct) memory leaks. Release it in a `finally` (`buf.release()`) or hand it on. Not reported: unpooled heap buffers (`Unpooled.buffer`, `copiedBuffer`), a buffer passed to any other call, and the exception path between allocation and release.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This reference-counted buffer is allocated, retained or encoded here and only read in the method: it is never released, returned, stored or handed to another call, so its memory (direct memory for pooled Netty buffers) leaks until the process runs out. Release it on every path: a try block with buf.release() in its finally, or hand it to the pipeline (ctx.write(buf)) or return it. An exception fits an unpooled heap buffer, which the garbage collector frees.
- **Exception:** If this is intended, add `{"rule":"pmd/BufferNeverReleased","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-bypassedcollaborator"></a>

### `pmd/BypassedCollaborator`

In main sources: a class, record or enum that is given a `Clock`, `Random` or `SecureRandom`, `Executor`, `ExecutorService`, HTTP client (`java.net.http`, OkHttp, `RestTemplate`, `RestClient`, `WebClient`) or JSON mapper (a constructor parameter of that type kept in a field or passed to `super`, a record component, an injected or Lombok-constructed field) and, in an instance method, still uses the ambient one or a new one. A clock read is left alone in a class that compares or subtracts readings, a new client or mapper unless it is called on the spot, a mapper unless the given one has a plain name (`mapper`, `objectMapper`, `jsonMapper`, `json`, `om`), and everything about a field that some method checks for `null`.

- **Labels:** bug, maintainability
- **Scope:** Main sources only.
- **Allowed form:** Use the collaborator the class is given instead of the ambient one, so that what the caller passes in, a test's fake included, applies to every call. It covers a clock, a random source, an executor, an HTTP client and a JSON mapper that arrive through a constructor, a record or field injection. It does not report clock reads in a class that compares or subtracts them, a new client or mapper that is kept or configured before use, or a collaborator that the class checks for null.
- **Exception:** If this is intended, add `{"rule":"pmd/BypassedCollaborator","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust counterpart `no-bypassed-collaborator`](rust-nitpicker.md#rust-rules-no-bypassed-collaborator)

<a id="pmd-cacheafterguardfallback"></a>

### `pmd/CacheAfterGuardFallback`

In main sources: a recursive method (it calls itself, or a method of the class that calls it) that returns early when a guard refuses its parameter (`if (!inProgress.add(node)) return ...;`, `contains`, `containsKey`) and after that `if` `put`s or `putIfAbsent`s the same parameter into another map. A deeper turn may have returned the fallback, so the cached answer may be partial and depends on which caller asked first. A method that names a partial result (`partial`, `incomplete`, `provisional`, `truncated`, `cutShort`) is not reported. Allowed: skip the cache write when a refused turn fed into the answer, or store it marked as partial.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This method stores its answer in a cache although a recursion guard in the same method refuses turns that come back to a value already in progress (if (!inProgress.add(node)) return UNKNOWN). A deeper turn may have returned that fallback, so the stored answer may be partial, and what the cache holds then depends on which caller asked first. Do not store an answer that a refused turn fed into, or store it marked as partial and compute it again when asked from outside the cycle.
- **Exception:** If this is intended, add `{"rule":"pmd/CacheAfterGuardFallback","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-cache-after-guard-fallback`](typescript-nitpicker.md#eslint-nitpicker-no-cache-after-guard-fallback)

<a id="pmd-cachedentityfieldnotserializable"></a>

### `pmd/CachedEntityFieldNotSerializable`

In main sources: in a class annotated `@Cacheable` (`jakarta.persistence` or `javax.persistence`, not `false`) or Hibernate `@Cache`, a non-`static`, non-`transient` field without `@Transient` that is mapped with `@Type`, `@JdbcTypeCode` or `@Convert` and whose type, or a type argument of it (`List<Attribute>`, `Map<String, Scope>`), is a resolved type of the same project (imported from the same two-segment package root, or used without import when the file has no on-demand import and the type is not from `java.lang`) that is not `java.io.Serializable`, abstract classes included. Unresolved types and interfaces declared in the same file are skipped (an interface-typed field cannot be told apart from a class when the interface is in another file). A cache that serializes entries (Ehcache off-heap or disk, a distributed cache) then throws `NotSerializableException` on the write. Make the type implement `Serializable`, mark the field `transient`, or use a JSON serializer. Needs resolved project types (the real build; types that do not resolve are never reported). Not reported: associations, `@Embedded` fields, `@Cacheable` methods of Spring Cache and session attributes (the cache configuration is not read).

- **Labels:** bug, persistence
- **Scope:** Main sources only.
- **Allowed form:** This mapped field of a second-level cached entity (@Cacheable or Hibernate @Cache) holds a project type that is not Serializable (or a collection of them). A cache that serializes entries (Ehcache with off-heap or disk tiers, a distributed cache) throws NotSerializableException on the write, or skips the entry, while tests with an in-memory cache pass. Make the type implement Serializable (public abstract class Attribute implements Serializable), mark the field @Transient or transient, or cache the entity with a JSON serializer. An exception fits a cache that keeps entries by reference.
- **Exception:** If this is intended, add `{"rule":"pmd/CachedEntityFieldNotSerializable","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-cachedfuturekeepsfailure"></a>

### `pmd/CachedFutureKeepsFailure`

In main sources: a non-static `CompletableFuture` field that the class assigns something other than `null` to, compares with `null`, returns (also as one branch of a `?:`), and never sets back to `null` in a lambda, `catch` or `finally` or passes to `compareAndSet`. A first failed attempt then stays cached and every later caller gets that failure instead of a retry. Reset the field when the attempt fails and only if it still holds this attempt (`future.whenComplete((value, error) -> reset(future, error))`), or keep the future in an `AtomicReference` and `compareAndSet(future, null)`. Allowed: keeping the first failure on purpose (a startup-only cache). A reset in a same-class helper that `whenComplete`, `exceptionally` or `handle` calls (also by method reference) counts. The identity form (`if (f == attempt)`) is not checked, and concurrent lazy loads are not read.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** This field caches a CompletableFuture and later calls return it, but nothing ever resets it after a failure, so a first attempt that fails is replayed to every later caller instead of being retried. Reset the field when the attempt fails, and only if it still holds this attempt: future.whenComplete((value, error) -> reset(future, error)), or keep the future in an AtomicReference and call compareAndSet(future, null). An exception fits only when keeping the first failure is intended.
- **Exception:** If this is intended, add `{"rule":"pmd/CachedFutureKeepsFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-cacheperinnerunit"></a>

### `pmd/CachePerInnerUnit`

In main sources: a local initialized with `new ...Cache(...)`, `...Caches`, `...Memo`, `...Memoizer` or `...Shared` with at least one argument, inside a loop or iteration lambda, when no argument calls anything or reads a variable that the innermost loop or lambda declares, assigns or updates (its loop variable, lambda parameters, catch and pattern variables included), and the cache is only used as the receiver of its own methods and fields (never passed, stored, returned or captured). A cache made per inner pass from a value of an outer loop is reported.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This cache is created again for every pass of the loop although nothing it is built from depends on the element of the pass, so each pass starts empty and works out the same answers again. Create it once before the loop (or once per enclosing unit, such as the file or the run) and share it across the passes.
- **Exception:** If this is intended, add `{"rule":"pmd/CachePerInnerUnit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-cache-per-inner-unit`](typescript-nitpicker.md#eslint-nitpicker-no-cache-per-inner-unit)

<a id="pmd-callvaluestoredinsharedfield"></a>

### `pmd/CallValueStoredInSharedField`

In main sources: a request-handling method (named `do*`, `service`, `handle*`, `process*`, `on*Message`, `execute`, `apply` or `call`, public or protected; for a servlet or filter, `do*` and `service` only, `javax` and `jakarta`) of a Spring singleton bean (`@Component`, `@Service`, `@Repository`, not scoped with `@Scope`, `@RequestScope` or `@SessionScope`), a servlet or a filter that assigns a value built from one of its own parameters to a non-final, non-static, unannotated instance field. One instance serves every call, so the next caller reads the first caller's value. Keep it in a local variable, key it by caller in a concurrent map, or make the bean prototype-scoped. Allowed: every other method (`set*`, `init*`, `configure*`, `enable*`, `change*`, `bind`, `rebuild` and the like), `volatile` and `Atomic*` fields, annotated methods, `synchronized` methods and blocks, lambdas, an assignment inside `if (field == null)` (one-time lazy initialisation), a value that does not use a parameter. `@Controller` and `@RestController` beans are left to the request-state architecture check; Camel processors and data formats are not read.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** This method of a shared component (a singleton Spring bean, a servlet or a filter) stores a value built from its own argument in an instance field. One instance serves every call, so the next call, possibly on another thread, reads the value of the first caller: data from one request leaks into another. Keep the value in a local variable and pass it on, or key it by caller in a concurrent map, or make the bean prototype-scoped. Configuration set once belongs in the constructor, a @PostConstruct method or a setter used at start-up. An exception fits a one-time lazy initialisation that is meant to latch the first value; do it in an init method instead.
- **Exception:** If this is intended, add `{"rule":"pmd/CallValueStoredInSharedField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-canonicalnamemaybenull"></a>

### `pmd/CanonicalNameMayBeNull`

In main sources: `getCanonicalName()` on a `Class` that is not a class literal (a variable, parameter, `getClass()`), when the result is the receiver of a call, an argument of `new StringBuilder(...)` or a `Map` `get`, `put`, `putIfAbsent`, `containsKey`, `computeIfAbsent` or `remove`, or an operand of a string `+`, in a method that never compares `getCanonicalName()` with `null`. Skipped: text in `throw` statements, exception constructors, logger calls and `toString()` bodies, `StringBuilder.append` arguments, `annotationType()`, `getDeclaringClass()` and enum-typed receivers, all-caps constants, `getClass()` of a string, number, array or `new X()` and methods that call `isAnonymousClass()`, `isLocalClass()`, `isSynthetic()`, `isPrimitive()` or `isArray()`. It is `null` for anonymous, local and hidden classes. `getName()`, `getTypeName()`, `getSimpleName()`, a `!= null` fallback and class literals of named classes pass.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** Class.getCanonicalName() returns null for anonymous, local and hidden classes (lambdas) and for arrays of them, so using it as a map key, as a StringBuilder seed, as a call receiver or in a string that is used as a name throws a NullPointerException or yields "null" as soon as such a class arrives. Use getName() (or getTypeName() for arrays), or fall back to it: String name = type.getCanonicalName() != null ? type.getCanonicalName() : type.getName(). Class literals of named classes (Foo.class) never return null and are not reported, and neither are texts of exceptions, log calls and toString.
- **Exception:** If this is intended, add `{"rule":"pmd/CanonicalNameMayBeNull","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-catchlogwithoutexception"></a>

### `pmd/CatchLogWithoutException`

In main and test sources: a log call at warn level or above (`warn`, `error`, `fatal`, `warning`, `severe`, the `f` and `v` forms, and `log` with a `WARN`, `WARNING`, `ERROR`, `FATAL` or `SEVERE` level) inside a `catch` on SLF4J, Log4j 2, `java.util.logging`, `System.Logger`, JBoss Logging or Quarkus `Log`, whose arguments do not include the caught variable or an exception built from it (`new Wrapper("...", e)`, `e.getCause()`). `e.getMessage()` and `String.valueOf(e)` drop the stack trace. SLF4J and Log4j 2 take the exception last (`log.warn("could not load {}", id, e)`), JBoss Logging and Quarkus Log first in the formatted forms (`log.warnf(e, "could not load %s", id)`) and last in `log.warn("msg", e)`, `java.util.logging` and `System.Logger` as `log(Level.WARNING, "msg", e)`. A catch that throws the exception or one built from it, a parameter named `ignored`, `expected`, `unused` or `_`, and an `InterruptedException` handler that restores the flag with `Thread.currentThread().interrupt()` (the interrupt is a shutdown signal), are not reported. In a main-source catch that `pmd/CatchOnlyLogsOrReturnsDefault` also reports, only that finding is kept (overlap `catch`). Fix: the caught variable is appended to the call, except for `warning` and `severe`, which have no exception overload, and for calls that already wrap it A rejected input is left out when all three hold: the caught type is `IllegalArgumentException` or a validation exception, the handler returns the message to the caller (and not as a server error), and the same `try` has a `catch (Exception)` or `catch (Throwable)` that logs what it caught at warn level or above. Every return of the handler must carry the message, and its last statement must be a return.

- **Labels:** reliability
- **Scope:** Main and test sources.
- **Allowed form:** This log call in a catch leaves the caught exception out, so the stack trace and the cause are lost. SLF4J and Log4j 2 take the exception last (log.warn("could not load {}", id, e)); JBoss Logging and Quarkus Log take it first in the formatted forms (log.warnf(e, "could not load %s", id)) and last in log.warn("could not load", e); java.util.logging and System.Logger take log(Level.WARNING, "could not load", e). Name the catch parameter ignored when the failure is expected and needs no trace.
- **Fix:** Automatic in Java, none in Kotlin.
- **Exception:** If this is intended, add `{"rule":"pmd/CatchLogWithoutException","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/structured-catch-logging`](typescript-nitpicker.md#eslint-nitpicker-structured-catch-logging), [Python counterpart `catch-log-without-exception`](python-nitpicker.md#python-rules-catch-log-without-exception)

<a id="pmd-catchonlylogsorreturnsdefault"></a>

### `pmd/CatchOnlyLogsOrReturnsDefault`

In main sources: a non-empty `catch` that neither throws, nor calls an unqualified `fail(...)`, a static `exit(...)` such as `System.exit` or `Runtime.getRuntime().halt(...)`, nor recovers with another call (a returned call such as `return loadFromCache(key)`, or a statement call with no receiver or on `this`, such as `useFallback()`; default factories such as `emptyList()` or `Optional.empty()`, plain getters, `format`, `toString`, names with `Default` and log, report, record, count or notify helpers such as `logFailure(...)` do not count; a returned or assigned `get...` call counts when it has arguments or is an own method that calls something), nor ends a connection (`abort`, `destroy`, `destroyForcibly`, `terminate`, `x.close(reason)`, not `Util.close(x)`) or calls a thrower (`assertNever`, `rethrow`, not `throwIf...`), nor returns a failure constant or text (`FAILED_STATUS`, `"failed"`), nor answers with an error response (`ResponseEntity`, `.status(`, `sendError`, `internalServerError`, `badRequest`, `notFound`, `unprocessableEntity`), nor uses the caught exception outside a log call. A log call on SLF4J, Log4j 2, `java.util.logging`, `System.Logger`, JBoss Logging or Quarkus `Log`, `e.printStackTrace()` and `System.out` or `System.err` printing do not count, so it is the one finding for a catch that only logs (it takes `pmd/CatchLogWithoutException` in that catch) or returns a default and carries on. Reported on the `catch` clause. Not reported: an empty catch (`EmptyCatchBlock`), a catch of `InterruptedException` (`SwallowedInterrupt`) and a retry loop (a `try` directly in a `for`, `while` or `do` body whose `try` block has a `return` or `break`, or ends by flipping the loop's flag, the catch neither breaks nor returns, and the flag is the whole condition or read later). Also not reported (#4046), since the failure is handled or expected: a catch that calls a failure sink (the rule property `failureSinks`, by default `addError`, `reject`, `rejectValue` and `setRollbackOnly`; a project that sets it through a ruleset reference replaces this list, so it names the defaults it wants to keep) or whose only statement besides log calls increments a counter field declared in the class (`++`, `+=` a positive literal, or `incrementAndGet`/`getAndIncrement`/`increment` on an atomic counter, `LongAdder` or Micrometer `Counter` field; not a local or parameter of that name in any enclosing method or lambda, not a decrement) and that returns nothing; a catch of only parse or conversion exceptions (`NumberFormatException`, `DateTimeParseException`, `ParseException`, `MalformedURLException`, `URISyntaxException`, `UnknownHostException`, protobuf and `org.json` parse exceptions, Jackson and Gson exceptions only around a read or parse call and no write, `IllegalArgumentException` around an enum `valueOf` or `UUID.fromString`) around at most two returns, declarations or assignments; a catch of only absence exceptions (`NoResultException`, `EntityNotFoundException`, `EmptyResultDataAccessException`, `NoSuchElementException`, `FileNotFoundException`) around at most two returns, declarations or assignments (for `FileNotFoundException` the `try` must not create an output file: no `FileOutputStream`, `FileWriter`, `PrintWriter`, `PrintStream`, `Formatter` or `RandomAccessFile` and no `write...` or `...Output...` call); a catch that sets a status to a failure, assigning a `FAILED`, `FAILURE`, `ERROR` or `ERRORED` constant to a field whose name is or ends in `status` or `state` (not a local), or passing it as the only argument of a `set...Status` or `set...State` call; a catch that neither returns nor throws, when the statement right after the `try` is an `if` whose whole condition is `== null` or `isEmpty()` (or an `.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Allowed form:** This catch only logs the failure or returns a default, and carries on, so the caller never learns that the work failed. Rethrow it with the cause (throw new OrderException(message, e)), return a failure result that carries the exception, or answer with an error response. A catch that has to swallow the failure is the exception: say why in a suppression.
- **Exception:** If this is intended, add `{"rule":"pmd/CatchOnlyLogsOrReturnsDefault","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-changenamedequality"></a>

### `pmd/ChangeNamedEquality`

In main sources: a method named `is`, `has`, `was` or `needs`, then any words, then a last word `Modified`, `Changed`, `Changes`, `Dirty`, `Different`, `Updated` or `Diff` (`isModified`, `isConfigModified`, `hasPendingChanges`, `isSettingsDirty`), whose only statement is `return` of a plain equality; and a local (`boolean`, `Boolean` or `var`) or an assignment to a variable or `this.` field whose name ends in `changed`, `modified`, `dirty`, `different`, `differs`, `updated`, `diff` or `changes` (`hasChanged`, `statusChanged`, `dirty`) that is set from one. Plain equality is `a.equals(b)`, `Objects.equals`, `Arrays.equals`, `deepEquals`, `equalLists`, `equalsIgnoreCase` or `a == b`. The value is true exactly when nothing changed, so an Apply button never enables or listeners fire on every refresh but real changes. Prepend `!` (`return !saved.equals(edited);`) or rename to say what is tested. Allowed: a negated comparison, `!=`, names that say the values match (a name with `not`, `unchanged`, `unmodified`, `same`, `equal`, `equals`, `identical`, `match`, `matches` or `clean`), a change word that is not the last word (`changedFlagDefault`, `updatedEnough`, `isModifiedSince`), methods with other statements, comparisons against a literal or an all-capitals constant (`isDirty()` returning `this == DIRTY` in an enum), and `.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** A name that says something changed is computed as plain equality: isModified() or a hasChanged variable holds a.equals(b), so it is true exactly when nothing differs. A settings page then never offers Apply, or listeners fire on every refresh except real changes, and the code still compiles. Negate the comparison (return !current.equals(initial);, boolean hasChanged = !Objects.equals(saved, edited);), or rename the method or variable to say what it tests (isUnchanged). An exception fits a name that says the values match.
- **Exception:** If this is intended, add `{"rule":"pmd/ChangeNamedEquality","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-classloadeffect"></a>

### `pmd/ClassLoadEffect`

In main sources: a call with an external effect that runs while the class loads: in a `static` block or `static` field initializer (interface constants too), an enum constant's arguments or body fields, an anonymous class created in one of those (double-brace initialization), the field, instance initializer or constructor of an instance the class creates in its own `static` code (`static final Db INSTANCE = new Db()`, `new Box<>()`, a `static` factory such as `INSTANCE = create()`, a constructor that `this(...)` reaches from the one created), or a method of the same class that one of those calls without a receiver, on `this` or through the class name. Effects, by resolved type: JDBC (`DriverManager.getConnection`, `DataSource.getConnection`, `Persistence.createEntityManagerFactory`), pools and clients that connect when built (`new HikariDataSource(config)`, `MongoClients.create`, Lettuce `RedisClient.connect`, `new KafkaProducer`), network calls (`HttpClient.send`, `URL.openConnection`/`openStream`, `new Socket(host, port)`, `new ServerSocket(port)`, `DatagramSocket`, `InetAddress.getByName`/`getLocalHost`, OkHttp and Retrofit `Call.execute`, Apache `HttpClient.execute`, `RestTemplate` requests, `RestClient` `retrieve()`, a `WebClient` result that is `block()`ed or subscribed), file I/O (every `Files` method, statically imported ones too, `FileInputStream`, `FileOutputStream`, `FileReader`, `FileWriter`, `RandomAccessFile`, `ZipFile`, a `PrintWriter`, `PrintStream` or `Formatter` on a file name, a `Scanner` on a `File` or `Path`, `File` methods that touch the disk), processes, threads and waits (`ProcessBuilder.start`/`startPipeline`, `Runtime.exec`, `Thread.start`, `Thread.Builder.start`, `Thread.sleep`, `Executors.new*`, `new ThreadPoolExecutor`, `new ForkJoinPool`, `new Timer`, executor, pool and timer `submit`/`execute`/`invoke*`/`schedule*` (`ForkJoinPool.commonPool().submit(...)` too), `CompletableFuture.runAsync`/`supplyAsync`) and JVM-wide settings (`System.setProperty`, `setOut`, `setErr`, `Runtime.addShutdownHook`, `Locale.setDefault`, `TimeZone.setDefault`, `Thread.setDefaultUncaughtExceptionHandler`). The message names the call, the class that loads and the member that runs it.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Allowed form:** Do this work in a method that main or the framework calls after startup (a @Bean method, an ApplicationRunner) and pass the result in, or create it on first use in a lazy holder class: this call runs while its class loads (in a static field or block, an enum constant, the constructor or initializer of an instance created at load, or a method one of them calls), so it connects, starts threads, sleeps or touches files in whatever order classes load, and in every test that touches the class. Constants, loggers, Pattern.compile and collections can stay static, and the class with main is not checked.
- **Exception:** If this is intended, add `{"rule":"pmd/ClassLoadEffect","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-cleanuploopstopsonfailure"></a>

### `pmd/CleanupLoopStopsOnFailure`

In main sources: in a method named `close`, `dispose`, `destroy`, `shutdown`, `stop`, `teardown`, `disconnect`, `end`, `cleanup`, `doClose`, `doStop`, `doDestroy`, `doShutdown` or annotated `@PreDestroy`, a `for` loop over a collection or array whose body calls `close`, `stop`, `destroy`, `dispose` or `disconnect` without arguments, as a statement, on the loop variable (also behind a cast, `((ItemStream) w).close()`) outside a `try`, or a `forEach` with a lambda or method reference that does so (`delegates.forEach(Closeable::close)`). The first element whose release throws ends the loop and the remaining ones stay open. `CleanupSkippedOnFailure` reports a release followed by another release in the same block; this rule reports the same release repeated by a loop. Release each element in its own `try`/`catch`, collect the failures and rethrow the first with the rest added as suppressed. Allowed: a `try` inside the loop body or lambda, a helper that does that, and elements that are executors, threads or timers; `shutdown` is not checked, because it does not throw. Whether the called method declares `throws` is not checked, so a loop over a type whose `close` is unchecked can still be reported.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This loop releases each element in a cleanup method without a try, so the first element whose release throws ends the loop and the remaining ones stay open (file handles, cursors, connections). Release each element in its own try/catch, collect the failures, and rethrow the first one with the others added as suppressed (try (...) around each element, or a helper that does this). An exception fits only when a failed release should abort the remaining ones.
- **Exception:** If this is intended, add `{"rule":"pmd/CleanupLoopStopsOnFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-cleanupskippedonfailure"></a>

### `pmd/CleanupSkippedOnFailure`

In main and test sources: in a method named `close`, `dispose`, `destroy`, `shutdown`, `stop`, `teardown`, `disconnect`, `end` or `cleanup`, or annotated `@AfterEach`, `@AfterAll`, `@After`, `@AfterClass`, TestNG `@After*` or `@PreDestroy`, a statement that calls `close`, `disconnect`, `destroy`, `stop`, `terminate`, `unsubscribe`, `dispose` or `quit` and is followed, in the same block, by another release call (including `shutdown`) or a reset (`field = null`, `clear()`). A release can throw, and the steps after it then never run. Releases inside `try`, `finally` or try-with-resources are not statements of that block. A Java sequence of several `AutoCloseable`s belongs in try-with-resources, which closes the rest and keeps the first failure.

- **Labels:** reliability
- **Scope:** Main and test sources.
- **Allowed form:** This release can throw, so the release or reset after it in the same block never runs and a connection stays open or the state is not reset. Release each resource in try-with-resources or try/finally (or catch each release and rethrow the first failure after the rest ran), or hold them in one AutoCloseable list closed with addSuppressed. An exception fits only when a failed release should abort the remaining ones.
- **Exception:** If this is intended, add `{"rule":"pmd/CleanupSkippedOnFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-cleanupthrowreplacesfailure"></a>

### `pmd/CleanupThrowReplacesFailure`

In main sources: a statement that calls `close`, `abort`, `rollback`, `shutdown`, `shutdownNow`, `stop`, `disconnect`, `delete` or `cancel` (without arguments, except `abort`, `rollback` and `delete`) on a field, parameter or call result (not on a local variable, a constant or a class name) directly in a `catch` block that later throws the caught exception or a new exception built from it, and not inside its own `try`. When the cleanup throws, its exception replaces the original failure, so the caller sees the close failure instead of the cause. Run the cleanup in its own `try` and add its failure with `addSuppressed` before rethrowing, or log it and rethrow the original. Allowed: try-with-resources, a nested `try`, a `closeQuietly` helper, a plain `finally` that closes (not read, to avoid reporting the common idiom), other method names (`deleteComplete`, `release`) and receivers that are executors, futures, timers, threads, processes, collections, semaphores or locks. Failure callbacks (`exceptionally`, `whenComplete`) are not read.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This cleanup call runs in a catch block that rethrows, outside any try, so when it throws, its exception replaces the original one and the caller and the logs see the close failure instead of the real cause. Run the cleanup in its own try and add its failure to the original (try rollback() and catch (Exception e) with ex.addSuppressed(e)) before rethrowing, or log the cleanup failure and rethrow the original. A try-with-resources header, a closeQuietly helper, a plain finally that closes and a local variable are not reported. An exception fits only when the cleanup cannot throw.
- **Exception:** If this is intended, add `{"rule":"pmd/CleanupThrowReplacesFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-closedereferencesunopenedfield"></a>

### `pmd/CloseDereferencesUnopenedField`

In main sources: a call on a non-static, non-final, unannotated field in a method named `close`, `doClose`, `stop`, `doStop`, `destroy`, `doDestroy`, `dispose`, `doDispose` or annotated `@PreDestroy`, when the class gives that field no initializer, assigns it in no constructor or initializer block, and assigns it (other than `null`) only in methods named `open*`, `start*`, `init*` or `connect*` (also with a `do` prefix). Closing an object that was never opened then throws a `NullPointerException` that hides the original failure. Check for null and reset the field (`if (cursor != null) { cursor.close(); cursor = null; }`) or create the resource in the constructor. Allowed: a close method with any `if`, `?:`, `return`, `try`, `synchronized`, `&&`, `.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This close method calls a field that only an open or start method assigns, so closing an object that was never opened throws a NullPointerException, and frameworks that close every registered stream after a failure see that exception instead of the original error. Check for null and reset the field (if (cursor != null) cursor.close(); then cursor = null), or create the resource in the constructor. A constructor, initializer or @PostConstruct method that calls the opener is not reported. An exception fits only when the class forbids closing before opening.
- **Exception:** If this is intended, add `{"rule":"pmd/CloseDereferencesUnopenedField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-collectorstolist"></a>

### `pmd/CollectorsToList`

Use Stream.toList(). For a mutable result use collect(Collectors.toCollection(ArrayList::new)).

- **Labels:** simplification
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/CollectorsToList","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-compatibilityshim"></a>

### `pmd/CompatibilityShim`

In main sources: a `@Deprecated` annotation on a class, method, field or constructor. Methods with `@Override` are skipped, since overriding a deprecated method needs the annotation.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** A @Deprecated declaration keeps the old API next to its replacement. Delete it and change its callers to the replacement in the same change.
- **Fix:** With `nitpicker --fix --rule pmd/CompatibilityShim` in Java, none in Kotlin.
- **Exception:** If this is intended, add `{"rule":"pmd/CompatibilityShim","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-completionwithoutfailurepath"></a>

### `pmd/CompletionWithoutFailurePath`

In main sources: a result completed from a callback that the failure never reaches, where `pmd/FutureWithoutException` is silent because the method also calls `completeExceptionally` somewhere. Two forms. A statement `source.thenAccept(...)` (also `thenApply`, `thenCompose`, `thenRun` and their `Async` variants) whose stage is dropped and whose lambda calls `complete(...)` on a `CompletableFuture`, `resume(...)` on a JAX-RS `AsyncResponse`, `setResult(...)` on a Spring `DeferredResult` or `onResponse(...)` on an OpenSearch/Elasticsearch `ActionListener`, with no `completeExceptionally`, `onFailure`, `setErrorResult` or `resume(throwable)` for the same target in an `exceptionally`, `handle` or `whenComplete` callback or a `catch` of the method. Or a `handle`/`whenComplete` lambda that reads its value but never its throwable parameter while it completes such a target, so a failed source becomes a null value or a success. Allowed: return the stage (`return source.thenCompose(...)`), chain `.exceptionally(error -> ...)` that fails the result, read the throwable in `handle`/`whenComplete`. A stage stored or returned, a local `new CompletableFuture<>()` with no failure call at all (that one is `pmd/FutureWithoutException`'s) and a callback that ignores both value and throwable (a completion signal) are not reported. The listener-method form (a branch that never calls `onResponse`/`onFailure`) is not covered.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** Forward the failure to the result: return the composed stage (return source.thenCompose(value -> next(value))), or chain .exceptionally(error -> fail(result, error)) with a method that calls result.completeExceptionally(error), or read the throwable in whenComplete (value, error) and call completeExceptionally(error) when it is not null. This callback completes a result future, resumes an AsyncResponse or sets a DeferredResult, but when the source future fails it never runs, or it runs without looking at the throwable, so the result stays pending and its caller waits forever. An exception fits only when a pending result is intended.
- **Exception:** If this is intended, add `{"rule":"pmd/CompletionWithoutFailurePath","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-concatenationcomparedwithnull"></a>

### `pmd/ConcatenationComparedWithNull`

In main sources: an `==` or `!=` between `null` and an unparenthesised `+` expression that is a `String` (typed `String`, or a `+` chain with a string literal), as in `"id=" + name != null ? name.trim() : "none"` or `a + "b" == null ? "d" : a`. `+` binds tighter than `==`, `!=` and `?:`, so the concatenation, which is never `null`, is what gets compared: `== null` is always false and `!= null` always true, so the value meant to be tested is never checked (in the ternary above `name.trim()` still throws for a null `name`). The usual cause is a missing pair of parentheses around a conditional that follows. Write `"id=" + (name != null ? name.trim() : "none")`, or compare the value itself with null. Allowed: the parenthesised form, a conditional inside the concatenation, and a `+` of numbers compared with another number. A concatenation wrapped in its own parentheses (`("a" + x) != null`) is deliberate and not read.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** A string concatenation is compared with null. A concatenation is never null, so == null is always false and != null is always true, and the value that was meant to be tested is never checked. + binds tighter than == and !=, so "id=" + name != null ? name.trim() : "none" reads ("id=" + name) != null ? ...; when a conditional follows, put the parentheses around it: "id=" + (name != null ? name.trim() : "none"). Otherwise compare the value itself with null, or drop the comparison.
- **Exception:** If this is intended, add `{"rule":"pmd/ConcatenationComparedWithNull","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-concurrentmapcheckthenact"></a>

### `pmd/ConcurrentMapCheckThenAct`

In main sources: a `ConcurrentMap` (declared as one, or a `Map` field created as `ConcurrentHashMap` or `ConcurrentSkipListMap`) that an `if` or `?:` tests with `containsKey(k)` or `get(k) == null` and then uses again with the same key expression in the branch: `put(k, ...)` after an absent check, `get(k)` after `containsKey`, or `remove(k)` whose result is stored in a local. Another thread can change the entry between the calls: two threads create the value, or `get` returns `null`. Use `computeIfAbsent`, `putIfAbsent`, `getOrDefault`, `computeIfPresent`, `merge`, or read once into a local. The `containsKey` then `get` or `remove` form is read only when the class also removes from, clears or replaces entries of the same map (otherwise the entry cannot vanish). Allowed: the pair inside `synchronized` or a method that takes a lock; a different key; a `remove` whose result is not used. A `put` of a literal or a constant (the same value from every thread); a key that is not a variable, field, literal or getter chain (`it.next()`, `queue.poll()`); a key variable assigned in the branch. Lazy fields (`if (field == null) field = ...`) are not read.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** This concurrent map is checked and then used again for the same key (containsKey or get(key) == null, then put, get or remove), but another thread can change the entry between the two calls: two threads both see it absent and both create the value, or the get returns null after containsKey said true. A ConcurrentMap makes each call atomic, not the pair. Use one atomic call: map.computeIfAbsent(key, k -> create(k)), map.putIfAbsent(key, value), map.getOrDefault(key, fallback), map.computeIfPresent or merge, or read once into a local (Value v = map.get(key); if (v == null) ...). An exception fits a map that only one thread changes, or a pair that is already locked.
- **Exception:** If this is intended, add `{"rule":"pmd/ConcurrentMapCheckThenAct","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-configurationpropertiesnotvalidated"></a>

### `pmd/ConfigurationPropertiesNotValidated`

In main sources: a `@ConfigurationProperties` class or record with a `jakarta.validation`, `javax.validation` or Hibernate Validator constraint on its own field, component or getter and no `@Validated` on it, what it extends or implements, or a method that builds it. Not reported: abstract classes, a member class bound through an outer properties class, a run whose main sources name `configurationPropertiesValidator`, a file that calls `validate` itself, and `javax` constraints unless Boot 2 or later is on the class path (Boot 1 validates without the annotation). Not read: constraints on nested types, superclasses, container elements, or a class bound only by a `@Bean` method.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Add @Validated to the class. Spring Boot checks the constraints of a @ConfigurationProperties class only when it is @Validated, so without it the application starts with a blank secret or an out-of-range number.
- **Exception:** If this is intended, add `{"rule":"pmd/ConfigurationPropertiesNotValidated","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-configurationreadoutsidecompositionroot"></a>

### `pmd/ConfigurationReadOutsideCompositionRoot`

In main sources: `System.getenv(key)` (and `System.getenv().get(key)`, `getOrDefault`, `containsKey`), `System.getProperty` of an application key, `Integer.getInteger`, `Long.getLong` and `Boolean.getBoolean`, also static-imported and as method references (`System::getenv`), outside the composition root: the file with a `static void main(String[])`, a class annotated Spring `@Configuration`, `@SpringBootApplication`, `@AutoConfiguration` or `@TestConfiguration`, Micronaut `@Factory` or `@ConfigurationProperties`, Quarkus `@QuarkusMain`, a Dagger `@Module`, a class that extends Guice `AbstractModule` or implements `Module`, `QuarkusApplication`, `EnvironmentPostProcessor` or `ApplicationContextInitializer`, and a method annotated CDI `@Produces`, Dagger or Guice `@Provides`. JVM keys (`java.`, `user.`, `os.`, `file.`, `line.`, `path.`, `javax.`, `jdk.`, `sun.`, `com.sun.`, `http.`, `https.`, `ftp.`, `socks...`) and the whole `System.getenv()` map pass. A JVM key may also be a `final` field of an enclosing type that holds the text, when no local or parameter hides it.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** Read environment variables and system properties once in the composition root (the class with main, a Guice or Dagger module, a CDI or Micronaut factory) or through the typed configuration of the framework, and pass the values in through constructors or parameters, not System.getenv, System.getProperty, Integer.getInteger, Long.getLong or Boolean.getBoolean. JVM properties such as java.\*, user.\*, javax.\*, jdk.\* and http.\* are fine. A library reading its own opt-in switch (-Dmylib.debug) takes an exception.
- **Exception:** If this is intended, add `{"rule":"pmd/ConfigurationReadOutsideCompositionRoot","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-configuredregexdelimiter"></a>

### `pmd/ConfiguredRegexDelimiter`

In main sources: a delimiter from configuration passed to `String.split` or `splitWithDelimiters`: a no-argument accessor named after a delimiter or separator on a field or parameter whose type ends in `Properties`, `Configuration` or `Config`, or a `@Value` field that is never reassigned. Parameters of request-mapped methods and `@Request…` parameters do not count. It is a hint (note level), since a regex can be what the operator is meant to set.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This delimiter comes from configuration and split compiles it as a regex. If it is meant as plain text, wrap it in Pattern.quote(delimiter); if a regex is meant, say so where the setting is documented. A configured . or | otherwise splits at every character.
- **Exception:** If this is intended, add `{"rule":"pmd/ConfiguredRegexDelimiter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-constantindexbeyondguard"></a>

### `pmd/ConstantIndexBeyondGuard`

In main sources: an array access `x[2]` or `list.get(2)` (receiver of type `List`) with a literal index that is larger than the length the guard around it has proved. The receiver is a local, parameter or field read by its plain name or `this.x`, and the length is `x.length` or `x.size()`. Guards that count: `>`, `>=` or `==` against a literal on the branch it protects (the then-branch of `x.length > 1 ? x[2] : null` or of an `if`, the right side of `x.length >= 9 && x[9]`, `&&` chains of such tests), and `<`, `<=` or `== 0` against a literal on the other side (`x.length < 3 || x[3]`, the else-branch, or the code after an `if` without `else` that ends in `return` or `throw`). The guard admits exactly the length at which the access throws `ArrayIndexOutOfBoundsException` or `IndexOutOfBoundsException`. Raise the guard to the index used (`x.length > 2`, `x.length < 2`) or lower the index. Allowed: a guard that admits the index (also a second guard that does), a receiver that is assigned anywhere in the method, and a variable index. The rule is deliberately conservative: when the method reads the length of that receiver in any other way before the access (`== 1`, a `switch`, a loop condition, a boolean computed from it), the access is skipped, even if the other test is irrelevant.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This literal index is larger than the length the guard around it has proved. The guard lets through exactly the length at which the access throws ArrayIndexOutOfBoundsException or IndexOutOfBoundsException (params.length > 1 ? params[2] : null, if (parts.length \< 1) return; then parts[1]). Raise the guard to the index used (params.length > 2, parts.length \< 2) or lower the index. Right code is not reported: a guard that admits the index (params.length > 2 ? params[2] : null), a receiver that is reassigned in the method, a variable index, and a receiver whose length is read in any other way before the access.
- **Exception:** If this is intended, add `{"rule":"pmd/ConstantIndexBeyondGuard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-constantlookupinloop"></a>

### `pmd/ConstantLookupInLoop`

In main sources: a reflective lookup by constant arguments inside a loop body or an iterating lambda (`forEach`, `map`, `filter` and similar): `Type.class.getMethod("name")`, `getDeclaredMethod`, `getField`, `getDeclaredField`, `getConstructor` or `getDeclaredConstructor` with only string and class literals, and `Class.forName("literal")`. Every pass finds the same member or class again. A call in a branch that always returns, throws or breaks out of every loop runs once and is left out (#5831).

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This reflective lookup finds the same class, method, field or constructor on every pass of this loop or callback: its arguments are constants and nothing in the loop changes what it finds. Look it up once before the loop (or in a static final field) and reuse the result.
- **Exception:** If this is intended, add `{"rule":"pmd/ConstantLookupInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-constant-lookup-in-loop`](typescript-nitpicker.md#eslint-nitpicker-no-constant-lookup-in-loop), [Python counterpart `constant-lookup-in-loop`](python-nitpicker.md#python-rules-constant-lookup-in-loop)

<a id="pmd-constructorleaksresourceonfailure"></a>

### `pmd/ConstructorLeaksResourceOnFailure`

In main sources: a constructor statement that assigns a new thread pool (`Executors.new*`, `ThreadPoolExecutor`, `ScheduledThreadPoolExecutor`, `ForkJoinPool`), `Timer`, or an open file, socket or connection (`FileInputStream`, `FileOutputStream`, `FileReader`, `FileWriter`, `RandomAccessFile`, `ZipFile`, `Socket`, `ServerSocket`, `DriverManager.getConnection`, `Files.newInputStream` and the like) to a field, followed in the same constructor by a `throw`, an `if` that throws or a `requireNonNull`/`checkNotNull`/`checkArgument`/`checkState` call (for a file, socket, connection or `Timer` only, because pool threads start lazily and a pool followed by validation leaks nothing), or by a call that can fail (a call without a receiver or on `this`, or `connect`, `open`, `start`, `init*`, `load*`, `read*`, `parse*`, `register*`, `subscribe`, `validate*`), also as the right side of an assignment. When that code throws the caller never gets the object and cannot close it, so the threads or the handle leak. Create the resource last, put the rest of the constructor in a `try`/`catch (RuntimeException.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This constructor stores a new thread pool, timer or open file or connection in a field and then runs code that can throw. When that code throws, the caller never receives the object and cannot close it, so the threads or the handle leak (a non-daemon pool also keeps the JVM alive). Create the resource last, or put the rest of the constructor in try/catch that releases it and rethrows (catch (RuntimeException | Error e) then pool.shutdownNow() and throw e), or build the object in a factory method that owns the cleanup. An exception fits only when the resource is released by a caller that is guaranteed to run.
- **Exception:** If this is intended, add `{"rule":"pmd/ConstructorLeaksResourceOnFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-copyconstructorsharescollection"></a>

### `pmd/CopyConstructorSharesCollection`

In main sources: a constructor whose only parameter has the class's own type (a copy constructor) that assigns the parameter's `List`, `Set`, `Map` or `Collection` field (`this.items = other.items`, or `other.getItems()`) as is, when the class changes that field elsewhere (`add`, `put`, `remove`, `clear` and the like on it, not on a local of the same name). The copy and the original then share one instance, so a change through one shows in the other. Copy it (`new ArrayList<>(other.items)`, `new LinkedHashMap<>(other.map)`), or `List.copyOf` when it is never changed. Allowed: a collection the class never changes (changes inside constructors and initializers do not count, nor do changes in a method that first reassigns the same field, as in copy-on-write `items = new ArrayList<>(items); items.add(s)`), a field that holds a `ConcurrentMap`, and builder copy constructors (a class named `*Builder`). Storing a caller's collection in a setter or ordinary constructor and returning a collection field are left to SpotBugs `EI_EXPOSE_REP` and `EI_EXPOSE_REP2`.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This copy constructor assigns the List, Set, Map or Collection field of its parameter as is, and the class changes that field elsewhere, so the copy and the original share one instance: a change through one shows in the other. Copy it (`this.items = new ArrayList<>(other.items)`, `new LinkedHashMap<>(other.map)`, or `List.copyOf(other.items)` when it is never changed). An exception fits only for a collection that both objects must share on purpose.
- **Exception:** If this is intended, add `{"rule":"pmd/CopyConstructorSharesCollection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-copymethoddropsfield"></a>

### `pmd/CopyMethodDropsField`

In main sources: a copy constructor (one parameter of the class's own type), `clone()` without `super.clone()`, or a method named `toBuilder`, `copy`, `copyOf`, `rebuild`, `duplicate` or `with...Copy` that returns the class or a builder, which reads or sets all but exactly one of the class's instance fields (at least three fields, and the copy must touch at least three quarters of them, so a copy that handles only half of the fields is left alone; a read through `x`, `getX()`, `isX()`, a setter or a builder method `x(...)` counts) while the copy is meant to be complete. The copy silently gets the default value for the missing field. Copy every field (`.tracker(this.tracker)`, `this.tracker = other.tracker`). Not reported: `transient` and `volatile` fields, `final` fields with an initializer, locks, loggers, atomics, threads, fields named like a cache, lock, listener, counter, executor, hash, temporary state or a closed or started flag, fields named `id`, `modCount`, `version`, `dirty` or `created...`, fields declared together with another in one statement (`int a, b;`), fields the constructor computes from other fields or a private method sets, a copy that passes `this` or its source to another call, delegates with `this(...)`, builds a positional `new X(a, b, c)` or calls `super.clone()`, and records and Lombok classes. The swapped-target form is not checked.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This copy (a copy constructor, clone, toBuilder, copy, copyOf, rebuild or duplicate) copies most fields of the class but never reads or sets one of them, so the copy silently gets the default value and a setting is lost only on the code paths that copy the object. Copy every field: .shardId(this.shardId).tracker(this.tracker), or this.tracker = other.tracker. An exception fits when the field is meant to start fresh: mark it transient, or make it a lock, cache, counter or listener list.
- **Exception:** If this is intended, add `{"rule":"pmd/CopyMethodDropsField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-costlyobjectperstep"></a>

### `pmd/CostlyObjectPerStep`

In main sources: `NumberFormat.get...Instance`, `new SimpleDateFormat` and `newInstance`/`newFactory` of `DocumentBuilderFactory`, `SAXParserFactory`, `XMLInputFactory`, `TransformerFactory` and `SchemaFactory` in a loop or stream step when the arguments are the same every turn. These classes are not safe to share between threads, so it is silent in a parallel stream and when the object is used by a lambda or anonymous class. Also silent for an object that is stored, passed on or given a second name, one set up only in a branch, a call in the arguments other than `Locale.forLanguageTag`, `TimeZone.getTimeZone`, `getDefault` and `of`, a loop that waits, a `catch`, a loop that runs a few times and a lambda that is not a step of a loop. The advice is one object before the loop, not a static field. `LegacyCalendarApi` wins on the same line.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** Build this once before the loop: building it costs several times more than using it. Do not keep it in a static field, because it is not safe to share between threads.
- **Exception:** If this is intended, add `{"rule":"pmd/CostlyObjectPerStep","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-credentialliteral"></a>

### `pmd/CredentialLiteral`

In main sources: a string shaped like an AWS key, a GitHub or Slack token, a `sk_live_` or `sk-proj-` key, a private key header, a `django-insecure-` key, a URL with `user:password@`, a `password=` parameter or a `Bearer`/`Basic`/`Token` value, wherever it is written.

- **Labels:** security
- **Scope:** Main sources only.
- **Allowed form:** Read it from the environment or a secrets manager: this string looks like a credential (access key, token, private key, or a password in a URL).
- **Exception:** If this is intended, add `{"rule":"pmd/CredentialLiteral","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-datepatternletterslip"></a>

### `pmd/DatePatternLetterSlip`

In main sources: a string literal (or a `static final String` of the same file) given to `new SimpleDateFormat(...)`, `applyPattern`, `DateTimeFormatter.ofPattern` or `DateTimeFormatterBuilder.appendPattern`, whose pattern letters are mixed up outside quotes: `MM` right after an hour (`HH:MM`), `mm` next to `dd`, `MM` or `yy` with a date separator and no hour field before it (`dd.mm.yyyy`; `HH:mm-dd` is left alone), `HH:ss` with no minutes, `yyy` or five or more `y`, `kk` or `k`, `K` or `KK` with no `a`, a single `h` with no `a`, and `hh` with no `a` on `DateTimeFormatter` only, and `hh` together with `HH` with no `a`. None of them throws, so the wrong month, minute or hour reaches logs, file names and screens. Write `dd.MM.yyyy HH:mm`, a four- or two-digit year, `HH` for the 24-hour clock, and `hh:mm a` for the 12-hour one. Allowed: quoted text (`'T'`, `'kk'`), `hh` or `KK` with `a`, `YYYY-'W'ww`, and a pattern that is not a literal. On a `SimpleDateFormat`, a pattern with the month letter twice (`yyyy-MM-dd HH:MM`) and `hh` without `a` (`yyyy-MM-dd hh:mm`) stay with Error Prone's `DuplicateDateFormatField` and SpotBugs' `FS_BAD_DATE_FORMAT_FLAG_COMBO`, and `YYYY` and `DD` with `MisusedWeekYear` and `MisusedDayOfYear`. Android's `DateFormat.format` is not read.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This date-time pattern mixes up its letters, and none of these throws: MM after an hour is the month (HH:MM), mm next to dd or yy is the minute (dd.mm.yyyy), HH:ss leaves the minutes out, yyy and yyyyy give odd years, kk and KK are the hours 1-24 and 0-11, and hh without a is a 12-hour clock with no marker (also with HH in the same pattern). The wrong values reach logs, file names and screens. Write the minutes as mm and the month as MM ("dd.MM.yyyy HH:mm"), the year as yyyy or yy, the 24-hour clock as HH, and add a for hh. An exception fits a display that wants kk or KK on purpose.
- **Exception:** If this is intended, add `{"rule":"pmd/DatePatternLetterSlip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-defaulttimezone"></a>

### `pmd/DefaultTimeZone`

In main sources: `ZoneId.systemDefault()` (also through `ZoneOffset`) and `TimeZone.getDefault()`, which read the JVM's default time zone, so the result changes with the server's `TZ` or `-Duser.timezone`. A class that is a JDBC binder or ORM type converter (Hibernate type descriptor or `UserType`, JPA `AttributeConverter`, MyBatis `TypeHandler`, jOOQ `Converter` or `Binding`) that names a legacy date (`java.util.Date`, its `java.sql` subclasses, or `Calendar`) is reported once, at its first read: the legacy dates it maps are defined in the JVM zone, so the deployment pins it. Anonymous and local classes, and converters with no legacy date, report every read.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Scope:** Main sources only.
- **Allowed form:** ZoneId.systemDefault() and TimeZone.getDefault() read the default time zone of the JVM, so the result changes with the TZ or -Duser.timezone of the server. Pass a zone: ZoneId.of("UTC"), a configured zone, or the zone of an injected Clock (clock.getZone()). In a JDBC binder or ORM type converter, where java.sql and java.util dates are defined in the JVM zone, pin the zone of the deployment (-Duser.timezone=UTC) instead; such a class is reported once.
- **Exception:** If this is intended, add `{"rule":"pmd/DefaultTimeZone","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-delimitedlookupkey"></a>

### `pmd/DelimitedLookupKey`

In main sources: a key of a `Map` or `Set` call (`get`, `put`, `containsKey`, `remove`, `getOrDefault`, `putIfAbsent`, `computeIfAbsent`, `computeIfPresent`, `compute`, `merge`, `add`, `contains`) built as `a + "-" + b` or `String.join("-", a, b, ...)` from two `String` values that are not constants, directly or through one local variable. Different pairs make the same key (`"a-b"` with `"c"` and `"a"` with `"b-c"`). Ids (names ending in `id`, `uuid`, `hash`, `index`), parts named like an owner, class, method or bean, numbers and constants are not reported, and neither is a key that holds a generated value (`getAndIncrement()`, `nanoTime()`, `randomUUID()`) or a join inside an argument of another call. The Kotlin preset has no counterpart: the scan reads no types, so it cannot tell a map key from other calls. A local declared from `name()` or `toString()` of an enum, `toString()` of a `UUID`, `Integer` or `Long`, or `String.valueOf`, `Integer.toString` or `Long.toString` of an `int` or `long`, and never reassigned, is not a free-text part; a parameter or field typed `String` still is, whatever it holds in practice.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This map or set key joins two runtime strings with a delimiter, so the pairs "a-b" and "c", and "a" and "b-c", produce the same key: one entry overwrites or answers for another. Key it with a record, List.of(a, b) or a nested map, or encode the parts so the delimiter cannot appear in them. A number, an enum, an id that cannot hold the delimiter and a literal are fine.
- **Exception:** If this is intended, add `{"rule":"pmd/DelimitedLookupKey","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-ambiguous-lookup-key`](typescript-nitpicker.md#eslint-nitpicker-no-ambiguous-lookup-key), [Python counterpart `delimited-lookup-key`](python-nitpicker.md#python-rules-delimited-lookup-key), [Go counterpart `go-rules/delimited-lookup-key`](go-nitpicker.md#go-rules-delimited-lookup-key)

<a id="pmd-depthonlyworklist"></a>

### `pmd/DepthOnlyWorklist`

In main sources: a `while` worklist loop (`poll`, `pop` and similar on a queue) that can add more than one item per turn (`addAll`, two adds, or an add inside an inner loop or lambda), compares the depth of an item (`depth`, `level`, `hops`, `distance`: an accessor, a field, or a variable declared in the loop) with a limit, and has no visited set or mark anywhere in the loop (`contains`, `containsKey`, `putIfAbsent`, `computeIfAbsent`, `add` or `put` on a `Set` or `Map`, a field set to `true`). A depth limit bounds the length of a path, not the number of paths, so a shared item is expanded once per path. Tree children (`getChildren()`, `children()`, `getChildNodes()`, `getChild()`, a `children` field) are not reported. Allowed: `if (!expanded.add(item)) continue;` before adding the next items.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This worklist loop is bounded only by a depth limit and remembers nothing it has expanded. A depth limit bounds how long one path is, not how many paths there are: when items share children (a graph, not a tree), each item is expanded once per path that reaches it, so the work grows as the fan-out to the power of the depth and can run out of memory. Keep a Set of the items already expanded and skip an item that is in it (if (!expanded.add(item)) continue).
- **Exception:** If this is intended, add `{"rule":"pmd/DepthOnlyWorklist","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-depth-only-worklist`](typescript-nitpicker.md#eslint-nitpicker-no-depth-only-worklist)

<a id="pmd-destroyleavesdescendants"></a>

### `pmd/DestroyLeavesDescendants`

In main sources: `destroy()` or `destroyForcibly()` on a `Process` in a method that waits with a deadline (`waitFor(timeout, unit)`) and never reads `descendants()`, when the method starts that process (the local the call is on, set from `start()` or `exec(...)`, or from `start()` on a local `ProcessBuilder`) through a shell, a launcher or a script: the first string of a `ProcessBuilder`, `command(...)` or `Runtime.exec(...)` argument is `sh`, `bash`, `cmd`, `powershell`, `npx`, `npm`, `yarn` or `pnpm` running a script (`run`, `exec`, `test`, `start` and the like), `gradlew.bat`, `mvnw.cmd` or a `.sh`, `.bat`, `.cmd` or `.ps1` file. The POSIX `gradlew` and `mvnw` scripts replace themselves with the JVM (`exec`) and are not flagged. A POSIX shell with a single `-c` command (it runs the command in place) and a process started elsewhere are not flagged. Destroying the wrapper leaves its child running.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This destroys a process that the method started through a shell, a launcher or a script (sh, cmd, npm, npx, yarn, pnpm, gradlew.bat, mvnw.cmd, a .sh, .bat or .cmd file), after a wait with a deadline. destroy() and destroyForcibly() stop only that process; the real work runs in a child of it and keeps running, holding CPU, memory, files and ports, and may still write into a folder the caller is deleting. Destroy the descendants first: process.descendants().forEach(ProcessHandle::destroyForcibly), then the process itself, or start the executable directly without the wrapper.
- **Exception:** If this is intended, add `{"rule":"pmd/DestroyLeavesDescendants","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-wrapper-only-timeout`](typescript-nitpicker.md#eslint-nitpicker-no-wrapper-only-timeout), [Python counterpart `wrapper-only-timeout`](python-nitpicker.md#python-rules-wrapper-only-timeout)

<a id="pmd-disabledtest"></a>

### `pmd/DisabledTest`

Fix or delete this test instead of disabling it (@Disabled, @Ignore, @Test(enabled = false), assumeTrue(false)). Limit it to an environment with @EnabledOnOs or an assumption on a real condition.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/DisabledTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-droppedcallbackintest"></a>

### `pmd/DroppedCallbackInTest`

The callback this call returns never runs. Pass it on or call it: ctx.run(assertMax(123)) or assertMax(123).accept(ctx), not (ctx) -> assertMax(123) or a bare assertMax(123) statement.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/DroppedCallbackInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-eagerfallbackdoesio"></a>

### `pmd/EagerFallbackDoesIo`

In main sources: the fallback (last) argument of `Optional.orElse` (also `OptionalInt`, `OptionalLong`, `OptionalDouble`), `Map.getOrDefault`, `Objects.requireNonNullElse`, Guava `MoreObjects.firstNonNull` or Guava `Optional.or`, when it contains, outside a lambda, a call on a Spring Data `Repository`, `EntityManager` (jakarta or javax), MyBatis-Plus `BaseMapper`, `JdbcOperations` (`JdbcTemplate`), `NamedParameterJdbcOperations`, `RestOperations` (`RestTemplate`), `RestClient`, `java.net.http.HttpClient`, `KafkaOperations`, `JmsOperations`, `AmqpTemplate` or `MessageSendingOperations`, or an unqualified call of a method of the same class whose whole body is one `throw` and which returns a value. Left out: zero-argument `get*`, `is*` and `has*` calls and the `HttpClient` accessors (`connectTimeout`, `executor`, `followRedirects`, `proxy`, `version`, `sslContext`, `sslParameters`, `authenticator`, `cookieHandler`), constants, field reads, getters and pure calls, static calls on those types (`HttpClient.newHttpClient()`), `orElseGet`, `computeIfAbsent`, `requireNonNullElseGet`, calls inside a lambda or an anonymous class body in the fallback, and calls on project methods whose effect is unknown. The fallback is evaluated before the call whether or not it is needed, so every lookup runs the query, the save or the throw even when the value is present. Pass a supplier: `orElseGet(() -> repository.save(entity))`, `orElseThrow(...)` or `computeIfAbsent`.

- **Labels:** bug, performance, persistence
- **Scope:** Main sources only.
- **Allowed form:** The fallback argument of orElse, getOrDefault, requireNonNullElse, firstNonNull or Optional.or is evaluated before the call, whether or not it is needed. Here it calls (not a plain getter) a repository, EntityManager, MyBatis-Plus mapper, JdbcTemplate, RestTemplate, RestClient, HttpClient or messaging template, or a method that only throws, so the query, the save or the exception happens on every call, even when the value was present. Pass a supplier instead: optional.orElseGet(() -> repository.save(entity)), optional.orElseThrow(() -> new NotFoundException(id)), or map.computeIfAbsent(key, k -> client.fetch(k)). An exception fits a fallback that must run every time, which then belongs on its own line.
- **Exception:** If this is intended, add `{"rule":"pmd/EagerFallbackDoesIo","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-earlywaitonstartedwork"></a>

### `pmd/EarlyWaitOnStartedWork`

In main sources: a local variable initialized by `get()`, `get(timeout, unit)` or `join()` on a `Future` (`CompletableFuture` included) held in a local declared earlier in the same block by a call to `supplyAsync`, `runAsync`, `submit`, `schedule` or `sendAsync`, whose value is first read three or more statements later, while the statements in between call at least one method that is not a `get*`, `is*` or `has*` accessor, `join`, a logging call (`log`, `trace`, `debug`, `info`, `warn`, `error`) or a `Math` method, do not mention the future and do not `return`, `throw`, `break` or `continue`. While the caller waits, nothing else runs; move the wait to where the result is first used. Allowed: later work that relies on the task having finished (shared state, a file or row the task writes). Not reported: a wait inside a `try` block (the wait may need to finish before cleanup), a future whose name has a word of a synchronization point (`lock`, `ready`, `init`, `shutdown`, `flush`, `close`, `drain`, `done`, `exit`, `finish`, `complete`, `stop` and the like), and a future created in the same statement. The same holds for a `thread.join();` statement on a `Thread` declared earlier in the block (`new Thread(lambda)`, exactly `Thread` and not a subclass, followed by `thread.start()`, or `Thread.startVirtualThread(lambda)` / `builder.start(lambda)`) whose lambda only calls methods of locals created in the block before the thread (`new ...` or an array) and of its own variables, or `String` and `Math` methods, assigns nothing and has no `this`, field access or `new`, and the thread variable is not reassigned before the join: its result is first used where a later statement reads one of those locals. `Process.waitFor()` is not checked, since a process nearly always writes files or output the later code reads. A broad rule (lower priority in the report).

- **Labels:** performance, async
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Scope:** Main sources only.
- **Allowed form:** This waits for work started earlier (get() or join() on a Future, join() on a Thread), but the result is first used only after later statements that do not use it. While this waits, nothing else runs. Move the wait to where the result is first used, so that the independent work overlaps with the task. An exception fits only when the later work relies on the task having finished (shared state, a file or row the task writes, a required order).
- **Exception:** If this is intended, add `{"rule":"pmd/EarlyWaitOnStartedWork","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-early-wait-on-started-work`](typescript-nitpicker.md#eslint-nitpicker-no-early-wait-on-started-work), [Python counterpart `early-wait-on-started-work`](python-nitpicker.md#python-rules-early-wait-on-started-work)

<a id="pmd-elseafterjump"></a>

### `pmd/ElseAfterJump`

In main sources, report-only: an `else` block of three or more statements with control flow, after a branch of at most two statements that ends in `return`, `throw`, `continue`, `break` or `yield`. Left out: an `else if`, a negated condition, and a block that declares a name used later.

- **Labels:** simplification
- **Scope:** Main sources only.
- **Allowed form:** This else follows a branch that always leaves. Remove the else and put its code after the if, one level less deep.
- **Exception:** If this is intended, add `{"rule":"pmd/ElseAfterJump","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-epochnarrowedtoint"></a>

### `pmd/EpochNarrowedToInt`

In main sources: an epoch time (`System.currentTimeMillis()`, `toEpochMilli()`, `getEpochSecond()`, `Date.getTime()`, a name with `epoch` and a unit such as `expiresAtEpochSecond`, or a local set from one, also after `/ 1000`) cast to `int` or passed to `Math.toIntExact`, and an `int` sum compared with an epoch time (`authTime + maxAge < now`). Epoch milliseconds overflow an `int` at once and epoch seconds in 2038.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** An epoch time is cut to a 32-bit int here: epoch milliseconds overflow at once, and epoch seconds overflow in 2038 and turn a long lifetime into a date in the past. Keep epoch times in a long or an Instant (long expiresAt = Instant.now().getEpochSecond() + lifetimeSeconds), and compare them as long values.
- **Exception:** If this is intended, add `{"rule":"pmd/EpochNarrowedToInt","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-equalsleavesoutfield"></a>

### `pmd/EqualsLeavesOutField`

In main sources: an instance field of a class with a hand-written `equals(Object)` and `hashCode()` that neither method reads (directly or through its `getX()`, `isX()` or `x()` getter), while `equals` reads at least three other fields, `hashCode` at least one, and the field is the only one that both methods leave out. Reported only when the constructor sets the field from a parameter of the same name (or `builder.x`), a public getter returns it, and it is not `transient`, `volatile`, `id`, annotated `@Id`, `@Version` or `@EqualsAndHashCode.Exclude`, a lock, logger, atomic counter or thread, an array, a `boolean` flag, an `Optional`, date or time value, compiled pattern or matcher, statistics, metadata or estimate type, named like a time-to-live, creation time, source, origin, address, host, statistics or metadata value, named like a cache, lock, logger, listener, counter, executor or hash, assigned in a getter, `equals`, `hashCode` or `toString`, or a source of another field the constructor computes. Two objects that differ only in that field are equal. Add the field to both methods (`Objects.equals(extension, that.extension)`, `Objects.hash(..., extension)`). Not reported: `equals` that calls a method of the class, an inherited getter, reflection or passes `this` to a helper, and Lombok `@Data`, `@Value` and `@EqualsAndHashCode`.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This field is set by the constructor and returned by a getter, but neither equals nor hashCode reads it, while both compare the other fields of the class. Two objects that differ only in this field are equal, so a set or map keeps the wrong one. Add it to both methods: Objects.equals(extension, that.extension) and Objects.hash(groupId, artifactId, extension). An exception fits when the field is not part of the identity of the value: mark it transient or name it as a cache, lock or listener.
- **Exception:** If this is intended, add `{"rule":"pmd/EqualsLeavesOutField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-exhaustiveenumpredicate"></a>

### `pmd/ExhaustiveEnumPredicate`

In main sources: a boolean in a value position (returned, assigned, a lambda body, also inside a larger `&&`/`||` or as a ternary condition there) that compares one subject that reading cannot change (a variable, a `this` field, a no-argument `getX()`/`isX()` call, a record accessor; not `it.next()` or another call) with some constants of one enum, qualified or static-imported (`s == PAID || s == SHIPPED`, `o.status() != A && o.status() != B`, `s.equals(A) || B.equals(s)`, `Objects.equals(s, A)`, membership in `EnumSet.of`, `Set.of`, `List.of` or `Arrays.asList` of constants). Also a `switch` over a project enum with a `default` whose other branches all yield the same boolean and whose `default` yields the other (`case A, B -> true; default -> false`).

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** These comparisons list only some constants of an enum of the project, so a constant added later silently falls into the other case. Classify every constant: a switch expression without default (adding a constant then fails to compile), or a boolean each constant declares (PAID(true)).
- **Exception:** If this is intended, add `{"rule":"pmd/ExhaustiveEnumPredicate","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-fieldcanbefinal"></a>

### `pmd/FieldCanBeFinal`

Field {0} is only assigned during initialization; declare it final.

- **Labels:** simplification
- **Scope:** Main and test sources.
- **Fix:** With `nitpicker --fix --rule pmd/FieldCanBeFinal`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/FieldCanBeFinal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-filteredpositionalpairing"></a>

### `pmd/FilteredPositionalPairing`

In main sources: two lists read with the same index of a counting `for` loop (`a.get(i)` and `b.get(i)`), where one of them is a local made with `stream().filter(...)` or given `removeIf(...)` in the method and the other is not. After the first dropped entry the positions no longer line up. Two lists filtered the same way are left alone. So are two lists paired after an earlier `if (a.size() != b.size())` that returns, throws, breaks or continues, or inside an `if (a.size() == b.size())`, where both are parameters or locals that are only read after it and in lambdas. Also reported: a list that starts as an empty `new ArrayList<>()` and gets its entries from the only `add` of a for-each loop over the other list, when a pass can end without adding one (a `continue` before the `add`, or an `add` in only one branch). It is left alone when every pass adds an entry, ends the method, or records what it leaves out, in a list of errors or by turning a flag, and the pairing only runs when nothing was recorded.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This list leaves out entries (by a filter, or by a loop that skips some) before it is paired by index with another list that does not leave out the same ones, so after the first of them the positions no longer line up. Pair first and filter the pairs, or keep a placeholder for what is left out.
- **Exception:** If this is intended, add `{"rule":"pmd/FilteredPositionalPairing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-filtered-positional-pairing`](typescript-nitpicker.md#eslint-nitpicker-no-filtered-positional-pairing), [Rust counterpart `no-filtered-positional-pairing`](rust-nitpicker.md#rust-rules-no-filtered-positional-pairing)

<a id="pmd-firstelementofmaybeempty"></a>

### `pmd/FirstElementOfMaybeEmpty`

In main sources: the first element read with `list.get(0)`, `list.remove(0)`, `list.getFirst()` (receiver typed `List`), `array[0]`, `text.charAt(0)` (receiver typed `String`) or `collection.iterator().next()` (receiver typed `Collection`) on a parameter of a non-private method or constructor (`main(String[] args)` and varargs included) whose only guard is a null test: in the branch of `x != null`, after `x != null &&`, in the else branch of `x == null`, after `x == null ||`, or after an early `return` or `throw` on `x == null`. A value that is not null can still be empty (a parser result, a header list, a query), and the read then throws `IndexOutOfBoundsException`, `ArrayIndexOutOfBoundsException`, `StringIndexOutOfBoundsException` or `NoSuchElementException` on that one input. Test emptiness as well (`x != null && !x.isEmpty()`, `x.length > 0`). Counted as an emptiness or content test, anywhere in the same method or constructor: a call on the variable or on a call chain starting at it (`x.trim().isEmpty()`) to `isEmpty`, `isBlank`, `matches`, `size`, `length`, `hasNext`, `stream`, `contains`, `indexOf` or `toArray`; `x.length` on an array; a for-each over it; `startsWith`, `endsWith`, `equals`, `equalsIgnoreCase` or `contentEquals` against a string literal on either side (`x.startsWith("k")`, `"".equals(x)`, `x.equals("")`); and passing it to a method whose name contains `empty`, `blank`, `matcher`, `matches`, `hasLength`, `hasText`, `hasElements`, `size` or `length` (any case). Also allowed: a value built in the method (`List.of`, `Arrays.asList`, an array literal, a new collection or array, a string literal), a read inside a `for`, `while` or `do` loop, and a list or array that the method also reads at a higher index (a fixed-size pair). Fields, locals, private methods and variables with no null test are not read, to keep the rule narrow.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** The first element is read after only a null check. A value that is not null can still be empty: a parser result, a header list or a query returns an empty list, array or string, and get(0), [0], charAt(0) or iterator().next() then throws IndexOutOfBoundsException, ArrayIndexOutOfBoundsException, StringIndexOutOfBoundsException or NoSuchElementException on that one input. Test emptiness instead of, or as well as, null: if (init != null && !init.isEmpty()), values.length > 0 && values[0] == LIMIT, !text.isEmpty() && text.charAt(0) == '#'. Right code is not reported: a method that tests the value's emptiness, length, size or content anywhere (isEmpty, size, length, startsWith or equals with a literal, a for-each over it), a value built in the method (List.of, an array literal), and a read inside a loop.
- **Exception:** If this is intended, add `{"rule":"pmd/FirstElementOfMaybeEmpty","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-fixedportintest"></a>

### `pmd/FixedPortInTest`

In tests: a port written in the source that the test binds: `new ServerSocket(port)`, `new WireMockServer(port)`, WireMock `options().port(port)` and `@WireMockTest(httpPort = port)` or `httpsPort`, `MockWebServer.start(port)`, `new InetSocketAddress(port)` or `(host, port)` passed to a `create(...)` or `bind(...)` call, `@EmbeddedKafka(ports = ...)`, `@SpringBootTest(webEnvironment = DEFINED_PORT)` with `server.port=<number>` in its `properties` or in a `@TestPropertySource` of the class, Testcontainers `withFixedExposedPort(port, ...)` and `setPortBindings` with a `"host:container"` literal. The port is a literal other than 0, or a `final` field of the class or an enclosing class with such a value. Not flagged: port 0, a port from a variable, a method or the environment, a local variable or parameter named like the constant, `new ServerSocket(port, backlog)` and the other constructors with more arguments, WireMock options that also call `dynamicPort()`, an `InetSocketAddress` that is not bound (a client address, test data), `DEFINED_PORT` alone (its port comes from configuration files), and a class with a `main` method.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This test binds a fixed port, so it fails when the port is taken: by a second run of the suite, a parallel test worker, an application running on the machine or a socket of the previous test that is still closing. Ask for a free port and read the one the server got: port 0 for a socket or HttpServer, RANDOM_PORT with @LocalServerPort for Spring Boot (DEFINED_PORT with a server.port number is reported), dynamicPort() for WireMock (@WireMockTest without httpPort), start() without a port for MockWebServer, @EmbeddedKafka without ports, and getMappedPort() for a container.
- **Exception:** If this is intended, add `{"rule":"pmd/FixedPortInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-fixedsleepintest"></a>

### `pmd/FixedSleepInTest`

In tests: `Thread.sleep`, `TimeUnit.X.sleep`, `LockSupport.parkNanos`, `wait(ms)` and `join(ms)` (and an unchecked `join(Duration)`) outside a polling loop; Mockito's `after(ms)` with a check that could pass sooner (`after(ms)`, `.atLeastOnce()`, `.times(n)`); Playwright's `page.waitForTimeout(...)`; Awaitility's `until(() -> true)`. A sleep in a mock answer (`doAnswer`, `thenAnswer`) or in a thread body (`new Thread`, an executor, `CompletableFuture.runAsync`) is not flagged, nor one in a test-source class without test methods that implements or extends a type of the main sources (a fake that simulates latency; `messages/latency-fakes.mts`). `join(ms)` and `wait(ms)` get a timed-wait message: they return early, so the advice is to assert the result of `join(Duration)` or a latch `await`, not to poll.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** A fixed wait makes the test slow and flaky: a sleep or parkNanos outside a polling loop, after(ms) with a check that could pass sooner, or pollDelay(...).until(() -> true). Wait on the condition: a loop that checks it against a deadline (a sleep inside that loop is allowed), or verify(mock, timeout(1000)) for a mock. A timed wait, wait(ms) or join(ms), returns early but lets the test go on unchecked when the time runs out: assert the result of join(Duration) or of a latch await. A sleep in a mock answer, a thread body or a test fake that implements or extends a main class is allowed.
- **Exception:** If this is intended, add `{"rule":"pmd/FixedSleepInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-fixed-sleep-synchronization`](typescript-nitpicker.md#eslint-nitpicker-no-fixed-sleep-synchronization), [Python counterpart `sleep-in-test`](python-nitpicker.md#python-rules-sleep-in-test), [Go counterpart `go-rules/sleep-in-test`](go-nitpicker.md#go-rules-sleep-in-test), [Rust counterpart `no-sleep-before-assertion-in-tests`](rust-nitpicker.md#rust-rules-no-sleep-before-assertion-in-tests)

<a id="pmd-floatequalityintest"></a>

### `pmd/FloatEqualityInTest`

In tests: JUnit 5 (`Assertions`), JUnit 4 (`Assert`) and TestNG (`Assert`) `assertEquals` and `assertNotEquals` without a delta (also the message and `Supplier` overloads and the boxed `Object` ones), AssertJ `isEqualTo` and `isNotEqualTo` on a double or float assertion, and Hamcrest `is(...)` and `equalTo(...)` inside `assertThat`, when an argument is a fractional `double` or `float` literal (`0.1`, `-2.5`, `1e-3`, `0.5f`, `.5`), also negated; and `assertTrue` / `assertFalse` (JUnit 5, JUnit 4, TestNG) or AssertJ `assertThat(...).isTrue()` / `isFalse()` whose condition has a `==` or `!=` with such a literal, or `Double.compare(x, 0.1) == 0`. The delta overload, `isCloseTo(0.1, within(1e-9))`, Hamcrest `closeTo`, integral literals (`1.0`, `2e3`) ordering comparisons and `Math.abs(x - 0.1) < 1e-9` are not flagged.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** Do not assert exact equality with a fractional floating-point literal: a computed 0.1 + 0.2 differs from 0.3 in the last bits, so the test fails on rounding noise or passes by luck. Give the comparison a tolerance: assertEquals(expected, actual, delta) in JUnit and TestNG, assertThat(actual).isCloseTo(expected, within(1e-9)) in AssertJ, or assertThat(actual, closeTo(expected, 1e-9)) in Hamcrest. The same goes for assertTrue(x == 0.1), assertThat(x == 0.1).isTrue() and Double.compare(x, 0.1) == 0. An integral literal such as 1.0 is exact and allowed.
- **Exception:** If this is intended, add `{"rule":"pmd/FloatEqualityInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-foreachsideeffect"></a>

### `pmd/ForEachSideEffect`

Do not change a captured collection, array or field inside a stream forEach or peek. Build the result with map(...) and collect or toList(), or use a for loop.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/ForEachSideEffect","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-forwarddropsparameter"></a>

### `pmd/ForwardDropsParameter`

In main sources: an `@Override` method with parameters whose body is one call (a `return` or a statement) to a method of the same name on `super`, or on a field whose declared type is a class or interface the class extends or implements (`this.delegate` too), that passes only some of the method's parameters, each as a plain variable, while another parameter is read nowhere (varargs excepted). The caller's value is silently lost; `pmd/UnusedFormalParameter` skips overrides, so this is the gap. Pass the parameter on (`return delegate.render(template, locale, strict);`), or call the overload that takes it. Allowed: a call to an overload of the class itself (an adapter for a fixed signature), a delegate of another type, a body that does more than forward, and a `throw` for an unsupported value.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This override never reads one of its parameters and only forwards the call to a same-named method without it, so the value passed by the caller is silently lost. Pass the parameter on (return delegate.send(message, headers, timeout);), or call the overload that really takes it. An exception fits when the value does not apply to this class: say so with a throw, or keep the unused parameter out of the forwarded call on purpose in a documented adapter.
- **Exception:** If this is intended, add `{"rule":"pmd/ForwardDropsParameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-forwardingmethodalias"></a>

### `pmd/ForwardingMethodAlias`

In main sources: an instance method of a class, enum or record whose body only passes its parameters, in order (or through `this`), to another method of the same class with the same parameter types, return type and `throws` (`return sum(items);`).

- **Labels:** simplification
- **Scope:** Main sources only.
- **Allowed form:** This method only passes its parameters, in order, to another method of the same class. Call that method directly and delete the alias. Overrides, annotated methods (a deprecated alias) and factories named of or from are allowed.
- **Exception:** If this is intended, add `{"rule":"pmd/ForwardingMethodAlias","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-forwardingmethodaliasrename"></a>

### `pmd/ForwardingMethodAliasRename`

This method only passes its parameters, in order, to a less visible method of the same class. Rename that method to this method's name and delete the alias. Overrides, annotated methods (a deprecated alias) and factories named of or from are allowed.

- **Labels:** simplification
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/ForwardingMethodAliasRename","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-futurejoinedwherestarted"></a>

### `pmd/FutureJoinedWhereStarted`

In main sources: `CompletableFuture.supplyAsync(...)` or `runAsync(...)` (with or without an executor) whose result is joined in the same expression with `join()` or `get()` and no timeout, and a stream pipeline whose `map` or `mapToObj` lambda starts a task per element (the lambda result is `CompletableFuture.supplyAsync` or `runAsync`, `submit` on an `ExecutorService`, or a call to a method of the same class annotated `@Async`) and whose next stage (optionally after `filter`, `peek` or `distinct`) joins it with `CompletableFuture::join`, `Future::get` or a lambda that calls `join()` or `get()` on it. Left out: `get(timeout, unit)`, `executor.submit(task).get()` in one expression, futures that are only looked up or derived in the lambda (`futures.get(i)`, `map.get(id)`, `f.thenApply(...)`), a `sorted` stage in between (it buffers every element, so all tasks start first), and pipelines that collect the futures first and join afterwards. A stream moves one element through all stages before it takes the next, so each task is started and waited for before the next one starts: the code looks parallel and runs in sequence. Collect the futures into a list first (`toList()`), then join in a second pipeline.

- **Labels:** bug, performance, async
- **Scope:** Main sources only.
- **Allowed form:** A future is started and waited for in the same step, so the tasks run one at a time. In a stream, map(id -> supplyAsync(...)) followed by map(CompletableFuture::join) moves one element through every stage before it takes the next: it starts one task, waits for it, and only then starts the next, with a thread hop added. The same holds for supplyAsync(...).join() or runAsync(...).join() written as one expression. Start all the tasks first and join afterwards: collect the futures into a list (toList()), then pending.stream().map(CompletableFuture::join).toList(). If the work is not meant to run concurrently, call the method directly. An exception fits a single call that is moved to another executor on purpose.
- **Exception:** If this is intended, add `{"rule":"pmd/FutureJoinedWhereStarted","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-futurewithoutexception"></a>

### `pmd/FutureWithoutException`

In main sources: a local `CompletableFuture` created with `new CompletableFuture<>()` and completed with `complete(...)` only inside a lambda or anonymous class (a listener or callback) or through the reference `future::complete`, while nothing in the method calls or references `completeExceptionally`, `cancel`, `obtrudeException`, `orTimeout` or `completeOnTimeout` on it. When the work behind the callback fails, the future never completes and whoever waits on it waits forever. Allowed: complete it exceptionally from the error callback (`client.onFailure(reply::completeExceptionally)`), or use an API that returns a `CompletableFuture` itself (`CompletableFuture.supplyAsync(task, executor)`, `HttpClient.sendAsync`). A future passed as an argument or assigned elsewhere (a map of pending calls) is left to that owner; `complete(...)` called directly in the method, or from a lambda passed to a `ScheduledExecutorService` `schedule`, `scheduleAtFixedRate` or `scheduleWithFixedDelay` (a timer, which cannot fail), is not reported. The TypeScript preset reports the same mistake on a `new Promise` executor (`nitpicker/require-promise-reject`), Python on an `asyncio` future (`future-without-exception`) and Kotlin as `kotlin-source/FutureWithoutException`. A future completed only by `complete(null)` as the whole body of a no-argument callback passed to a `stop(...)` method, as in `container.stop(() -> stopped.complete(null))`, is left out: that callback has no failure path.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** Complete the future on the failure path too: call future.completeExceptionally(error) from the error callback of the listener, or catch the failure in the callback and pass it on, or use an API that returns a CompletableFuture itself, such as CompletableFuture.supplyAsync(task, executor) or HttpClient.sendAsync. This future is completed only with complete(...) from a callback, so when the work behind the callback fails it never completes and whoever waits on it waits forever.
- **Exception:** If this is intended, add `{"rule":"pmd/FutureWithoutException","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-generatedequalsskipssuperclass"></a>

### `pmd/GeneratedEqualsSkipsSuperclass`

In main sources: `@EqualsAndHashCode`, `@Data` or `@Value` on a class that extends a project class with instance fields (also further up the chain), with no `callSuper` argument, no hand-written `equals` or `hashCode` and no `lombok.equalsAndHashCode.callSuper` in `lombok.config`.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This class extends a project class, which declares fields, but the equals and hashCode that Lombok generates ignore inherited fields unless callSuper is set, so two objects that differ only in those fields are equal. Write @EqualsAndHashCode(callSuper = true), or callSuper = false when ignoring them is intended.
- **Exception:** If this is intended, add `{"rule":"pmd/GeneratedEqualsSkipsSuperclass","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-generatedmembercycle"></a>

### `pmd/GeneratedMemberCycle`

In main sources, with Lombok on the compile classpath: a field that closes a cycle of fields that a generated `toString` or `equals`/`hashCode` (`@Data`, `@Value`, `@ToString`, `@EqualsAndHashCode`) follows. A cycle is a class that holds itself both as a single reference and in a collection (a parent and its children), or two or more such classes that refer to each other, directly or through a `Collection`, `Map`, `Optional` or array element type. One finding per cycle, on the single reference that points back; a tree (only children) or a list (only `next`) is not a cycle.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** The generated toString, equals and hashCode can follow this field around a cycle of fields, so the first log line, HashSet or cache lookup of an object in the cycle recurses until StackOverflowError. Mark the back reference @ToString.Exclude and @EqualsAndHashCode.Exclude, or list the included fields with onlyExplicitlyIncluded = true. A field that only ever points down a tree, never back up, is the intended case.
- **Exception:** If this is intended, add `{"rule":"pmd/GeneratedMemberCycle","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-generatedonhandwrittencode"></a>

### `pmd/GeneratedOnHandWrittenCode`

Remove the annotation from hand-written code: JaCoCo skips code carrying an annotation whose name contains Generated, and PIT skips @Generated, so this is not measured. Put the JPA @GeneratedValue on the field.

- **Labels:** tests, maintainability
- **Scope:** Main and test sources.
- **Fix:** With `nitpicker --fix --rule pmd/GeneratedOnHandWrittenCode`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/GeneratedOnHandWrittenCode","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-genericpackagename"></a>

### `pmd/GenericPackageName`

In main sources: a package with a segment `util`, `utils`, `utility`, `utilities`, `helper`, `helpers`, `manager`, `managers`, `common`, `commons`, `misc` or `miscellaneous`.

- **Labels:** style
- **Scope:** Main sources only.
- **Allowed form:** Name this package for what it holds, not util, helper, manager, common or misc. Pure logic shared between features goes in the shared package under a name that says what it does. An exception fits only for a name a framework requires.
- **Exception:** If this is intended, add `{"rule":"pmd/GenericPackageName","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-generictypename"></a>

### `pmd/GenericTypeName`

In main sources: a class, interface, enum, record or annotation whose last name word is `Util`, `Utils`, `Utility`, `Utilities`, `Helper`, `Helpers`, `Manager`, `Managers`, `Common`, `Commons`, `Misc` or `Miscellaneous` (trailing digits and a closing `Functions`, `Methods`, `Module`, `Mixin`, `Base`, `Classes` or `Impl` are ignored). `AuthenticationManager`, `TransactionManager`, `CacheManager`, `EntityManager`, `SessionManager`, `ConnectionManager`, `LockManager` and `ResourceManager`, and a type that extends or implements a type with the same last word (`CustomHelper extends BaseHelper`), pass. The file is named after its public type, so this covers file names. A manager that is a domain term of the project (`PackageManager`) takes the exception.

- **Labels:** style
- **Scope:** Main sources only.
- **Allowed form:** Name this type for what it does (PriceRounder, OrderTotals), not Utils, Helper, Manager, Common or Misc. Pure logic shared between features goes in the shared package under such a name. An exception fits only for a name a framework requires.
- **Exception:** If this is intended, add `{"rule":"pmd/GenericTypeName","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-getterreturnssiblingfield"></a>

### `pmd/GetterReturnsSiblingField`

In main sources: a parameterless `get`, `is` or `has` getter of a class, enum or record whose whole body is `return field;` (or `return this.field;`) where the class has a field named for the getter (ignoring an `m`, `my` or `_` prefix and case) and the returned field is another field of the same type whose name differs from it in exactly one word, or a single-word getter whose field is the counterpart in a fixed list (`width`/`height`, `left`/`right`, `top`/`bottom`, `min`/`max`, `request`/`response`, `audio`/`video`, `read`/`write`, `input`/`output`, `key`/`value`, `start`/`end`, `first`/`last`) (`getLeft()` returning `right`, `getScrollWidth() returning `areaHeight`, `getTrustStore()`returning`keyStore`, two getters that return each other's list). A cloned getter kept the old field, so the wrong value is served and the code compiles. Return the field the getter is named for, or rename the getter. Allowed: a getter that computes or delegates, a getter whose name matches no field, a sibling of another type, an abbreviation of the same word (`baseDir`for`getBaseDirectory`), a single-word name whose returned field is not its known counterpart, and an alias field with an extra word (`areaNameAlias`).

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This getter returns a different field than its name says: getScrollWidth() returns areaHeight although the class also has a field named for the getter, and the two names differ in a single word. A neighbouring getter was cloned and only the method name was changed, so the wrong value is served and the code still compiles. Return the field the getter is named for (return areaWidth;), or rename the getter when the sibling field is what it should expose. An exception fits a getter that deliberately exposes a related field and says so in its name.
- **Exception:** If this is intended, add `{"rule":"pmd/GetterReturnsSiblingField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-gitwithinheritedenvironmentintest"></a>

### `pmd/GitWithInheritedEnvironmentInTest`

In tests: `git` started through `ProcessBuilder` or `Runtime.exec` that changes a repository in another folder (`directory(..)`, `-C`, `init <folder>`, `cd` in an `sh -c` line) with the parent environment. Under a git hook, `GIT_DIR` sends the write to the hook's repository. A command built up in a list or array is read, and a helper's parameters are followed to its calls in the same file; a helper with no call there is reported only when the file makes a temporary folder. Not flagged: reads and `clone`, `git init --bare <folder>`, which ignores an inherited `GIT_DIR`, the project's own folder, a file that names `GIT_DIR`, `GIT_INDEX_FILE`, `GIT_WORK_TREE`, `GIT_COMMON_DIR` or the `"GIT_"` prefix, names a method such as `scrubGitEnvironment()` or takes variables it does not spell out from an environment, and a builder handed to code outside the file.

- **Labels:** tests, bug
- **Scope:** Test sources only.
- **Allowed form:** Remove every GIT\_ variable from the process builder before starting git in another folder. Under a git hook, GIT_DIR makes the command write to the repository the hook runs in.
- **Exception:** If this is intended, add `{"rule":"pmd/GitWithInheritedEnvironmentInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-inherited-git-environment`](typescript-nitpicker.md#eslint-nitpicker-no-inherited-git-environment), [Rust counterpart `no-inherited-git-environment-in-tests`](rust-nitpicker.md#rust-rules-no-inherited-git-environment-in-tests)

<a id="pmd-globalstateleakintest"></a>

### `pmd/GlobalStateLeakInTest`

In tests: a change to process-wide state that nothing in the class puts back: `System.setProperty`, `clearProperty` and `setProperties`, `Locale.setDefault`, `TimeZone.setDefault`, `System.setOut`, `setErr` and `setIn`, `Thread.setDefaultUncaughtExceptionHandler`, `Security.addProvider` and `insertProviderAt`, `setDefault` on `CookieHandler`, `Authenticator`, `ProxySelector`, `ResponseCache` and `SSLContext`, `HttpsURLConnection.setDefaultSSLSocketFactory` and `setDefaultHostnameVerifier`, and a write to a static field or a call to a static `set...` method (not `setUp...`) of a project class. A call that puts back a value saved from the same state (`System.out`, `Locale.getDefault()`, the same property key) after a redirect in the same method is not reported itself, nor is a `System.clearProperty` of that key in the branch of an `if` where the saved value of it is `null` (the key written as the same literal or constant name), so an unprotected restore is reported on the redirect only. It counts as restored when the same state is set again in a `finally` of the same method, in an `@AfterEach`, `@AfterAll`, `@After` or `@AfterClass` method (TestNG `@AfterMethod`, `@AfterClass`, `@AfterTest`, `@AfterSuite`, `@AfterGroups`), in an `afterEach`, `afterAll`, `after`, `close` or `tearDown` method of the class or an outer class, or in a method of the class that one of those calls; for a project class a `reset...`, `clear...` or `restore...` call on it counts too. A change inside one of those places is not reported, nor one in the body of a try-with-resources whose resources name the changed class or a restoring extension type (`try (var frozen = Clock.frozen())`), nor one under junit-pioneer `@RestoreSystemProperties`, `@DefaultLocale`, `@DefaultTimeZone` or `@StdIo`, next to a system-stubs `@SystemStub` or system-rules `@Rule` field of the matching kind, or inside a `restoreSystemProperties(...)`, `tapSystemOut(...)`, `withTextFromSystemIn(...)` or system-stubs `execute(...)` lambda.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This test changes process-wide state and nothing in the class puts it back, so the tests after it pass or fail depending on the order they run in. Save the old value and restore it in finally or in an @AfterEach or @AfterAll method, or let an extension set and restore it: junit-pioneer @SetSystemProperty, @RestoreSystemProperties, @DefaultLocale or @DefaultTimeZone, a system-stubs @SystemStub field, or system-lambda restoreSystemProperties(...).
- **Exception:** If this is intended, add `{"rule":"pmd/GlobalStateLeakInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-growingprocessarguments"></a>

### `pmd/GrowingProcessArguments`

In main sources: `String.join(File.pathSeparator, ...)` or `collect(Collectors.joining(File.pathSeparator))` (also `File.pathSeparatorChar` or `System.getProperty("path.separator")`) that goes into the arguments of a process the method starts: inline in `new ProcessBuilder(...)`, `command(...)` or `Runtime.exec(...)`, in a list literal or an `add`/`addAll` on the list passed there, or through a local that is passed there as is and never has its `length()` checked. A class path set through the `CLASSPATH` environment variable and an `@args` file are not flagged. A single argument past 128 KiB on Linux, or a command line past 32,767 characters on Windows, stops the process from starting.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This joins a class path or path list into one argument of a process the method starts. The operating system limits a single argument (128 KiB on Linux) and the whole command line (32,767 characters on Windows), so the process does not start ("Argument list too long", "The command line is too long") once the project has enough modules or dependencies. Pass the list another way: an argument file (@args.txt for java, javac and many tools), the CLASSPATH environment variable or a manifest-only jar for a class path, or standard input.
- **Exception:** If this is intended, add `{"rule":"pmd/GrowingProcessArguments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-growing-process-arguments`](typescript-nitpicker.md#eslint-nitpicker-no-growing-process-arguments), [Python counterpart `growing-process-arguments`](python-nitpicker.md#python-rules-growing-process-arguments)

<a id="pmd-handbuiltbean"></a>

### `pmd/HandBuiltBean`

In main sources: `new` on a class of the build with a Spring stereotype that has, itself or inherited, an injected field (`@Autowired`, `@Inject`, `@Resource`, `@PersistenceContext`), a `@PostConstruct` or `@PreDestroy` method, or a proxy annotation (`@Transactional`, `@Async`, caching, method security, `@Retryable`) on the class or a method. Silent where the value can be passed to a constructor or setter or is filled or called by hand, for static fields, for `@Configurable` classes, in `@Bean` methods, configuration classes and factories, in a file that calls `autowireBean`, `initializeBean`, `registerBean` or `genericBeanDefinition`, in the class itself, and where the surrounding class also accepts that type. A class that autowires itself in its constructor and AspectJ weaving are not seen.

- **Labels:** bug
- **Scope:** Main sources: `new` on a Spring component of the build.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Inject the bean: a copy built with new has no injected fields, no lifecycle callbacks and no proxy, so annotations such as @Transactional do nothing.
- **Exception:** If this is intended, add `{"rule":"pmd/HandBuiltBean","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-handlereleasedonlyonsuccess"></a>

### `pmd/HandleReleasedOnlyOnSuccess`

In main sources: a single-parameter lambda passed to `thenCompose`, `thenApply`, `thenAccept`, `thenRun` (or their `Async` forms) whose parameter is closed or released (a call named `close`, `asyncClose`, `closeAsync`, `release`, `dispose` or `releaseConnection` on it or with it as an argument) only inside a nested success stage of that lambda, never in `whenComplete`, `handle`, `exceptionally`, a `finally` or a `catch`. When a later stage fails the release is skipped and the handle leaks. Use `read(handle).whenComplete((result, error) -> close(handle))`. Not reported: a handle that the lambda returns, stores, assigns or passes to `complete`, `put`, `add` or `set` (ownership moves), and the early-return-before-release form.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** The value this stage receives is closed or released only inside a later success stage (thenApply, thenCompose, thenAccept). When a later stage fails, the future completes exceptionally and the release never runs, so the handle leaks with its buffers and timers. Release it where every outcome passes: read(handle).whenComplete((result, error) -> close(handle)), or handle(...) with the release first. An exception fits a handle that a later stage stores or returns, so the owner releases it.
- **Exception:** If this is intended, add `{"rule":"pmd/HandleReleasedOnlyOnSuccess","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-handsplithttpheader"></a>

### `pmd/HandSplitHttpHeader`

In main sources: a structured header value (`Content-Type`, `Accept*`, `Cache-Control`, `If-None-Match`, `If-Match`, `Cookie`, `Set-Cookie`, `Forwarded`, `Vary`, `Content-Disposition`, from the same sources as `HttpValueCase`) split by hand: `split(",")` or `split(";")`, a `StringTokenizer` or a Spring `StringUtils` tokenizer, or a Guava `Splitter`. Parse it with `MediaType.parseMediaType` or `MediaType.parseMediaTypes`, `ContentDisposition.parse`, `HttpCookie.parse` or the servlet cookie API; a library that is itself the parser takes an `exceptions` entry for `pmd/HandSplitHttpHeader`. `X-Forwarded-For` lists are not structured and are left alone.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This splits a structured header by hand, which breaks on quoted values, whitespace around separators and quality weights. Parse it instead: MediaType.parseMediaType(value) or MediaType.parseMediaTypes(value) for Content-Type and Accept, ContentDisposition.parse(value), HttpCookie.parse(value) or the servlet cookie API for cookies. A library that is itself the parser takes an exceptions entry.
- **Exception:** If this is intended, add `{"rule":"pmd/HandSplitHttpHeader","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-raw-http-value`](typescript-nitpicker.md#eslint-nitpicker-no-raw-http-value), [Python counterpart `hand-split-http-header`](python-nitpicker.md#python-rules-hand-split-http-header), [Go counterpart `go-rules/hand-split-http-header`](go-nitpicker.md#go-rules-hand-split-http-header)

<a id="pmd-hardcodedsecret"></a>

### `pmd/HardcodedSecret`

In main sources: a secret-looking string literal given to a name ending in `password`, `passwd`, `pwd`, `passphrase`, `secret`, `token`, `credentials`, `apiKey`, `privateKey`, `accessKey`, `secretKey`, `authKey`, `signingKey`, `encryptionKey`, `hmacKey` or `jwtKey` (a trailing `Value`, `Raw`, `Str`, `String`, `Text` or `Plain` is ignored; tokenizer markers such as `eosToken` are not secrets): a variable or field, an assignment, a setter or builder call (`setPassword("...")`, `.password("...")`), a `put`, `putIfAbsent`, `setProperty`, `set` or `getOrDefault` with a secret-named key, or the fallback of `System.getProperty(key, "...")`. The value rules are the shared ones (`shared/naming/secret-words.mts`): six characters or more with letters and digits, or three character classes, or eight characters or more with a lowercase letter followed by an uppercase one for a `password`, `passwd` or `passphrase` name; placeholders, environment variable names, paths, message keys, URLs, regular expressions and a value equal to the name are not secrets. The literal that opens the value counts (`"...".toCharArray()`, `"..." + suffix`, `.trim()`, `.getBytes()`, `orElse("...")`, either branch of `?:`). Read the secret from the environment or a secrets manager and inject it; an exception fits a public test key.

- **Labels:** security
- **Scope:** Main sources only.
- **Allowed form:** Read this secret from the environment or a secrets manager and inject it: this value is a hardcoded secret.
- **Exception:** If this is intended, add `{"rule":"pmd/HardcodedSecret","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-hashcodedisagreeswithequals"></a>

### `pmd/HashCodeDisagreesWithEquals`

In main sources: a hand-written `hashCode()` of a class with a hand-written `equals(Object)` (no Lombok `@Data`, `@Value` or `@EqualsAndHashCode`) that reads an instance field `equals` does not compare, or returns `super.hashCode()` or `System.identityHashCode(this)` in a class with no superclass while `equals` compares fields. Fields and getters count as reads (`getX()`, `isX()`, `x()`). Equal objects then land in different hash buckets and `contains`, `get` and `remove` miss them. Build both from the same fields: `hashCode` may use a subset of what `equals` compares, never more. Not reported: a `hashCode` that is a subset of `equals`, a cached hash (a field assigned in `hashCode`, a field named like a hash, a field computed in the constructor, a field assigned from a call whose name contains `hash`, a field that feeds a compared field in the constructor such as `this.id = prefix + taskId`), `equals` that calls `super.equals`, delegates to another method of the class, passes `this` to a helper or uses reflection, and classes with a superclass for the identity form.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This hashCode reads a field that equals does not compare, or returns the identity hash (super.hashCode()) although equals compares fields, so two objects that are equal get different hashes and HashSet and HashMap lookups, remove and contains miss them. Build both from the same fields: hashCode may use a subset of what equals compares, never more. Keep mutable state out of both: equals compares listener, hashCode returns Objects.hash(listener).
- **Exception:** If this is intended, add `{"rule":"pmd/HashCodeDisagreesWithEquals","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-hashorderassertedintest"></a>

### `pmd/HashOrderAssertedInTest`

In tests: AssertJ `assertThat(x).containsExactly(a, b, ...)` with two or more values, or JUnit `assertArrayEquals` against an array of two or more elements (for the array forms: the listings and the reflection members), where `x` has no defined order: `new HashSet<>(...)`, `Set.of(...)` with two or more elements, `collect(Collectors.toSet())`, `keySet()`, `values()` or `entrySet()` of a `new HashMap<>()` or of a `Map.of(...)` with two or more entries, `File.list()`, `File.listFiles()`, `Class.getDeclaredMethods()`, `getMethods()`, `getDeclaredFields()` or `getDeclaredConstructors()`, written in the assertion or in a local variable of the test that is assigned once and passed to nothing but assertions. Not flagged: an array or collection passed to another call first (`Arrays.sort(files)`), `LinkedHashSet`, `TreeSet`, `LinkedHashMap`, a `Set` whose value comes from a method, `containsExactlyInAnyOrder`, a single expected value, and Google Truth's `containsExactly`, which ignores order.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This assertion expects a fixed order from a value whose order nothing promises: a HashSet, a HashMap view, Set.of or Map.of, Collectors.toSet(), a directory listing or the members reflection returns. It passes on one JDK, file system or machine and fails on another. Use containsExactlyInAnyOrder, compare with a Set, or sort the value before the assertion (Arrays.sort for an array).
- **Exception:** If this is intended, add `{"rule":"pmd/HashOrderAssertedInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-hashorderinorderedoutput"></a>

### `pmd/HashOrderInOrderedOutput`

In main sources: a local variable or field that the method or class creates only as `new HashSet<>()` or `new HashMap<>()` (no annotation, never given another value) whose elements, keys, `values()` or entries reach ordered output in hash order: `String.join` or `Collectors.joining` over it (also through an unsorted stream), a loop over it that appends the loop variable (or a value read from it) to a `StringBuilder` or `StringJoiner` (a loop that appends constants or only reads the length passes, as does a method that builds a SQL `select`, `where` or `in (...)` text), or, when its element or key type is `Class`, an enum or `Object` (hashed by identity, so the order changes on every run), a returned `new ArrayList<>(...)`, `List.copyOf`, `toList()`, `toArray()` or `collect(toList())`. Generated files, SQL and schemas then change between builds and tests flake. Create a `LinkedHashSet` or `LinkedHashMap` (or a `TreeSet` or `TreeMap`), or sort before the sink. Allowed: sorted streams, `LinkedHash*` and `Tree*` collections, order-free uses (sums, `contains`), and sinks inside a `throw`, an exception constructor, a log or assertion message or a `toString`, `describe`, `dump` or `*Message` method. Returned lists of `String`-keyed registries and sinks reached through another method or a field of another object are not read.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Allowed form:** Hash order reaches ordered output here: a HashSet or HashMap (or an unsorted stream over it) is joined into a string or appended to a StringBuilder or StringJoiner in a loop, or, when its keys are Class, enum or Object values hashed by identity, copied into a returned list or array. The order differs between JVMs and library versions, so generated files, SQL and schemas change between builds and tests flake. Create a LinkedHashSet or LinkedHashMap (or a TreeSet or TreeMap) instead, or sort before the sink (`set.stream().sorted().collect(Collectors.joining(","))`). An exception fits only for output whose order is irrelevant, such as a set shown in a log line.
- **Exception:** If this is intended, add `{"rule":"pmd/HashOrderInOrderedOutput","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-headcuterroroutput"></a>

### `pmd/HeadCutErrorOutput`

In main sources: `substring(0, n)` (also `StringUtils.left`, `abbreviate` or `truncate`) of a variable or field named for process output or a stack trace (`stderr`, `stdout`, `stackTrace`, `errorOutput`, or a name ending in `Stderr`, `Stdout`, `StackTrace` or `ErrorOutput`; also through `trim()` or `toString()`) or of `StringWriter.toString()` (a printed stack trace), when the cut text goes, directly or through a local, into a `Throwable` constructor or an `error(...)` or `fatal(...)` log call. An expression that also keeps the end (`substring(length - n)`) and a cut to a literal length under 40 (a prefix, not a message) are not flagged. Tools and stack traces print the cause at the end.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This keeps only the start of the output of a tool or of a stack trace and puts it into an exception or an error log. Build tools, compilers, test runners and stack traces print the cause at the end (the failing task, the last "Caused by:", the summary), so the message keeps the banner and drops the reason. Keep the end (output.substring(Math.max(0, output.length() - 4000))), or the start and the end with a marker between them.
- **Exception:** If this is intended, add `{"rule":"pmd/HeadCutErrorOutput","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-head-cut-error-output`](typescript-nitpicker.md#eslint-nitpicker-no-head-cut-error-output), [Python counterpart `head-cut-error-output`](python-nitpicker.md#python-rules-head-cut-error-output)

<a id="pmd-hostportcolonsplit"></a>

### `pmd/HostPortColonSplit`

In main sources: `split(":")` (with or without a limit) on a value named `host`, `hostname`, `authority`, `origin` or `*Host`, a `getAuthority()` call, or a `Host`, `X-Forwarded-Host` or `:authority` header read, and `host.substring(0, host.indexOf(":"))`. An IPv6 literal (`[::1]:3000`) has colons of its own, so the host becomes `[` and the port is lost. A method that contains a `"["` or `"]"` literal is skipped; `lastIndexOf(":")` is not reported.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This cuts a host and port at ":". An IPv6 literal such as [::1]:3000 has colons of its own, so the host becomes "[" and the port is lost or wrong. Parse it with URI (new URI("http://" + host).getHost() and getPort()), Guava HostAndPort.fromString(host), or cut after the closing bracket. A value that is known not to be an IPv6 address takes an exceptions entry.
- **Exception:** If this is intended, add `{"rule":"pmd/HostPortColonSplit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-host-port-colon-split`](typescript-nitpicker.md#eslint-nitpicker-no-host-port-colon-split), [Python counterpart `host-port-colon-split`](python-nitpicker.md#python-rules-host-port-colon-split), [Go counterpart `go-rules/host-port-colon-split`](go-nitpicker.md#go-rules-host-port-colon-split)

<a id="pmd-httpclientwithoutbootbuilder"></a>

### `pmd/HttpClientWithoutBootBuilder`

In main sources of a Boot application with Actuator or micrometer tracing: a client given its own timeouts without Boot's builder (`RestClient.builder()` or `WebClient.builder()` with `requestFactory` or `clientConnector`, `new RestTemplate(factory)` or one with `setRequestFactory`), in a `@Bean` method or an instance field, initializer or constructor of a stereotype class. A client without timeouts or built per call is left to the Spring rules. Silent in a reactive application for `RestClient` and `RestTemplate`, with Sleuth or the OpenTelemetry starter, in an exporter, sender or health indicator, and for a file that handles observation, customizers, interceptors or `configure`.

- **Labels:** bug, reliability
- **Scope:** Main sources of a Spring Boot application with Actuator or a tracing bridge.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Build the client from the injected RestClient.Builder, WebClient.Builder or RestTemplateBuilder: a client from a static factory gets no observation, customizer or configured timeout, so its calls are missing from metrics and traces. Only Spring-managed classes and @Bean methods are checked, and a file that sets observation or client customizers itself is left alone.
- **Exception:** If this is intended, add `{"rule":"pmd/HttpClientWithoutBootBuilder","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-httpvaluecase"></a>

### `pmd/HttpValueCase`

In main sources: a value read from a header getter (`getHeader`, `getHeaderString`, `HttpHeaders.getFirst`, `HttpRequest` `headers().firstValue`, `getContentType()` of a servlet request, an `@RequestHeader String` parameter) of a header whose value is case-insensitive (`Content-Type`, `Accept*`, `Content-Encoding`, `Transfer-Encoding`, `Connection`, `Upgrade`, `Cache-Control`, `Authorization`, `Host`, `Origin`, `Forwarded`, `X-Forwarded-Proto`, `Vary` and the like), or a `URI.getScheme()` or `getHost()`, directly or through a local that is never assigned again, compared with a string literal by `equals`, `startsWith`, `endsWith`, `contains` or `switch`, or used as the key of `contains`, `containsKey` or `get`; also `startsWith("__Host-")` or `startsWith("__Secure-")` on a cookie name, and a lookup in a table named `mime` or `contentType` with a file extension from `substring(lastIndexOf("."))`, `getExtension` or `getFilenameExtension`. `toLowerCase`, `equalsIgnoreCase` and a parser (`MediaType.parseMediaType`) on the way clear it. A header name read through `getHeader` or `HttpHeaders` is already case-insensitive and is never reported, and an HTTP method is case-sensitive and not part of the rule. A comparison of a `URI` scheme needs `equalsIgnoreCase`; `java.net.URL.getProtocol()` is already lower case.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This compares exact text, but media types, charsets, encodings, URI schemes and hosts, cookie name prefixes and file extensions are case-insensitive, so Application/JSON, HTTPS or photo.PNG is missed. Lowercase the value first (value.toLowerCase(Locale.ROOT)) or use equalsIgnoreCase, or parse it: MediaType.parseMediaType(value) and MimeTypeUtils for media types, URI.getScheme() compared with equalsIgnoreCase. Header names read with getHeader or HttpHeaders ignore case already.
- **Exception:** If this is intended, add `{"rule":"pmd/HttpValueCase","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-raw-http-value`](typescript-nitpicker.md#eslint-nitpicker-no-raw-http-value), [Python counterpart `http-value-case`](python-nitpicker.md#python-rules-http-value-case), [Go counterpart `go-rules/http-value-case`](go-nitpicker.md#go-rules-http-value-case)

<a id="pmd-httpwithouttimeout"></a>

### `pmd/HttpWithoutTimeout`

In main sources: an HTTP call with no deadline: `HttpRequest.newBuilder()`/`newBuilder(uri)` built without `.timeout(...)` in the chain or on the builder variable, also when the built request is kept in a variable or handed on (a copy made with `newBuilder(request, filter)` keeps its timeout); `HttpClient.newHttpClient()`, and an `HttpClient.newBuilder()` built without `connectTimeout`; `(HttpURLConnection) url.openConnection()` on any URL, and `openConnection()` or `openStream()` on a URL built in the same method from `new URL(...)` or `uri.toURL()` (a URL that arrives as a parameter or field is not followed), where the method never calls `setReadTimeout`; the no-argument Apache factories `HttpClients.createDefault()`, `createSystem()`, `createMinimal()` (classic 4.x and 5.x, and `HttpAsyncClients` 4.x and 5.x); an Apache `custom()` or `HttpClientBuilder.create()` built without `setDefaultRequestConfig`, `setDefaultSocketConfig`, `setConnectionManager` (a pool is trusted to carry a socket timeout) or `setIOReactorConfig`; JAX-RS `ClientBuilder.newClient()` (`jakarta` and `javax`) without a `property(...)` call on it, and `ClientBuilder.newBuilder()` built without `readTimeout`, `property` or `withConfig`. Not flagged: a request sent only with `sendAsync` whose answer is limited (`get(5, TimeUnit.SECONDS)`, `orTimeout`, `completeOnTimeout`, or `timeout` on the publisher made from it) or returned to the caller, also one step later (a result kept after `join()` or `get()` is not an answer and stays reported); a client kept in a local variable or a field that is not public when every request it sends has a timeout or a limited answer (the request is followed through local variables, private methods and helpers of the class, not into another class); a client that only opens a web socket with a `connectTimeout`; a request replaced by the result of a call that takes it; a builder or connection handed to another method or returned unbuilt, a JAX-RS client handed to another method (a helper that sets the timeout), a URL from `getResource`, `toUri()`/`toURI()` or a literal that does not start with `http`, an Apache client in a class that sets a per-request config (`setConfig`, `setRequestConfig`), and an Apache client passed to a Spring `HttpComponentsClientHttpRequestFactory` that gets `setReadTimeout`.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Allowed form:** Give the call a deadline: HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(10)) and HttpClient.newBuilder().connectTimeout(...) for java.net.http, setConnectTimeout and setReadTimeout on an HttpURLConnection, setDefaultRequestConfig(RequestConfig.custom().setResponseTimeout(...)) on the Apache client builder, connectTimeout and readTimeout on a JAX-RS ClientBuilder, or OkHttp, which sets timeouts by default. This HTTP call has no timeout, so a server that never answers hangs it for good.
- **Fix:** With `nitpicker --fix --rule pmd/HttpWithoutTimeout` in Java, none in Kotlin.
- **Exception:** If this is intended, add `{"rule":"pmd/HttpWithoutTimeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Python counterpart `http-without-timeout`](python-nitpicker.md#python-rules-http-without-timeout), [Go counterpart `go-rules/http-without-timeout`](go-nitpicker.md#go-rules-http-without-timeout), [Rust counterpart `no-http-client-without-timeout`](rust-nitpicker.md#rust-rules-no-http-client-without-timeout)

<a id="pmd-ignoredtimedwaitintest"></a>

### `pmd/IgnoredTimedWaitInTest`

In tests: `CountDownLatch.await(timeout, unit)`, `Lock.tryLock(timeout, unit)`, `Semaphore.tryAcquire(timeout, unit)` (also with a permit count), `BlockingQueue.offer(e, timeout, unit)`, `Process.waitFor(timeout, unit)` or `ExecutorService.awaitTermination(timeout, unit)` written as a statement, so its `boolean` result is dropped, when an assertion (`assert...`, `fail`, Mockito's `verify`, `verifyNoInteractions` or `verifyNoMoreInteractions`) follows in the same block or after the `try` the wait is in. Not flagged: a result that is asserted, tested, returned or stored; a wait whose latch, lock, queue or executor a later assertion reads (`assertEquals(0, latch.getCount())`, `assertTrue(pool.isTerminated())`), since that assertion fails by itself when the time ran out; `awaitTermination` with a `MAX_VALUE` timeout or in a cleanup method (`@AfterEach`, `close`, `tearDown` and the like); a call on the result of `verify(...)`, `when(...)`, `given(...)`, `should(...)` or `expect(...)`; a method that records EasyMock expectations.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This timed wait returns false when the time runs out, and the result is dropped, so the assertions after it run whether or not the work finished: the test fails later with a misleading message, or passes without having checked anything. Assert the result, as in assertTrue(latch.await(5, TimeUnit.SECONDS)), or test it and fail with a message that says what did not happen in time.
- **Exception:** If this is intended, add `{"rule":"pmd/IgnoredTimedWaitInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-immutablecollectionchanged"></a>

### `pmd/ImmutableCollectionChanged`

In main sources: a collection that comes from `Arrays.asList`, `List.of`, `Set.of`, `Map.of`, `Map.ofEntries`, `Collections.empty*`, `singleton*` or `unmodifiable*`, `Stream.toList()` or Guava `ImmutableList`, `ImmutableSet` or `ImmutableMap` (`of`, `copyOf`) and is then changed in the same class or method: a private field whose initializer and every assignment use those factories, or a local variable that is never reassigned, with `add`, `addAll`, `put`, `putAll`, `remove`, `clear`, `merge`, `computeIfAbsent` and the like. `UnsupportedOperationException` follows, often only on the path that starts from the default value. Build a mutable copy where the code changes it (`new ArrayList<>(List.of(...))`), or keep the factory and stop changing it. Allowed: a field or local that is also assigned something mutable, a field with an annotation (injected), a field that is not `private`, a class annotated `@Setter`, `@Data` or `@Builder` (Lombok, which may replace the field), `set`, `sort` and `replaceAll` on `Arrays.asList`, and `remove` or `clear` on `Collections.empty*`. A collection returned by a method and changed by its caller is not followed.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This collection comes from a fixed-size or immutable factory (Arrays.asList, List.of, Set.of, Map.of, Collections.empty\*, singleton\*, unmodifiable\*, Stream.toList(), ImmutableList and the like) and is never replaced by a mutable one, so changing it throws UnsupportedOperationException, often only on the path that starts from the default value. Build a mutable copy where the code changes it (`private final List<String> comments = new ArrayList<>(List.of("#"));`), or keep the factory and stop changing it. An exception fits only for a call that is meant to fail.
- **Exception:** If this is intended, add `{"rule":"pmd/ImmutableCollectionChanged","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-inconsistentfieldlocking"></a>

### `pmd/InconsistentFieldLocking`

A field written while a lock is held in one place and with no lock in another; see [Lock discipline](../../spec/checks.md#lock-discipline). A method the class calls somewhere while it holds a lock counts as locked, and so does a private method whose every call in the class holds the lock or comes from a method whose every call does.

- **Labels:** bug
- **Scope:** Main and test sources.
- **Allowed form:** This write of a field holds no lock, while another write of the same field in the class holds one: a thread that writes here races with the locked writer, so an update is lost or another thread sees a stale value. Hold the lock the locked write holds for every write of the field (synchronized on the same monitor, or lock() and unlock() of the same Lock), or make the field an atomic or concurrent type (AtomicLong, LongAdder, ConcurrentHashMap). Constructors, initializers, a single write of a volatile field, a write in a lambda, a method the class calls while it holds a lock, and a private method reached only through such calls are not reported.
- **Exception:** If this is intended, add `{"rule":"pmd/InconsistentFieldLocking","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-instanceofthencast"></a>

### `pmd/InstanceofThenCast`

Use pattern matching (x instanceof Circle c) or a switch over a sealed type instead of instanceof followed by a cast.

- **Labels:** simplification
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/InstanceofThenCast","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-intproductwidenedlate"></a>

### `pmd/IntProductWidenedLate`

In main sources: an `int` multiplication (or a left shift by 16 or more) whose operands are both `int`, in a chain of `int` `+`, `-` and `*` that is an operand of a `long` `+`, `-` or `*`, such as `System.currentTimeMillis() + timeToLive * 1000` or `(((hour * 60) + minute) * 60 + second) * PICOS_PER_SECOND`; the product wraps in 32 bits before it widens. One report per chain, at the outermost product. A `long` factor (`timeToLive * 1000L`, `(long) hour * 60`), `TimeUnit` conversion, `Math.multiplyExact`, a whole-expression assignment to `long` (Error Prone `IntLongMath`), compile-time constants (including `final int` locals set to a literal) and products with a `byte`, `short` or `char` factor pass. Products are also skipped when they contain a method call (the operand type must come from a literal, local, parameter or field), a `.length` factor, a loop variable of an enclosing `for`, or a literal factor of 16 or less next to a plain variable (`count * 4`).

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This int multiplication is computed in 32 bits and only then added to or multiplied with a long, so it overflows silently before the widening (timeToLive \* 1000 wraps once timeToLive passes about 2.1 million). Make a factor long first: System.currentTimeMillis() + timeToLive \* 1000L, (long) hour \* 60, or convert with TimeUnit.SECONDS.toMillis(timeToLive) or Math.multiplyExact. Constant products pass, and so do products with a byte, short or char factor, a small literal factor (16 or less) next to a plain variable, a loop variable factor, an array length factor and products that contain a method call. A shift by 16 or more is reported the same way: base + (steps \<\< 20).
- **Exception:** If this is intended, add `{"rule":"pmd/IntProductWidenedLate","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-invertedequalscheck"></a>

### `pmd/InvertedEqualsCheck`

In main sources: in an `equals(Object)` method, an `if` without `else` that returns `false` when a compared field is equal: the whole condition, or the last operand of an `.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This early out in equals(Object) returns false when the compared field is equal, while the other checks of the method return false when a field differs. The test is inverted: two equal objects compare as unequal and the method carries on for objects that differ, so equals is not even reflexive and sets and maps lose entries. Negate the comparison: if (!name.equals(that.name)) return false;.
- **Exception:** If this is intended, add `{"rule":"pmd/InvertedEqualsCheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-iocallinloop"></a>

### `pmd/IoCallInLoop`

In main sources: a call on a repository, DAO, JDBC connection, `EntityManager` or HTTP client inside a loop body or a stream callback, one query or request per item. Paging, polling and retry loops, file system calls, the batch forms called once per chunk, a call that passes a collection element, a factory call with no arguments (`create...`, `new...`, `build...`) on a field or variable that is not a JDBC `Connection`, a one-argument setter and client lifecycle calls (`poll`, `wakeup`, `ready`, `disconnect`, `unwrap`) are skipped, as is a factory or builder call on a JDK or library type that the engine's table of I/O calls covers (a static call such as `HttpClient.newBuilder()`, or `builder`, `newBuilder`, `mutate`; a known difference from PMD, which has no such table and goes by the type's name); the Spring Data rules own the writes and flushes they report. A call in a branch that always returns, throws or breaks out of every loop runs once and is left out (#5831).

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** Fetch all items at once (findAllById, where id in (...), one batched request) instead of calling a database, HTTP or repository API once per loop item. Change rows with one statement when they all get the same value (update ... where id in (...)); saveAll and deleteAll still send one statement per row, so rows that each get their own value need a JDBC batch. Paging, polling and retry loops are fine.
- **Exception:** If this is intended, add `{"rule":"pmd/IoCallInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpaentityclass"></a>

### `pmd/JpaEntityClass`

Make the entity a non-final class. Records and final classes cannot be JPA entities; use records for DTOs.

- **Labels:** bug, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Make the entity an open class that is not a data class: apply the all-open plugin for @Entity, @MappedSuperclass and @Embeddable (allOpen { annotation("jakarta.persistence.Entity") ... } next to kotlin("plugin.jpa")), or write open class. Hibernate cannot proxy a final class, so lazy loading stops working, and a data class compares and hashes every property; use data classes for DTOs.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaEntityClass","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpaenumstring"></a>

### `pmd/JpaEnumString`

Write @Enumerated(EnumType.STRING) on this enum field or element collection, and @MapKeyEnumerated(EnumType.STRING) on a map with enum keys. The default stores the ordinal, so adding or reordering constants silently corrupts stored rows.

- **Labels:** bug, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write @Enumerated(EnumType.STRING) on this enum property or element collection, and @MapKeyEnumerated(EnumType.STRING) on a map with enum keys. The default stores the ordinal, so adding or reordering constants silently corrupts stored rows.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaEnumString","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpaidentityhashcode"></a>

### `pmd/JpaIdentityHashCode`

Return getClass().hashCode() from the hashCode of an entity, or hash an immutable business key; with Lombok, write @EqualsAndHashCode(onlyExplicitlyIncluded = true) and mark that key with @EqualsAndHashCode.Include. A hash of the generated id or of every field changes when the entity is saved, and a hash set then loses it.

- **Labels:** bug, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Return javaClass.hashCode() from the hashCode of an entity, or hash an immutable business key, and do not make an entity with a generated id a data class. A hash of the generated id or of every property changes when the entity is saved, and a hash set then loses it.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaIdentityHashCode","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpalazyfetching"></a>

### `pmd/JpaLazyFetching`

Write fetch = FetchType.LAZY on every @ManyToOne and @OneToOne (they are eager by default) and never use EAGER; load what a query needs with join fetch.

- **Labels:** performance, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write fetch = FetchType.LAZY on every @ManyToOne and @OneToOne (they are eager by default) and never use EAGER; load what a query needs with join fetch.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaLazyFetching","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpamanytomanycascade"></a>

### `pmd/JpaManyToManyCascade`

Cascade only PERSIST and MERGE on @ManyToMany, never ALL or REMOVE: removing one parent deletes rows that other parents still share.

- **Labels:** bug, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Cascade only PERSIST and MERGE on @ManyToMany, never ALL or REMOVE: removing one parent deletes rows that other parents still share.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaManyToManyCascade","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpamanytomanyset"></a>

### `pmd/JpaManyToManySet`

Map @ManyToMany as a Set (or a List with @OrderColumn). A plain List makes Hibernate delete and re-insert every join row when one element is removed.

- **Labels:** performance, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Map @ManyToMany as a MutableSet (or a MutableList with @OrderColumn). A plain list makes Hibernate delete and re-insert every join row when one element is removed.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaManyToManySet","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpamultiplecollectionfetch"></a>

### `pmd/JpaMultipleCollectionFetch`

Load at most one collection per query with join fetch or an entity graph, and the others in their own query or with @BatchSize or @Fetch(FetchMode.SUBSELECT): two fetched collections return one row for every pair of their elements, and Hibernate throws MultipleBagFetchException for two lists.

- **Labels:** performance, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** See the guide: [TypeScript and JavaScript counterpart `nitpicker/no-multiple-collection-joins`](typescript-nitpicker.md#eslint-nitpicker-no-multiple-collection-joins).
- **Message in Kotlin:** Load at most one collection per query with join fetch or an entity graph, and the others in their own query or with @BatchSize or @Fetch(FetchMode.SUBSELECT): two fetched collections return one row for every pair of their elements, and Hibernate throws MultipleBagFetchException for two lists.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaMultipleCollectionFetch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-multiple-collection-joins`](typescript-nitpicker.md#eslint-nitpicker-no-multiple-collection-joins), [Python counterpart `multiple-collection-joins`](python-nitpicker.md#python-rules-multiple-collection-joins)

<a id="pmd-jpasequenceids"></a>

### `pmd/JpaSequenceIds`

Generate ids with GenerationType.SEQUENCE (or UUID). IDENTITY and TABLE ids disable JDBC insert batching.

- **Labels:** performance, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Generate ids with GenerationType.SEQUENCE (or UUID). IDENTITY and TABLE ids disable JDBC insert batching.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaSequenceIds","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-jpaunindexedforeignkey"></a>

### `pmd/JpaUnindexedForeignKey`

Add @Index(columnList = "\<join column>") to the entity's @Table(indexes = ...) for the join column of this @ManyToOne. Only MySQL indexes a foreign key by itself; on PostgreSQL, SQL Server and SQLite every join and delete through it scans the table.

- **Labels:** performance, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** See the guide: [TypeScript and JavaScript counterpart `nitpicker/no-unindexed-foreign-key`](typescript-nitpicker.md#eslint-nitpicker-no-unindexed-foreign-key).
- **Message in Kotlin:** Add Index(columnList = "\<join column>") to the entity's @Table(indexes = [...]) for the join column of this @ManyToOne. Only MySQL indexes a foreign key by itself; on PostgreSQL, SQL Server and SQLite every join and delete through it scans the table.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaUnindexedForeignKey","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-unindexed-foreign-key`](typescript-nitpicker.md#eslint-nitpicker-no-unindexed-foreign-key), [Python counterpart `unindexed-foreign-key`](python-nitpicker.md#python-rules-unindexed-foreign-key), [Go counterpart `go-rules/unindexed-foreign-key`](go-nitpicker.md#go-rules-unindexed-foreign-key)

<a id="pmd-jpaversion"></a>

### `pmd/JpaVersion`

Add a @Version field next to the @Id when this entity is updated after it is inserted, so concurrent updates fail instead of overwriting each other; mark it @Immutable instead when it is only inserted and read. On a @MappedSuperclass that most entities extend, @Version turns silent overwrites into OptimisticLockException errors for all of them, so decide it for the whole model rather than as a drop-in fix.

- **Labels:** bug, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** See the guide: [TypeScript and JavaScript counterpart `nitpicker/no-unversioned-orm-entity`](typescript-nitpicker.md#eslint-nitpicker-no-unversioned-orm-entity).
- **Message in Kotlin:** Add a @Version property next to the @Id, so concurrent updates fail instead of overwriting each other. Mark entities that are never updated with @Immutable.
- **Exception:** If this is intended, add `{"rule":"pmd/JpaVersion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-unversioned-orm-entity`](typescript-nitpicker.md#eslint-nitpicker-no-unversioned-orm-entity), [Python counterpart `unversioned-orm-entity`](python-nitpicker.md#python-rules-unversioned-orm-entity)

<a id="pmd-jvmheapwithoutgoal"></a>

### `pmd/JvmHeapWithoutGoal`

In main sources: a `ProcessBuilder`, `ProcessBuilder.command` or `Runtime.exec` command on `java` (or a path ending in `/bin/java`, also as a word of one command string) whose arguments, or the local list they are built in, set `-Xmx` or `-XX:MaxRAMPercentage` and none of `-XX:GCTimeRatio`, `-XX:SoftMaxHeapSize` or `-XX:MaxHeapFreeRatio`, and `JAVA_TOOL_OPTIONS` or `JDK_JAVA_OPTIONS` put into `environment()` with a ceiling and no goal, started in a loop, a stream step, an executor task, or a method of the class called (without another receiver) from one.

- **Labels:** reliability, performance
- **Scope:** Main sources only.
- **Allowed form:** This java command sets a heap ceiling (-Xmx or -XX:MaxRAMPercentage) and no heap goal, and it is started once per element, task or call of a loop. Each JVM grows to its ceiling and keeps that memory, so the JVMs together hold far more than their live data. Add -XX:GCTimeRatio=4 (or -XX:SoftMaxHeapSize, -XX:MaxHeapFreeRatio) next to the ceiling.
- **Exception:** If this is intended, add `{"rule":"pmd/JvmHeapWithoutGoal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/require-jvm-heap-goal`](typescript-nitpicker.md#eslint-nitpicker-require-jvm-heap-goal), [Python counterpart `jvm-heap-without-goal`](python-nitpicker.md#python-rules-jvm-heap-without-goal)

<a id="pmd-keywordregexoversource"></a>

### `pmd/KeywordRegexOverSource`

In main sources: a regex string holding a keyword of a programming language between word boundaries (`\\bcase\\b`, `\\bimport\\b`, `\\brequire\\(`), given to `Pattern.compile(...).matcher(x)` (also through a field or local) or to `x.matches`, `replaceAll`, `replaceFirst` or `split`, where `x` is a variable named `source`, `sourceText` or `sourceCode`, and the method calls no masking helper (a name with `strip`, `mask` or `blank` followed by `comment`, `string` or `literal`, `removeComments`, `tokenize`, `lex...`). Not reported: a `source` local initialised from a `strip...`, `mask...` or `blank...` call, and a `source` parameter of a private method whose calls in the same class all pass a `strip...`, `mask...`, `blank...`, `tokenize` or `lex...` call. Comments, strings and text blocks match the keyword as well.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This matches a keyword of a programming language (case, import, class, require) with a regular expression over raw source text. Comments, strings and text blocks match as well ("in this case" matches case), so a rewrite or a count driven by the match changes or counts text that is not code, and a scan that continues from the match runs into the next lines. Use a parser or a tokenizer, or blank out comments, strings and text blocks first (call a method such as stripComments or maskStrings in the same method). An exception fits a throwaway script where a false match is harmless.
- **Exception:** If this is intended, add `{"rule":"pmd/KeywordRegexOverSource","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-keyword-regex-over-source`](typescript-nitpicker.md#eslint-nitpicker-no-keyword-regex-over-source)

<a id="pmd-legacycalendarapi"></a>

### `pmd/LegacyCalendarApi`

In main sources: the overloads that read the default time zone: `Calendar.getInstance()` and `Calendar.getInstance(Locale)`, `new GregorianCalendar()` with no arguments, a `Locale` or date fields, and `new SimpleDateFormat(...)` unless the variable it is assigned to gets `setTimeZone(...)` in the same method or class. Passing a `TimeZone` is not flagged.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Scope:** Main sources only.
- **Allowed form:** Calendar.getInstance() and new GregorianCalendar() without a time zone, and new SimpleDateFormat(...) without setTimeZone, read the default time zone and are not thread-safe. Use java.time with an explicit zone: Instant, or ZonedDateTime.now(clock), and a DateTimeFormatter with withZone(zone).
- **Exception:** If this is intended, add `{"rule":"pmd/LegacyCalendarApi","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-linearlookupinloop"></a>

### `pmd/LinearLookupInLoop`

In main sources, a list searched again for every element of a loop or an iterating lambda: `xs.stream().filter(x -> key)`, whatever follows it, `anyMatch(x -> key)` or `noneMatch`, where the lambda only compares a getter or field of the item with `equals`, `Objects.equals` or `==` to a value that is not a constant, also several such tests joined by `&&`; `contains` or `xs::contains` on a list built before the loop with `toList()`, `collect(toList())` or `new ArrayList<>(other)`; and a loop in a loop whose body is only an `if` without `else` that makes such a test, or starts with one that ends in `continue`, also with counted positions. `xs` is a local, a parameter or a field, `map.values()` of a map, or the result of a getter or record component whose owner is declared outside the loop, never reassigned and not passed to a call; nothing changes it in the method (for a field, in the class outside its constructors). Not reported: a list written out (a `List.of`, an array initializer or `Kind.values()`, kept in a final field or a local), loops with a few fixed turns (`limit(3)`, a written-out list), a search after which the code leaves every loop around it (when PMD runs without the engine it reports these), a compared value that is a constant or moves on (`next()`), a test that compares only flags (`isX()`, `hasX()`), a list of which a loop sets the compared property on an item or that a method of its owner may move, and `contains` on a parameter or on a list, other than a `toList()` result, handed to another method in or before the loop.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** Every element of the enclosing loop or stream searches this list again, and the list does not change in between. Build a Map keyed by the compared value once, before the loop (collect(Collectors.toMap(Route::path, Function.identity()))), and use get or containsKey (Collectors.groupingBy when several items can match, a Set for contains). An exception fits only for a list that always stays a handful of items.
- **Fix:** With `nitpicker --fix --rule pmd/LinearLookupInLoop`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/LinearLookupInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-listusedasset"></a>

### `pmd/ListUsedAsSet`

In main sources: a local `List` made with `new ArrayList<>(...)` or `new LinkedList<>(...)` that gets a one-argument `add` and is tested with `contains` inside a loop, or a lambda passed to `forEach`, `map`, `filter` and similar on a stream, `Iterable` or `Map`, that starts after the declaration. Recursive methods and other lambdas are not read. A list also used by position (`get`, `set`, `indexOf`, `subList`, `sort`, `add(index, x)`, `remove(int)`, the `First`/`Last` methods) is left alone. A `HashSet` (or `LinkedHashSet` for insertion order) answers `contains` without a scan, and its `add` returns false for an item already there.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This local list gets add and is searched with contains inside a loop or stream step, so every search scans the whole list. Keep it in a Set (new HashSet\<>(), or LinkedHashSet to keep insertion order): add returns false when the item is already there. An exception fits only for a list that always stays a handful of items.
- **Fix:** With `nitpicker --fix --rule pmd/ListUsedAsSet`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/ListUsedAsSet","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-livescheduledjobintest"></a>

### `pmd/LiveScheduledJobInTest`

In tests: in a concrete class that starts the whole application with `@SpringBootTest` (itself, through a base class or through an own annotation), a call by hand of a `@Scheduled` method of an `@Autowired` field, while the timer of the same context surely runs that method too: it first fires within ten seconds and then at least every minute, by every value the `application*` files and the test give. The job must take rows out of those it asks a store for: it deletes or marks them, or writes a column its query names. The test must also need the timer not to have done so, in one of three forms of AssertJ or JUnit: the call returns a count above zero or a list with something in it; a row read from the same store before the call is still in an untaken state (such as `PENDING`), with only reads up to the call; or the next assertion after the call reads a finished state (such as `SENT`) from a store, and the job passes over rows that another run holds (`SKIP LOCKED`, `compareAndSet`, `tryLock()`, `@SchedulerLock`, a committed `PROCESSING` state). Each job method is reported once for a test class. Not flagged: a job, a scheduler or `@EnableScheduling` that a profile, a condition, `@Lazy`, `@Scope` or a setting may switch off, an interval or setting that is not known or that a build file, `bootstrap.yml` or another module also names, a context with chosen classes (`classes=`, `@ContextConfiguration`, a `@Configuration` in the test) or a scheduler of its own in the test sources, mocked stores, a test in a transaction, a test method that waits itself or in a helper (`await`, `sleep`, ..), a job that runs in a helper method, a loop or a lambda (other than the lambda of an assertion), and assertions of any other form.

- **Labels:** bug, tests, async
- **Scope:** Test sources only: `@SpringBootTest` classes, read against the main sources and the `application*` files.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Keep the timers off in tests: put @EnableScheduling behind a property that the test settings set to false, or give the job a long interval and initial delay there. The test runs a @Scheduled job by hand while the timer of the same context runs it too: the timer can take the rows first, or hold them while this run passes them over, so the test fails by timing.
- **Exception:** If this is intended, add `{"rule":"pmd/LiveScheduledJobInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-localexecutornevershutdown"></a>

### `pmd/LocalExecutorNeverShutDown`

In main sources: a local variable initialised with `Executors.newFixedThreadPool(...)`, in a method that is not `main`, a `@Bean` method or a `@PostConstruct` method, when the method never calls `shutdown`, `shutdownNow`, `close` or `awaitTermination` on it, never lists it as a try-with-resources resource (`try (pool)`), never returns it (the variable itself), never assigns it to a field or variable (including `ExecutorService other = pool;`) and never passes it directly as an argument or as a method reference receiver to another method or constructor. Passing it as the executor of `supplyAsync`, `runAsync` or another `*Async` method does not count as handing it over, and neither does using it inside an argument (`running.put(id, pool.submit(job))`, `jobs.forEach(job -> pool.submit(job))`). Left out: other factories (cached pools time out idle threads, work-stealing threads are daemon threads, virtual-thread executors keep no threads, a single-thread executor shuts itself down when unreachable), try-with-resources, pools stored in fields, and scheduled executors. The worker threads of a fixed pool are not daemon threads and never time out, so each call leaks a pool of threads. Share one pool (a field or an injected bean) or shut it down: `try (ExecutorService pool = ...)` on Java 19 and later, or `shutdown()` in `finally`.

- **Labels:** bug, reliability, async
- **Scope:** Main sources only.
- **Allowed form:** This fixed thread pool is created in a local variable, and the method never shuts it down, returns it, stores it or hands it to another method. The worker threads of a fixed pool are not daemon threads and never time out, so they stay alive after the method returns and every call leaks a pool of threads until the process runs out of them. Create the pool once and share it (a field, or an injected bean that Spring shuts down), or shut it down here: try-with-resources on Java 19 and later (the pool is an AutoCloseable there), or pool.shutdown() in a finally block. An exception fits a pool that a callback shuts down later, which this rule cannot see.
- **Exception:** If this is intended, add `{"rule":"pmd/LocalExecutorNeverShutDown","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-lockinfinally"></a>

### `pmd/LockInFinally`

In main sources: a statement `lock.lock()`, `lockInterruptibly()` or `tryLock()` directly in a `finally` block, on a `java.util.concurrent.locks.Lock` (or a `readLock()`/`writeLock()` call), when the same method called one of those on that receiver earlier and never calls `unlock()` on that receiver anywhere. A `lock()` before the `try` is the normal pairing and is not read; only a `lock()` in the `finally` is reported, and only when the method never unlocks that receiver. `unlock()` was meant: the thread takes the lock a second time and keeps it, so a `ReentrantLock` stays held and every other thread that needs it blocks for good. Write `finally { lock.unlock(); }`. Allowed: `unlock()` in the `finally`, a `lock()` before the `try`, a `finally` that unlocks one lock and then locks a different one, and a method that also unlocks that lock anywhere (a downgrade from a write lock to a read lock, a wait that gives the lock up and re-acquires, or a nested `try` whose outer `finally` unlocks it, which is not read).

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** A finally block locks a lock that the method took before (or inside) the try and never releases it. lock(), lockInterruptibly() and tryLock() here take the lock a second time, so a ReentrantLock stays held after the method returns and every other thread that needs it blocks for good, far from the typo. Release it with lock.unlock() in the finally block. An exception fits a method that also unlocks the same lock elsewhere, such as a lock downgrade or a wait that gives the lock up and takes it back; the rule does not read those.
- **Exception:** If this is intended, add `{"rule":"pmd/LockInFinally","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-lockorderinversion"></a>

### `pmd/LockOrderInversion`

Two locks of one class taken in opposite orders (`synchronized`, `lock()` up to `unlock()`), so two threads can each hold one and wait for the other; see [Lock discipline](../../spec/checks.md#lock-discipline).

- **Labels:** bug
- **Scope:** Main and test sources.
- **Allowed form:** This nesting takes two locks of the class in the opposite order to another nesting of the class: two threads that run both can each hold one lock and wait forever for the other, a deadlock that no test reliably shows. Take nested locks in one order everywhere in the class (if any path takes a and then b, no path takes b and then a), or guard the state with one lock. Only locks held in fields of the class, this, Type.class and Type.FIELD are compared; a lock passed in, held in a local or taken in a called method is not followed.
- **Exception:** If this is intended, add `{"rule":"pmd/LockOrderInversion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-logandrethrow"></a>

### `pmd/LogAndRethrow`

In main sources: a `catch` block with a log call at warn level or above on SLF4J, Log4j 2, `java.util.logging`, `System.Logger`, JBoss Logging or Quarkus `Log` (`warn`, `error`, `fatal`, `warning`, `severe`, the `f` and `v` forms, and `log` with a `WARN`, `WARNING`, `ERROR`, `FATAL` or `SEVERE` level) that names the caught exception (the variable, `e.getMessage()` or a string joined from it), followed later in the same block by a `throw` of that exception or of a new exception that takes it as an argument (`throw e`, `throw new OrderException("...", e)`). Reported on the log call: one failure is reported twice, here and where it is finally handled, and the log shows an error even when a caller handles it on purpose. Not reported: a debug, trace or info log, a log that does not name the exception, a throw without the cause, a handler that logs and returns or answers without throwing, and a log or a throw under an `if`, a loop or a `try` of its own or in a lambda. Test sources are not checked. Fix: throw with the cause and let the handler that deals with it log it once, or log it here and handle it (a fallback or an error response) without throwing; a debug or trace log is fine. Limits: the fluent form `log.atError().setCause(e)` and a throw made by a helper (`throw wrap(e)`) are not recognised. Counterparts: `kotlin-source/LogAndRethrow`, TypeScript `nitpicker/no-log-and-rethrow`, Python `log-and-rethrow`.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** This catch logs the failure and then throws it, so one failure is reported twice: here and again where it is finally handled, and the log shows an error even when a caller handles it on purpose. Log it once: throw with the cause and let the handler that deals with it log it, or log it here and handle it (a fallback or an error response) without throwing. A debug or trace log is fine.
- **Exception:** If this is intended, add `{"rule":"pmd/LogAndRethrow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-logexceptionfirst"></a>

### `pmd/LogExceptionFirst`

A JBoss Logging or Quarkus `Log` call of `tracef` to `fatalf`, `tracev` to `fatalv`, `logf` or `logv` with a `Throwable` among the arguments after the format: it fills a placeholder or is dropped, and the stack trace is not logged.

- **Labels:** reliability
- **Scope:** Main and test sources.
- **Allowed form:** Pass the exception first (log.errorf(e, "Cannot read %s", path)), or e.getMessage() when only the text is wanted. After the format, JBoss Logging never logs its stack trace.
- **Exception:** If this is intended, add `{"rule":"pmd/LogExceptionFirst","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-logformatarguments"></a>

### `pmd/LogFormatArguments`

A formatting log call whose format and arguments do not match, on JBoss Logging (`Logger`, `BasicLogger`, Quarkus `Log`): `tracef` to `fatalf` and `logf` (printf syntax), `tracev` to `fatalv` and `logv` (MessageFormat); on `java.util.logging`: `log(Level, String, Object)`, `log(Level, String, Object[])` and `logp` with a parameter (MessageFormat); on Log4j 2: `printf` and the level methods of a logger from `LogManager.getFormatterLogger` (printf). Flagged: a placeholder count other than the argument count (`%2$s` is argument 2, `%<s`, `%%` and `%n` take none, `{0,number,#}` is argument 0, and text that an apostrophe quotes in a MessageFormat string is not a placeholder), a placeholder of the other syntax or with spaces (`{ 0 }`), an invalid `%` sequence (`'%'`, `%q`), `%d`, `%o`, `%x` or `%X` given a `String`, `char`, boolean or decimal, `%e`, `%f`, `%g` or `%a` given a `String`, `char`, boolean or integer, and a format joined with `+` from a value that is not a constant. A Log4j 2 exception after the last argument, an array variable passed as the arguments and a format that is not a literal or a constant of the same file are not flagged. SLF4J and plain Log4j 2 `{}` messages are left to `InvalidLogMessageFormat`, its counts on a formatter logger's level methods too, and a joined `info`, `warn`, `error` or `log` message on `java.util.logging` or Log4j 2 to `LogStringConcatenation`.

- **Labels:** bug
- **Scope:** Main and test sources.
- **Allowed form:** Pass one argument per placeholder, in the method's own syntax: %s for printf methods (JBoss Logging infof, Log4j 2 printf and formatter loggers), {0} for MessageFormat methods (JBoss Logging infov, java.util.logging log), with '' for an apostrophe there. Keep the format a constant. Otherwise values are dropped or the call throws.
- **Exception:** If this is intended, add `{"rule":"pmd/LogFormatArguments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-loggerforotherclass"></a>

### `pmd/LoggerForOtherClass`

In main sources: a field initializer `LoggerFactory.getLogger(Foo.class)`, `LogManager.getLogger(Foo.class)`, `LogFactory.getLog(Foo.class)`, `Logger.getLogger(Foo.class.getName())`, `Logger.get(Foo.class)`, `System.getLogger(Foo.class.getName())` or the like where `Foo` is not the declaring class but has a similar name: the camel-case words of both names end in the same word (`ServerOnResponseProcessor` and `ServerOnRequestProcessor`), or start with the same two words and have the same number of words. Not reported: the declaring class, an enclosing, nested or sibling type in the same file, a class it extends or implements, a class whose name contains the declaring class name or the other way round (`Foo` and `FooBase`), and a logger for a class with an unrelated name, which is often a shared category on purpose. The log lines then carry the wrong category, so level settings for the class do not apply and searches for its logs miss them. Use the declaring class literal, `MethodHandles.lookup().lookupClass()` or `getClass()` for an instance logger. Allowed: a logger name string that is not a class name, and a facade that logs as its public type on purpose. `ProperLogger` only checks the commons-logging `Log` type, so SLF4J, Log4j 2, `java.util.logging`, JBoss Logging and Airlift loggers are covered here.

- **Labels:** bug, maintainability
- **Scope:** Main sources only.
- **Allowed form:** This logger is created for a class with a similar name (same last word, or same first two words and the same number of words) other than the one that declares it, usually a copy-paste slip, so its log lines carry the wrong category: the level settings of this class do not apply and searches for its logs miss them. Use the enclosing class literal (private static final Logger LOG = LoggerFactory.getLogger(Orders.class)), MethodHandles.lookup().lookupClass(), or getClass() for an instance logger. An exception fits when a facade class deliberately logs as its public type.
- **Exception:** If this is intended, add `{"rule":"pmd/LoggerForOtherClass","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-logplaceholderslip"></a>

### `pmd/LogPlaceholderSlip`

In main sources: a level call (`trace` to `fatal`, `log`) on an SLF4J, Logback or Log4j 2 `Logger` (or, when its type is not resolved, a field named `log` or `logger` in a file that imports SLF4J or Log4j 2 and not `java.util.logging`), with an optional marker or level first and a string literal message, whose literal has as many `{}` as the arguments after it with a `Throwable` last (`log.warn("Failed for {} due to {}", id, e)`), or has `%s`, `%d`, `%.2f` or `{0}` and no `{}` while an argument follows (`log.debug("Looking up named query %s", name)`). In the first form the exception is formatted with `toString()` and its stack trace is lost; in the second the text is printed as it stands and the argument is dropped. Leave no placeholder for the exception (`log.warn("Failed for {}", id, e)`), and write `{}` for each value. Allowed: a literal with fewer placeholders than arguments, `e.getMessage()` as the value, `String.format` outside the logger, an escaped `\\{}`, a logger from `LogManager.getFormatterLogger` (printf syntax is right there, see `LogFormatArguments`), `java.util.logging`, an array passed as the arguments, and a message that is not a literal. Counts that differ without an exception stay with `InvalidLogMessageFormat`.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This SLF4J or Log4j 2 message loses an argument. With one curly-brace placeholder for every argument and the exception last, the exception is printed with toString() and its stack trace is never logged; and %s, %d or a numbered placeholder in a logger that reads curly braces is printed as it stands while its argument is dropped. Write one curly-brace pair for each value except the exception, which goes last with no pair of its own (log.warn("Failed for", id, e) plus the pair after for), and use the pair instead of %s or %d. An exception fits when only the exception text is wanted in the message: pass e.getMessage().
- **Exception:** If this is intended, add `{"rule":"pmd/LogPlaceholderSlip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-logstringconcatenation"></a>

### `pmd/LogStringConcatenation`

Pass values as placeholders (LOG.info("user {}", user); {0} in System.Logger and java.util.logging), not a message built with + or String.format.

- **Labels:** performance
- **Scope:** Main and test sources.
- **Allowed form:** See the guide: [TypeScript and JavaScript counterpart `nitpicker/no-interpolated-log-message`](typescript-nitpicker.md#eslint-nitpicker-no-interpolated-log-message).
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"pmd/LogStringConcatenation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-interpolated-log-message`](typescript-nitpicker.md#eslint-nitpicker-no-interpolated-log-message)

<a id="pmd-loopinvariantcopy"></a>

### `pmd/LoopInvariantCopy`

In main sources (broad rule): inside a loop body or an iterating lambda, a full copy of a collection, map or array that the loop does not change and that is declared outside it (`new ArrayList<>(shared)`, `new HashMap<>(shared)` and the other JDK collections, `List.copyOf`, `Set.copyOf`, `Map.copyOf`, `shared.clone()`, `Arrays.copyOf(shared, shared.length)`), stored straight away: passed to `add`, `put` or a constructor, assigned to a field or array slot, or returned from a `map` callback. Memory grows with the number of passes times the size of the value. A copy on the way out of a loop is made at most once and is left alone: in a `return`, or before the `break` of a loop that no other loop or callback repeats, outside a `try` with a `catch`. A source passed to another call in the loop, a field source in a loop that calls methods of its own class, loops over `List.of(...)`, an array literal or a literal bound, and sources declared as small literals, are left alone.

- **Labels:** performance
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Scope:** Main sources only.
- **Allowed form:** This stores a new full copy of a collection or array on every pass of this loop or callback, although the copied value does not change in it, so memory grows with the number of passes times its size. Share one read-only value (List.copyOf made once before the loop, an unmodifiable view) or copy once before the loop. The cost only matters when both the loop and the copied value can be large.
- **Exception:** If this is intended, add `{"rule":"pmd/LoopInvariantCopy","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-loop-invariant-copy`](typescript-nitpicker.md#eslint-nitpicker-no-loop-invariant-copy)

<a id="pmd-loopupdateawayfromexit"></a>

### `pmd/LoopUpdateAwayFromExit`

In main sources: a `for` loop whose condition is a single comparison of the index with `<`, `<=`, `>` or `>=` (the index on either side, so `n > i` reads as `i < n`) while the update runs the other way. A decrement is `i--`, `--i`, `i -= literal` or `i += -literal`; an increment is `i++`, `++i`, `i += literal` or `i -= -literal`. The index may sit among several updates (`i++, j--`). Examples: `for (int i = list.size() - 1; i >= 0; i++)`, `for (int i = 0; i < n; i--)`, `i <= 0; i--`. The condition keeps holding, so the loop never reaches its exit and fails with an `IndexOutOfBoundsException` on the second pass or runs until the index overflows. Count toward the bound (`i >= 0; i--`, `i < n; i++`). `spotbugs/QF_QUESTIONABLE_FOR_LOOP` reads an update of a different variable, so this is the gap. Allowed: a loop with a `break`, `return` or `throw` anywhere in its body, a body that assigns the index, a `byte`, `short` or `char` index (wraparound on purpose), a condition joined with `&&` or `||`, and a non-literal step.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This for loop moves its index away from its own exit condition: the condition keeps holding while the update runs the other way (i >= 0 with i++, i \< n with i--, i \<= 0 with i--), so the loop never ends and fails with an IndexOutOfBoundsException or runs until the index overflows. Count in the direction the condition tests: for (int i = list.size() - 1; i >= 0; i--) and for (int i = 0; i \< n; i++). Right code is not reported: a loop that leaves through break, return or throw on another condition, a loop that assigns the index in its body, and a byte, short or char index that wraps on purpose.
- **Exception:** If this is intended, add `{"rule":"pmd/LoopUpdateAwayFromExit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-loopvariableunused"></a>

### `pmd/LoopVariableUnused`

In main sources: an enhanced `for` over a local, parameter or field whose variable is never used in the body while the body reads the fixed element `xs[0]` (any constant index) or `xs.get(0)` of the iterated list, and an index loop `for (int i = 0; i < xs.size(); i++)` (or `i < xs.length`) whose body reads `xs.get(c)` or `xs[c]` with a constant and never uses `i`. Every iteration then does the same thing. Use the loop variable. Variables named `ignored`, `ignore`, `unused`, `dummy` or starting with `_` and loops that use the variable pass, and so do a loop whose body ends with an unconditional `break` or `return` (take the first element) and a read inside an `if` or a conditional expression of the body. Passing the whole collection where an element is expected is not read.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This loop never uses its loop variable, but its body reads a fixed element of the iterated collection (xs.get(0), xs[0]), so every iteration reads the same element. Use the variable instead: for (String name : names) context.getBean(name, type), delegates.get(i).handle(ctx). If the loop only repeats work, name the variable ignored (for (Item ignored : items)) or use a plain counter.
- **Exception:** If this is intended, add `{"rule":"pmd/LoopVariableUnused","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-mapvaluecasttonumber"></a>

### `pmd/MapValueCastToNumber`

In main sources: a cast to `Integer`, `Long`, `Short`, `Byte`, `Double`, `Float`, `BigDecimal`, `BigInteger`, a primitive numeric type or a `java.time` type whose operand is `get` or `getOrDefault` on a `Properties`, on `queryForMap(...)`, or on a `Map<String, Object>` / `Map<String, ?>` local that is assigned from `queryForMap`, a YAML or JSON read (`load`, `loadAs`, `readValue`, `convertValue`, `fromJson`) or taken from a `queryForList` result in a `for` loop. The runtime type depends on the driver or parser, so the cast throws `ClassCastException` elsewhere. `((Number) v).intValue()`, `Integer.parseInt(String.valueOf(v))`, typed accessors, cast to `String`, `Map<String, Integer>`, and maps from a method parameter, a `new` expression or `Map.of` pass. A map or `Properties` variable that the class fills (`put`, `putAll`, `setProperty` on the same name) and a `get` guarded by an `instanceof` test of the cast type on the same `get` expression (in an enclosing `if` or `?:`) pass too.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** A value read from a Map\<String, Object> or a Properties is cast straight to a number or java.time type. The runtime type depends on the source (a JDBC driver returns Long or BigDecimal for an integer column, YAML and JSON give Integer, Long, Double or String), so the cast works in one setup and throws ClassCastException in another. Convert instead: ((Number) row.get("count")).intValue(), Integer.parseInt(String.valueOf(value)), a typed accessor (rs.getObject(column, LocalDate.class)) or a typed binding (@ConfigurationProperties, a record mapper). Maps that come from a method parameter or that this class fills itself (put, putAll, setProperty) are not reported, and neither is a get that an instanceof test of the cast type on the same get expression guards.
- **Exception:** If this is intended, add `{"rule":"pmd/MapValueCastToNumber","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-messageafterassertion"></a>

### `pmd/MessageAfterAssertion`

This AssertJ description or failure message comes after the assertion, so it never applies. Set it before the assertion: assertThat(x).as("...").isTrue() or assertThat(x).withFailMessage("...").isTrue().

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/MessageAfterAssertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-mixedtimeunits"></a>

### `pmd/MixedTimeUnits`

In main sources: time values in two different units that meet without a conversion: a `+`, `-` or comparison of seconds with milliseconds (or nanoseconds, microseconds, minutes), a variable or field named in one unit that gets a value of another, and an argument of one unit where the call takes another (`Thread.sleep`, `Duration.ofMillis`, `plusSeconds`, `Instant.ofEpochMilli`, a `TimeUnit.X` call or the `TimeUnit`/`ChronoUnit` argument after it, a method of the same class whose parameter names another unit). Units come from the API (`System.currentTimeMillis()`, `nanoTime()`, `toEpochMilli()`, `getEpochSecond()`, `Date.getTime()`, `toMillis()`, `toSeconds()`) and from name suffixes (`Millis`, `Ms`, `Seconds`, `Secs`, `Nanos`, `Micros`, `Minutes`); `* 1000`, `/ 1000` and `TimeUnit` conversions change the unit, and a local variable takes the unit of its initializer.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** Time values in two different units meet here without a conversion: seconds with milliseconds, nanoseconds or minutes, in a +, -, comparison, assignment or argument, so the result is off by a factor such as 1000. Convert once where the value enters (TimeUnit.SECONDS.toMillis(seconds), Duration.ofSeconds(seconds).toMillis() or seconds \* 1000) and name the result with its unit; if a name gives the wrong unit, rename it to the real one.
- **Exception:** If this is intended, add `{"rule":"pmd/MixedTimeUnits","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-mkdirsresultasfailure"></a>

### `pmd/MkdirsResultAsFailure`

In main sources: the `boolean` result of `java.io.File.mkdirs()` or `mkdir()` treated as success or failure: `if (!dir.mkdirs())` or `if (dir.mkdirs() == false)` whose body throws or returns `false` (braced or not), and `mkdirs()` or `mkdir()` passed to `Assert.isTrue`, `Assert.state`, `Preconditions.checkState`, `checkArgument` or `assertTrue`. `mkdirs()` returns `false` when the directory already exists, also when another thread or process created it a moment ago, so this fails under concurrent writers. Use `Files.createDirectories(dir.toPath())`, or `if (!dir.mkdirs() && !dir.isDirectory())`. Not reported: a condition that also calls `exists()`, `isDirectory()` or `isFile()`, a body that checks `isDirectory()` or `exists()` again before it throws, a directory tested with `exists()` or `isDirectory()` by an enclosing `if` or an earlier statement of the same block, a directory deleted just before, a directory named from a random, UUID, `IdUtils` or time value or from a temp file, and a result that is not acted on.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** File.mkdirs() and File.mkdir() return false when the directory already exists, also when another thread or process created it a moment ago, so treating false as a failure throws under concurrent writers. Use Files.createDirectories(dir.toPath()), which does not fail for an existing directory, or if (!dir.mkdirs() && !dir.isDirectory()) throw new IOException(...). An exception fits when the directory was just deleted or has a fresh random name.
- **Exception:** If this is intended, add `{"rule":"pmd/MkdirsResultAsFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-mockedsubjectintest"></a>

### `pmd/MockedSubjectInTest`

In tests: a mock of the class under test (`mock(OrderService.class)`, `mock()` assigned to it, `@Mock`, `@MockitoBean` or `@MockBean` on it), or a spy of it whose own methods the test stubs (`spy(...)`, `@Spy`, `@MockitoSpyBean`, or `@SpyBean`, with `when(spy.m())`, `given(spy.m())`, `doReturn(...).when(spy)`, `lenient()` or `willReturn(...).given(spy)`). The class under test is the type of an `@InjectMocks` field, or else the test class name without `Test`, `Tests`, `IT` or `Spec`. A spy that is only verified, a local spy stubbed only under the same name in another method, and a `CALLS_REAL_METHODS` mock (the way to test an abstract class) are not flagged.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This test mocks the class it tests, so it checks the mock instead of the code: a mock of it, or a spy whose own methods are stubbed. Test the real object: pass fakes or mocks of its collaborators in through the constructor, and test a helper through the public method that calls it.
- **Exception:** If this is intended, add `{"rule":"pmd/MockedSubjectInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-mockedvaluetype"></a>

### `pmd/MockedValueType`

Do not mock or spy a value type (String, number, date, Optional, record or a concrete collection). Construct a real instance. Mocking an interface such as List or Map is fine.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/MockedValueType","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-movingimageintest"></a>

### `pmd/MovingImageInTest`

In tests: a published image (an official one such as `postgres`, or a well known vendor one such as `confluentinc/cp-kafka`) with no fixed version, given to a container of a Testcontainers library (`new ...Container(image)`, or `super(image)` in a subclass): a name with no tag or ending in `:latest`, or `withTag("latest")` on such an image. The name is a literal, `DockerImageName.parse(...)` or `new DockerImageName(...)` of one, or a local variable or `final` field of the file holding one, when the file declares that name once and never assigns it. Not flagged: any other tag, a digest, any other image name, since the project may build it itself, a name built at run time or read from a property, a constant of another file, and a name given to `asCompatibleSubstituteFor`.

- **Labels:** tests, reliability
- **Scope:** Test sources only.
- **Allowed form:** This test starts a container image with no fixed version: the name has no tag or ends in :latest, so the registry decides which version runs, and the same commit starts passing or failing when a new one is published. Name the version you test against, such as postgres:17.2, or pin the digest.
- **Exception:** If this is intended, add `{"rule":"pmd/MovingImageInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-mutablestaticcollection"></a>

### `pmd/MutableStaticCollection`

Do not mutate a static collection or expose a mutable one. Build it once as an immutable List.of, Map.of or Map.copyOf, or keep the state in an instance.

- **Labels:** bug
- **Scope:** Main and test sources.
- **Exception:** If this is intended, add `{"rule":"pmd/MutableStaticCollection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-mutationignoremarker"></a>

### `pmd/MutationIgnoreMarker`

Remove the annotation and kill the mutants with a test: PIT does not mutate code annotated @DoNotMutate or @CoverageIgnore.

- **Labels:** tests
- **Scope:** Main and test sources.
- **Fix:** With `nitpicker --fix --rule pmd/MutationIgnoreMarker`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/MutationIgnoreMarker","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-negatedoperands"></a>

### `pmd/NegatedOperands`

Negate once: !a && !b is !(a || b), and !a || !b is !(a && b).

- **Labels:** simplification
- **Scope:** Main and test sources.
- **Exception:** If this is intended, add `{"rule":"pmd/NegatedOperands","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-negativewaitintest"></a>

### `pmd/NegativeWaitInTest`

In tests: Mockito's `after(ms)` with `never()`, `times(0)`, `atMost(n)` or `atMostOnce()`, and Awaitility's `during(...)`, which prove that nothing happens by waiting out a delay.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** Do not prove that something does not happen by waiting out a delay: after(ms).never() and during(...) pass only after the full wait, so the test is slow and depends on the timing. Give the code a Clock or a scheduler the test controls, move it past the delay and assert at once.
- **Exception:** If this is intended, add `{"rule":"pmd/NegativeWaitInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-nestedconstraintsnotcascaded"></a>

### `pmd/NestedConstraintsNotCascaded`

In main sources, read across the run: a field or record component of a type that is validated (a `@Validated` method parameter, a `@Valid` one bound from the request or in a controller, JAX-RS resource or `@Validated` class, a `@Validated` properties class, or a field reached from one through `@Valid`) that holds a class of the build with constraints, itself or in a list, set, collection, iterable, map, array or `Optional`, with no `@Valid`. Not reported: entities and JPA relations; fields marked `@JsonIgnore`, `@JsonProperty(access = READ_ONLY)`, `@JsonIgnoreProperties` with names, `@JsonIncludeProperties`, `@JsonIdentityReference`, `@JsonBackReference`, `@Transient` or `@Null`; a nested type that is validated on its own, has an `id` beside other constraints (a reference to a stored object) or has a constraint with groups; `@Validated(Group.class)` parameters; a getter with `@Valid` above or below the class; `transient` fields and setters left out; fields whose getter is called in a file that validates by hand; one value beside a `@Valid` list of the same class; a name two sources declare; and types named in a file that calls `.validate(`, `.validateProperty(` or `.validateValue(` or declares a `ConstraintValidator`.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Add @Valid to the field, or to the element type of the list. Validation goes into a nested object only where @Valid is written, so its constraints are never checked.
- **Exception:** If this is intended, add `{"rule":"pmd/NestedConstraintsNotCascaded","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-nestedquantifierregex"></a>

### `pmd/NestedQuantifierRegex`

This regex can backtrack exponentially: a repeated group repeats an item that is itself repeated, as in (a+)+ or (a|aa)+. Remove the inner or the outer quantifier.

- **Labels:** performance, security
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/NestedQuantifierRegex","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-nestedternary"></a>

### `pmd/NestedTernary`

In main sources, report-only: a conditional expression that is the condition or a branch of another one, also through parentheses and casts, reported once at the outermost. An inner one that is an argument of a call, part of an arithmetic or string expression, or inside a lambda or an anonymous class is a value of its own.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** Do not nest ternaries. Use early returns, a switch expression, or one variable per branch.
- **Exception:** If this is intended, add `{"rule":"pmd/NestedTernary","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-networkintest"></a>

### `pmd/NetworkInTest`

In unit tests: an absolute `http`, `https`, `ws` or `wss` URL to a host other than `localhost`, `127.x`, `[::1]`, `0.0.0.0` or `host.docker.internal`, written in the test file (inline, or in a constant or local of the same file), that reaches a client: `URL.openConnection`, `openStream` or `getContent`, `RestTemplate` and `TestRestTemplate` request methods, `Jsoup.connect`, `RestClient.create`, `WebClient.create`, a `baseUrl` or `uri` of their builders or of Retrofit, and `RestTemplateBuilder.rootUri`; `HttpRequest.newBuilder(uri)` or `.uri(uri)`, OkHttp `Request.Builder.url` and Apache `HttpGet`/`HttpPost`/... when the file also builds the real client (`HttpClient.newHttpClient()`, `new OkHttpClient()`, `HttpClients.create...`); and `new Socket(host, port)` with such a host.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This unit test calls a real remote host, so it fails without the network and depends on that service. Give the subject a fake client, or point it at a local stub: MockWebServer, WireMock or MockRestServiceServer on localhost. A test that needs the real service is an integration test: an IT class, an integration source set or @SpringBootTest.
- **Exception:** If this is intended, add `{"rule":"pmd/NetworkInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-newlineonlylinesplit"></a>

### `pmd/NewlineOnlyLineSplit`

In main sources: `split("\n")`, `indexOf("\n")` or `lastIndexOf("\n")` on text read from a file (`Files.readString`, `FileUtils.readFileToString`, `new String(Files.readAllBytes(..))`, `IOUtils.toString`, optionally trimmed, directly or through a local that is never reassigned). A CRLF file keeps a carriage return on every line. A method with a `"\r"` or `"\R"` literal is skipped.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This splits text read from a file on "\n" only, so every line of a CRLF file keeps a trailing carriage return, comparisons and regular expressions are off, and text that uses a lone carriage return is not split at all. Split on every line terminator with split("\\R") or lines(), or read it line by line with a BufferedReader. Text the program generated itself is fine.
- **Exception:** If this is intended, add `{"rule":"pmd/NewlineOnlyLineSplit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-newline-only-line-split`](typescript-nitpicker.md#eslint-nitpicker-no-newline-only-line-split), [Go counterpart `go-rules/newline-only-line-split`](go-nitpicker.md#go-rules-newline-only-line-split)

<a id="pmd-nullablelibraryresult"></a>

### `pmd/NullableLibraryResult`

In main sources: a library result that is `null` as a normal answer and is dereferenced without a null check, directly (`request.getQueryString().contains("debug")`, `request.getSession(false).getAttribute(...)`) or through one local variable that is only ever used as a method receiver. Reported: `Package.getImplementationVersion()` (also `getImplementationTitle`, `getImplementationVendor`, `getSpecificationVersion`), and on `HttpServletRequest` (`jakarta` and `javax`) `getQueryString`, `getPathInfo`, `getPathTranslated`, `getRemoteUser`, `getHeader(name)`, `getParameter(name)` and `getSession(false)`. Check the value first, use `Objects.requireNonNullElse(value, fallback)`, or compare with `!= null` in the same method (any `== null` or `!= null` on a call of the same name counts, as does passing the variable to a call or passing the same call, with the same arguments, to another method such as `hasText(request.getHeader("A"))`). Code inside a `try` whose `catch` takes `NullPointerException`, `RuntimeException`, `Exception` or `Throwable` is skipped. `Throwable.getMessage()` and `getLocalizedMessage()` are covered by NullAway. `Class.getClassLoader()`, `Class.getPackage()` and `getContextClassLoader()` are left out because they are not null in practice for application, plugin and test classes, and library types such as Camel `getBody` are not read.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This call returns null as a normal answer (a package without manifest metadata has no version, a request without that query string, header, parameter, path info or session has none), but the result is dereferenced without a null check, so the code throws a NullPointerException for those inputs. Check it first (String version = pkg.getImplementationVersion(); if (version != null) ...), or fall back with Objects.requireNonNullElse(request.getParameter(name), ""). An exception fits when the receiver is known to have the value.
- **Exception:** If this is intended, add `{"rule":"pmd/NullableLibraryResult","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-nullmapvalue"></a>

### `pmd/NullMapValue`

In main sources: a `Collectors.toMap`, `toUnmodifiableMap` or `toConcurrentMap` whose value function, or a `groupingBy` or `groupingByConcurrent` whose classifier, can return `null`, also through a helper of the same file that forwards its parameter to `toMap` (`toLinkedHashMap(keyFn, Map.Entry::getValue)`). These collectors throw `NullPointerException` on the first `null`, so a missing value fails the whole collect in production while tests with complete data pass. A `null` source is `Map.Entry::getValue` (or `e -> e.getValue()`) over a stream of `entrySet()` of a map declared with `Object`, wildcard, `@Nullable` or raw values, a `Properties`, or a `readValue`, `convertValue` or `fromJson` result; a method or record component of the same file annotated `@Nullable` or `@CheckForNull`; `Map.get`; `orElse(null)`; a conditional with a `null` branch; and a literal `null`. An ordinary getter is not reported, and neither is a stream with a `filter` that tests `getValue()` for `null` before the collector. `partitioningBy` takes a predicate and cannot return `null`.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This map collector throws NullPointerException when the value function of toMap, toUnmodifiableMap or toConcurrentMap, or the classifier of groupingBy, returns null, which a Map.Entry::getValue over Object, wildcard or @Nullable values, a @Nullable method, Map.get, orElse(null) and a null branch can. Filter the nulls first (filter(e -> e.getValue() != null)), map them (Objects.toString, Optional), or collect into a HashMap with collect(HashMap::new, (m, e) -> m.put(k, v), Map::putAll) when nulls are meant to be kept. An exception fits only for a value that is never null but not declared so.
- **Exception:** If this is intended, add `{"rule":"pmd/NullMapValue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-operanddepthrecursion"></a>

### `pmd/OperandDepthRecursion`

In main sources: a method that calls itself, with the same number of arguments, on both operands of its parameter (`getLeft()` and `getRight()`, `getLeftOperand()` and `getRightOperand()`, `getLhs()` and `getRhs()`, or the fields `left`/`right`, `lhs`/`rhs`, always as a matching pair), when the method names an operator, a binary or infix node or an operand, and no parameter is named like a depth or limit (`depth`, `level`, `limit`, `remaining`, `budget`) or compared with a limit. The stack grows with the length of an operand chain, and generated code (thousands of `+` operands, a long `else if` ladder) ends in a `StackOverflowError`. A plain binary tree walk (`height(node.getLeft())`) is not reported. Allowed: a loop over the left-leaning chain that recurses only into the right operand, an explicit `Deque`, or a depth parameter compared with a limit.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This method calls itself on both operands of its parameter (getLeft() and getRight()), so the call stack grows with the length of an operand chain. Generated code (a string of thousands of + operands, a long else-if ladder, a builder chain) nests far deeper than hand-written tests, and the walk ends in a StackOverflowError that no caller catches. Walk the left-leaning chain in a loop and recurse only into the right operand, use an explicit Deque, or pass a depth and throw an ordinary exception past a limit.
- **Exception:** If this is intended, add `{"rule":"pmd/OperandDepthRecursion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-operand-depth-recursion`](typescript-nitpicker.md#eslint-nitpicker-no-operand-depth-recursion)

<a id="pmd-oppositeboundassigned"></a>

### `pmd/OppositeBoundAssigned`

In main sources: a local, field or plain variable named for one end of a pair (`min`/`max`, `minimum` counts as `min` and `maximum` as `max`, digits in a name are ignored (`max2`), `before`/`after`, `previous`/`next`, `left`/`right`, `top`/`bottom`, `first`/`last`, `lower`/`upper`, `low`/`high`, `width`/`height`, `head`/`tail`, `x`/`y`) that is declared or assigned from a call to the accessor of the opposite end (`int max = range.getMin();`, `afterPath = getBeforePath(change)`, `nextIndex = getPreviousIndex()`; `range.min()` for the bare record-style accessors). A copied line had only one side edited, so the wrong bound flows on and the code compiles. Assign from the accessor that matches the name, or rename the variable. Allowed: a declared variable that the block assigns again later (the seed of a running maximum, `int max = r.getMin(); for (...) max = Math.max(max, v);`), a name that holds both words, a swap or transpose where the same block also assigns the partner variable from the partner accessor (`int x = p.y(); int y = p.x();`), a calculation such as `min = Math.max(min, x)`, a call on the variable itself (`previous = previous.getNext()`), and pairs the table leaves out because they are legitimate idioms: `from`/`to`, `source`/`target`, `old`/`new`, `start`/`end` (`start = matcher.end()`) and `key`/`value` (maps are inverted on purpose).

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This variable is named for one end of a pair (max, afterPath, nextIndex) but is assigned from the accessor of the opposite end (getMin(), getBeforePath(), getPreviousIndex()). A neighbouring line was copied and only one side of it was edited, so the wrong bound flows into the rest of the method and the code still compiles. Assign from the accessor that matches the name (int max = range.getMax();), or rename the variable if the opposite end is what it holds. An exception fits a name that mentions both ends.
- **Exception:** If this is intended, add `{"rule":"pmd/OppositeBoundAssigned","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-optionalasfieldorparameter"></a>

### `pmd/OptionalAsFieldOrParameter`

Do not use Optional as a field, parameter or record component. Take the plain value (or add an overload) and return Optional only from methods.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/OptionalAsFieldOrParameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-optionalget"></a>

### `pmd/OptionalGet`

Use orElseThrow(), orElse(...), map or ifPresent instead of Optional.get().

- **Labels:** simplification
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/OptionalGet","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-optionalofcollection"></a>

### `pmd/OptionalOfCollection`

Return an empty collection instead of an Optional of a collection.

- **Labels:** simplification
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/OptionalOfCollection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-optionalorelsegetnull"></a>

### `pmd/OptionalOrElseGetNull`

In main sources: `orElseGet(null)` on an `Optional`, `OptionalInt`, `OptionalLong` or `OptionalDouble`. The `null` is taken as a `Supplier` and the call throws `NullPointerException` as soon as the value is absent. Use `orElse(null)` when a null result is meant (and check it where it is used), `orElseGet(() -> fallback())` or `orElseThrow(() -> new NotFoundException(id))`. A null result of `orElse(null)` that is then dereferenced is already reported by NullAway (Error Prone), so this rule only covers the supplier form.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** orElseGet(null) passes a null Supplier: it compiles, but throws a NullPointerException as soon as the Optional is empty. Use orElse(null) when a null result is meant (and check it where it is used), orElseGet(() -> fallback()) for a computed default, or orElseThrow(() -> new NotFoundException(id)) when absence is an error.
- **Exception:** If this is intended, add `{"rule":"pmd/OptionalOrElseGetNull","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-pairsplitdropsrest"></a>

### `pmd/PairSplitDropsRest`

In main sources: `text.split(":")[1]` or `text.split("=")[1]` on a `String`, directly or through a local array that is never checked with `.length`. A value that holds the separator again loses everything after it, and a text without it throws `ArrayIndexOutOfBoundsException`. Names with `time`, `clock`, `duration`, `ratio` or `aspect` in the receiver are not reported. Reading one part of coordinates (`coordinates.split(":")[1]`, a `gav`) is not reported either; reading two parts, or splitting on `=`, is. Error Prone `StringSplitter` is not enabled in this preset, so this is the only check of the shape.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This reads the second part of a String.split on ":" or "=", so a value that contains the separator (a URL, a message, a base64 =) loses everything after it, and a text without the separator throws ArrayIndexOutOfBoundsException. Split once with a limit: text.split(":", 2) and check the length, or cut at text.indexOf(":"). A format that cannot hold the separator twice takes an exceptions entry.
- **Exception:** If this is intended, add `{"rule":"pmd/PairSplitDropsRest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-truncating-pair-split`](typescript-nitpicker.md#eslint-nitpicker-no-truncating-pair-split), [Python counterpart `pair-split-drops-rest`](python-nitpicker.md#python-rules-pair-split-drops-rest), [Go counterpart `go-rules/pair-split-drops-rest`](go-nitpicker.md#go-rules-pair-split-drops-rest)

<a id="pmd-parallelstreamblockingio"></a>

### `pmd/ParallelStreamBlockingIo`

In main sources: a call directly inside a lambda passed to `forEach`, `forEachOrdered`, `map`, `filter`, `peek`, `flatMap`, `mapToInt`, `mapToLong`, `mapToDouble`, `mapToObj`, `anyMatch`, `allMatch` or `noneMatch` of a pipeline that starts with `parallelStream()` on a `Collection` or `.parallel()` on a `java.util.stream` stream and reaches that stage only through intermediate stream operations, with no `.sequential()` after the last `parallel`, when the call waits on the network: `java.net.http.HttpClient.send`, `getInputStream`, `getResponseCode` or `connect` of an `HttpURLConnection`, OkHttp `Call.execute`, Apache HttpClient (4 or 5) `execute`, the request methods of `RestOperations` (`getForObject`, `getForEntity`, `postForObject`, `postForEntity`, `postForLocation`, `put`, `patchForObject`, `delete`, `headForHeaders`, `optionsForAllow`, `exchange`, `execute`), `body`, `toEntity` or `toBodilessEntity` of a `RestClient` response and `exchange` of a `RestClient` request, `DataSource.getConnection`, `execute`, `executeQuery`, `executeUpdate`, `executeLargeUpdate` or `executeBatch` of a JDBC `Statement`, a call on a Spring Data `Repository` (not `toString`, `hashCode`, `equals`, `getClass`, `getReferenceById`, `getById` or `getOne`), `find`, `persist`, `merge`, `remove`, `refresh`, `flush` or `lock` of a JPA `EntityManager`, or `query*`, `update`, `batchUpdate`, `execute` or `call` of a `JdbcTemplate` or `NamedParameterJdbcTemplate`. Left out: those data calls inside a `@Transactional` method or class (`pmd/ParallelStreamInTransaction` reports them as a bug), calls inside a lambda or anonymous class nested in the stage lambda (work handed to an executor or another thread, such as `supplyAsync(() -> client.fetch(id), ioExecutor)`), a pipeline inside a call on a `ForkJoinPool` or a call that is given one (the stream then runs on that pool), `parallel()` of other types (Reactor, RxJava), static calls such as `HttpClient.newHttpClient()`, sequential streams, a stage after a terminal operation, `URL.openStream` (often a class path resource) and other file reads, method references, and calls hidden in a helper method. A parallel stream runs on the common fork-join pool, one thread per core less one, shared by every parallel stream and every `CompletableFuture` without an executor in the JVM, so while these calls wait all that other work waits too, and the calls run only a few at a time. Use an executor sized for waiting (`supplyAsync(..., ioExecutor)` per item, then join), one batched call, or `stream()`.

- **Labels:** performance, async
- **Scope:** Main sources only.
- **Allowed form:** This lambda runs in a parallel stream and waits on the network: an HTTP request, a JDBC statement, a repository, an EntityManager or a JDBC template. A parallel stream runs on the common fork-join pool, which has one thread per core less one and is shared by every parallel stream and every CompletableFuture without an executor in the JVM, so while these calls wait, all of that other work waits too, and the calls themselves run only a few at a time. Run the calls on an executor sized for waiting (CompletableFuture.supplyAsync(() -> client.fetch(id), ioExecutor) for each item, then join them all), use one batched call (findAllById, a single query with in (...)), or run the stream sequentially. An exception fits code that owns the whole process, such as a command line tool.
- **Exception:** If this is intended, add `{"rule":"pmd/ParallelStreamBlockingIo","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-parallelstreamintransaction"></a>

### `pmd/ParallelStreamInTransaction`

In main sources: inside a method annotated `@Transactional` (or in a class annotated `@Transactional`), a lambda passed to `forEach`, `forEachOrdered`, `map`, `filter`, `peek`, `flatMap`, `mapToInt`, `mapToLong`, `mapToDouble`, `mapToObj`, `anyMatch`, `allMatch` or `noneMatch` of a pipeline that starts with `parallelStream()` or `.parallel()` and reaches that stage only through intermediate stream operations, with no `.sequential()` after the last `parallel`, which calls a method on a Spring Data `Repository`, a JPA `EntityManager` (`jakarta.persistence` or `javax.persistence`), a `JdbcTemplate` or `NamedParameterJdbcTemplate` (their `JdbcOperations` interfaces). Left out: a pipeline that is sequential or has a `.sequential()` after the last `parallel`, a stage that follows a terminal operation, a lambda that only computes, a method outside a transaction, and the shared-collection form (`pmd/ParallelStreamSharedMutation`). A transaction is bound to the thread that started it and a parallel stream runs the lambda on the common fork-join pool, so each call opens its own transaction or connection, is not rolled back with the method, and a lazy association of an entity from the outer transaction fails to load. Use `stream()`, or read the data first and compute in the parallel stage.

- **Labels:** bug, reliability, async
- **Scope:** Main sources only.
- **Allowed form:** This lambda runs in a parallel stream inside a @Transactional method and calls a repository, an EntityManager or a JDBC template. A transaction is bound to the thread that started it, and a parallel stream runs the lambda on other threads (the common fork-join pool), so each call opens its own transaction or connection, the writes are not rolled back with the method, and a lazy association of an entity from the outer transaction fails to load. Run the stream sequentially (stream() instead of parallelStream()), or read the data first and only compute in the parallel stage. An exception fits a call that is meant to run in its own transaction on purpose.
- **Exception:** If this is intended, add `{"rule":"pmd/ParallelStreamInTransaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-parallelstreamsharedmutation"></a>

### `pmd/ParallelStreamSharedMutation`

In main sources: a lambda passed to `forEach`, `map`, `filter` or `peek` of a pipeline that starts with `parallelStream()` or `.parallel()` and reaches that stage only through intermediate stream operations (`map`, `filter`, `peek`, `sorted`, `distinct`, `limit`, `skip`, `flatMap` and the like), with no `.sequential()` after the last `parallel`, which calls `add`, `addAll`, `put`, `putAll`, `remove`, `append`, `push`, `offer`, `merge`, `compute`, `computeIfAbsent` or `putIfAbsent` on a variable that is created with `new ArrayList`, `LinkedList`, `HashMap`, `LinkedHashMap`, `TreeMap`, `HashSet`, `LinkedHashSet`, `TreeSet`, `StringBuilder` or `ArrayDeque`. Every declaration of that name in the method (locals, parameters, lambda parameters) and every field of that name in the class must be such a plain constructor call, so a parameter or another local of the same name with a different type is left out. Left out: a variable declared inside the lambda, a call inside a `synchronized` block, concurrent collections, `forEachOrdered`, a stage that follows a terminal operation (`collect(...).forEach(...)`, `toList().forEach(...)`), a `parallelStream()` that appears only inside another stage's lambda, the in-transaction form (`pmd/ParallelStreamInTransaction`), and network calls in the lambda (`pmd/ParallelStreamBlockingIo`). A parallel stream runs the lambda on several threads at once, and these classes are not thread safe, so elements are lost, the result is corrupted or an exception is thrown, only sometimes. Let the stream build the result: `collect(Collectors.toList())`, `toList()`, `Collectors.toMap` or `groupingBy`.

- **Labels:** bug, reliability, async
- **Scope:** Main sources only.
- **Allowed form:** This lambda runs in a parallel stream and changes a plain collection or StringBuilder that was created outside it (add, put, merge, append and similar). A parallel stream runs the lambda on several threads at once, and ArrayList, HashMap, HashSet and StringBuilder are not thread safe, so elements are lost, the result is corrupted, or an exception is thrown, and only sometimes. Let the stream build the result: collect(Collectors.toList()), toList(), Collectors.toMap or Collectors.groupingBy, which merge the parts safely. An exception fits a concurrent collection, or a change made inside a synchronized block.
- **Exception:** If this is intended, add `{"rule":"pmd/ParallelStreamSharedMutation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-parametermutation"></a>

### `pmd/ParameterMutation`

In public methods and constructors: a change to a parameter in place: a mutating call on a `Collection` or `Map` parameter (`add`, `addAll`, `remove`, `removeIf`, `clear`, `put`, `putAll`, `merge`, `compute*`, `replaceAll`, `sort`, `set`, `push`, `pop`, `poll`, `offer` and the other mutators), `Arrays.sort`, `fill`, `setAll` or `Collections.sort`, `shuffle`, `reverse`, `swap`, `rotate`, `addAll` on a parameter, or a write to an element of an array parameter, also a multi-dimensional one (`counts[0] = 0`, `counts[1]++`, `grid[0][1] = 3`). A parameter stored in a field or a local variable and changed there (`this.items = items; this.items.add(x)`, `var alias = items; alias.add(x)`) counts. Reading an element (`v = values[0]`, `t += values[1]`) does not. Not flagged: private methods and constructors, methods of private, local or anonymous classes, concurrent types used to share work (`BlockingQueue`, `ConcurrentMap`, `CopyOnWrite*`), `@Override` methods, and a change made after the parameter was rebound to a copy of itself. Also passed: an unannotated `Map` or `ModelMap` parameter of a Spring request mapping, `@ModelAttribute` or `@ExceptionHandler` method, which is the model the handler fills.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** This changes the collection, map or array the caller passed in. Build and return a new one (List.copyOf, a stream, new ArrayList\<>(items) filled and returned), or copy the parameter first and change the copy.
- **Exception:** If this is intended, add `{"rule":"pmd/ParameterMutation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-pathfromparameter"></a>

### `pmd/PathFromParameter`

A method parameter reaches this path. It is safe only if no caller passes request input (a request parameter, path variable or message body); otherwise resolve it against a fixed base directory, call normalize() and check startsWith(base) before using it.

- **Labels:** security
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/PathFromParameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-peekskippedbycount"></a>

### `pmd/PeekSkippedByCount`

In main sources: a stream pipeline that ends in `count()` and whose stages are only size-preserving (`map`, `peek`, `sorted`, `boxed`, `mapToObj`, `mapToInt`, `mapToLong`, `mapToDouble`, `asLongStream`, `asDoubleStream`, `sequential`, `unordered`, `onClose`) on a known sized source (`stream()` on a `List`, `HashSet`, `LinkedHashSet` or `TreeSet`, `Arrays.stream`, `Stream.of`, `IntStream`/`LongStream.range`/`rangeClosed`), when a `peek` or a `map` whose block lambda has a call statement is in it; the argument of that stage is reported. Left out: any pipeline with another stage (`filter`, `flatMap`, `distinct`, `limit`, `takeWhile`, ...) or another or unknown source (a `Stream` parameter or local, `Files.lines`, a `Queue`, `ConcurrentHashMap.keySet()`, `StreamSupport.stream`, `iterate`, `generate`), a `peek` that is not followed by `count()`, and a lambda whose method calls are all `Logger` calls. Since Java 9 `count()` does not run the pipeline when it can compute the size from the source, so the side effect (a send, a save) silently never runs, as it did on Java 8. Run the effect with `forEach` and take the size separately.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This peek or block-bodied map ends in count(), and since Java 9 count() does not run the pipeline when it can compute the size from the source (a List or Set, an array, Stream.of, IntStream.range) and no stage changes the size. The side effect inside it, such as a send, a save or a log call, silently never runs, although it did on Java 8. Run the effect where it belongs and count separately: recipients.forEach(mailer::send) and then recipients.size(). An exception fits a peek that is only a debug aid whose result does not matter.
- **Exception:** If this is intended, add `{"rule":"pmd/PeekSkippedByCount","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-pendingfuturesnotfailedonclose"></a>

### `pmd/PendingFuturesNotFailedOnClose`

In main sources: a non-static `Map` field whose type arguments include `CompletableFuture`, `Future`, `CompletionStage`, `SettableFuture`, `Promise` or `DeferredResult`, in a class with a `close`, `shutdown`, `stop`, `disconnect`, `destroy`, `dispose` or `end` method (or one it calls) that never calls `completeExceptionally`, `cancel`, `complete`, `setException` or the like in a statement or loop that mentions that field. `clear()` alone leaves every caller waiting forever. Complete each entry exceptionally, then clear. Allowed: entries completed elsewhere before the class closes. A close method counts as settling when it completes the field's futures directly, through `values().forEach`, a loop that calls a helper with the entry, a helper that takes the collection, a copy that is cleared and then completed, or a local alias of `values()`; `cleanup` and `@PreDestroy` methods count as closers and `List<CompletableFuture>` fields are read. Failure paths before close are not read, because the engine has no advisory level.

- **Labels:** reliability, async
- **Scope:** Main sources only.
- **Allowed form:** This map keeps pending requests as futures, but the close method of its class never completes them, so every caller still waiting hangs forever. In close, complete every entry exceptionally (pending.values().forEach(f -> f.completeExceptionally(new IllegalStateException("closed")))) and then clear the map. An exception fits only when the entries are completed elsewhere before the class closes.
- **Exception:** If this is intended, add `{"rule":"pmd/PendingFuturesNotFailedOnClose","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-peritemcachegrowth"></a>

### `pmd/PerItemCacheGrowth`

In main sources: a private map field created as a `HashMap`, `ConcurrentHashMap` or `WeakHashMap` that one loop or stream step fills with `put`, `putIfAbsent` or `computeIfAbsent` keyed by the element (or a no-argument call on it) and reads back with `get`, `getOrDefault`, `containsKey` or the `computeIfAbsent` result for the same element, when the class uses the field nowhere else (no `remove`, `clear`, `size`, reassignment or other read). The map keeps one entry per element ever seen.

- **Labels:** performance
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Scope:** Main sources only.
- **Allowed form:** This map field gets one entry per element of the loop, keyed by that element, and is read back only for the same element while nothing ever removes an entry, so it grows with every element the program sees and keeps them all. Keep the value in a local of the loop body, or remove the entry when the element is done.
- **Exception:** If this is intended, add `{"rule":"pmd/PerItemCacheGrowth","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-per-item-cache-growth`](typescript-nitpicker.md#eslint-nitpicker-no-per-item-cache-growth), [Python counterpart `per-item-cache-growth`](python-nitpicker.md#python-rules-per-item-cache-growth)

<a id="pmd-plaincollectioninconcurrentmap"></a>

### `pmd/PlainCollectionInConcurrentMap`

In main sources: a field holding a `ConcurrentMap` (declared, or created as `ConcurrentHashMap` or `ConcurrentSkipListMap`) whose `computeIfAbsent` creates a plain `ArrayList`, `LinkedList`, `HashSet`, `LinkedHashSet`, `TreeSet`, `HashMap`, `LinkedHashMap`, `TreeMap`, `ArrayDeque`, `EnumMap` or `PriorityQueue` value, which is then changed (`add`, `put`, `remove`, `merge`, `clear` and the like) on the returned value or on a local holding it, outside a `synchronized` block or method and in a method that takes no lock. Changes inside `compute` or `merge`, and concurrent values (`ConcurrentHashMap.newKeySet()`, `CopyOnWriteArrayList`), pass. A key built from `Thread.currentThread()` or `getId()` (one value per thread) and a local that is reassigned before the change pass.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** A value of this concurrent map is a plain collection (ArrayList, HashSet, HashMap and the like) that is changed after computeIfAbsent returns it, so two threads that add under the same key change it at once: elements are lost, a reader throws ConcurrentModificationException and a HashMap can corrupt. Store a concurrent value (ConcurrentHashMap.newKeySet(), CopyOnWriteArrayList, new ConcurrentHashMap\<>()), change it inside compute or merge, or lock around every read and write of the value. An exception fits a map that only one thread uses.
- **Exception:** If this is intended, add `{"rule":"pmd/PlainCollectionInConcurrentMap","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-plaintextregex"></a>

### `pmd/PlainTextRegex`

In main sources: `String.replaceAll` with a pattern that has no regex metacharacters: a literal (`content.replaceAll("\r", "")`) or a `static final` field of the class set to one or to literals joined with `+`. A constant whose text the rule cannot read (another class's field, a constant built from other constants) is left alone.

- **Labels:** simplification, performance
- **Scope:** Main sources only.
- **Allowed form:** Use replace(target, replacement), which replaces every occurrence of the plain text and reads the replacement literally. This replaceAll pattern has no regex metacharacters, so replaceAll only compiles a regex on every call and reads a dollar sign or backslash in the replacement as a group reference.
- **Fix:** With `nitpicker --fix --rule pmd/PlainTextRegex`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/PlainTextRegex","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-pooledfieldnotreset"></a>

### `pmd/PooledFieldNotReset`

In main sources: a class with a `Recycler.Handle` or `ObjectPool.Handle` field, a method that calls `handle.recycle(this)` and a `static` factory that takes an object from the pool (`RECYCLER.get()`), and a non-`final`, non-`static` field (not the handle) that is assigned outside constructors, is not reset in the recycle method (or a method it calls, two levels deep; an assignment or a call on the field such as `clear()` counts) and is not assigned, directly or through a setter, in every factory. The next borrower sees the last user's value (a lazily cached position, an "initialized" flag, a reference that keeps its owner alive). Reset the field before `handle.recycle(this)` or assign it in every factory. Assignments are searched in the whole class body, nested classes included. Not reported: classes whose factory lives elsewhere (Netty's `PooledByteBuf` subclasses), classes whose recycle method (or a helper it calls) calls a method not declared in the class (a superclass helper) or passes `this` to a helper, fields set by every factory, use of a pooled object after `release()` (not read).

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This field of a pooled object (the class recycles itself through a Recycler or ObjectPool handle) is assigned after creation, but recycle never resets it and not every factory method assigns it, so the next borrower sees the value of the last use (a cached position, an initialized flag, a reference that keeps its owner alive). Reset it before handle.recycle(this) (this.position = null;), assign it in every factory method that takes an object from the pool, or reset it where the object is returned to the pool. An exception fits a field that every reader overwrites before reading it.
- **Exception:** If this is intended, add `{"rule":"pmd/PooledFieldNotReset","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-processwaitwithouttimeout"></a>

### `pmd/ProcessWaitWithoutTimeout`

In main sources: `Process.waitFor()` with no arguments, `process.onExit().get()` or `join()`, and reading a process's output (`getInputStream()`, `getErrorStream()`, `inputReader()` or `errorReader()`, directly, wrapped in a reader such as `new BufferedReader(new InputStreamReader(...))`, or held in a local) with `readAllBytes()`, `readNBytes(...)`, `transferTo(...)`, `lines()` or `readLine()`, unless the same method, constructor or initializer has a `waitFor(timeout, unit)` before the read or the read runs in a lambda. Matched by resolved type, so a project's own `waitFor()` is not flagged.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Allowed form:** Wait with a deadline: process.waitFor(30, TimeUnit.SECONDS), and call process.destroyForcibly() when it returns false. Read the output on another thread (or redirect it to a file) before that wait. This waits for the child process without a deadline, so a command that never exits hangs this request, job or command for good. An exception fits only a program whose purpose is to run the child to completion, such as a build wrapper.
- **Exception:** If this is intended, add `{"rule":"pmd/ProcessWaitWithoutTimeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-queuesearchedinloop"></a>

### `pmd/QueueSearchedInLoop`

In main sources: `contains(x)`, `remove(x)`, `removeFirstOccurrence(x)`, `removeLastOccurrence(x)` or `queue::contains` on a queue that the surrounding loop both takes from (`poll`, `pop`, `take` and the like) and adds several elements to on a turn (in a loop inside it, a `forEach`, or with `addAll`). The queue is a local, parameter or field of the class and is visibly a `PriorityQueue`, `PriorityBlockingQueue`, `ArrayDeque`, `LinkedList`, `ConcurrentLinkedQueue`, `ConcurrentLinkedDeque`, `LinkedTransferQueue`, `Stack`, or a `LinkedBlockingQueue` or `LinkedBlockingDeque` made without a capacity. Silent when the size is compared with something other than 0 or 1, when the queue is passed to a method, when the loop counts to a number or constant, when the call runs once or later (after it the loop is always left, a `catch`, an `assert`, a later lambda), and for the head (`queue.remove(queue.peek())`, `remove(int)` on a list). One finding for each queue and loop. A hint: it is shown and never fails a run. No automatic fix.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This call compares the element with everything that waits in the queue, on every turn of a loop that takes from the queue and adds to it, so the time grows with the square of the queue. To know what waits, keep a HashSet beside the queue (a HashMap with a count when an element can wait twice) and update it with every offer and poll. To move an element in a PriorityQueue, leave the old entry, offer a new entry object with the new priority, and skip an outdated entry when it is polled. An exception fits only for a queue that always stays short.
- **Exception:** If this is intended, add `{"rule":"pmd/QueueSearchedInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-randomintest"></a>

### `pmd/RandomInTest`

In tests: `new Random()` and `new SplittableRandom()` without a seed, `Math.random()`, `ThreadLocalRandom.current()`, `Collections.shuffle(list)` without a `Random`, `new Random(seed)` seeded from the clock, and `UUID.randomUUID()` as the expected value of an equality assertion (`isEqualTo(...)`, `assertEquals(...)`, `isSameAs(...)`). A class that replaces the type with `mockStatic` is not flagged.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This test draws unseeded random values, so it can pass on one run and fail on the next. Use fixed values, or a seeded generator the subject takes: new Random(42), or Collections.shuffle(list, random) with that generator. Compare a fixed UUID (UUID.fromString(...)), not UUID.randomUUID().
- **Exception:** If this is intended, add `{"rule":"pmd/RandomInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reactiveeagerfallback"></a>

### `pmd/ReactiveEagerFallback`

Use Mono.defer(() -> chain.filter(exchange).then(Mono.empty())) so it is built only when it is needed. This switchIfEmpty argument calls the filter chain while the pipeline is assembled, so the rest of the chain runs (and its side effects happen) even when the source is not empty.

- **Labels:** bug, async
- **Scope:** Main sources of a project with Reactor on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/ReactiveEagerFallback","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reactivesubscribeandreturn"></a>

### `pmd/ReactiveSubscribeAndReturn`

Return the publisher and let the caller subscribe, or wrap the whole assembly in Flux.defer(() -> ...) so each subscriber gets its own run, or share the source on purpose with cache(), share() or publish().autoConnect(2). This method calls subscribe(...) on a Mono or Flux and also returns that same publisher, so its caller subscribes a second time and the upstream work runs twice.

- **Labels:** bug, async
- **Scope:** Main sources of a project with Reactor on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/ReactiveSubscribeAndReturn","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reactorblockinginoperator"></a>

### `pmd/ReactorBlockingInOperator`

Move this blocking call off the Reactor event loop: wrap it as Mono.fromCallable(() -> blocking()).subscribeOn(Schedulers.boundedElastic()) inside flatMap, or add publishOn(Schedulers.boundedElastic()) earlier in the chain, or use a non-blocking client. A blocking call inside an operator runs on the thread that serves every other request, so it stalls them all until it returns.

- **Labels:** bug, async
- **Scope:** Main sources of a project with Reactor on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/ReactorBlockingInOperator","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reactorblockinreactivemethod"></a>

### `pmd/ReactorBlockInReactiveMethod`

Return the inner publisher through flatMap or zipWith instead of calling block(). This method returns a Mono or Flux, so its caller runs on an event-loop thread, where block() stalls every other request (Reactor throws IllegalStateException on those threads).

- **Labels:** bug, async
- **Scope:** Main sources of a project with Reactor on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/ReactorBlockInReactiveMethod","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reactorblockwithouttimeout"></a>

### `pmd/ReactorBlockWithoutTimeout`

Use a deadline: mono.block(Duration.ofSeconds(30)), and likewise blockOptional(Duration), blockFirst(Duration) and blockLast(Duration), or keep the code reactive and let the caller subscribe. This call waits for the publisher with no limit, so a publisher that never completes (a stuck connection, a lost signal) hangs this thread for good. An exception fits only code whose purpose is to wait for the publisher, such as the main method of a command.

- **Labels:** bug, async
- **Scope:** Main sources of a project with Reactor on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/ReactorBlockWithoutTimeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reactorcleanupskippedoncancel"></a>

### `pmd/ReactorCleanupSkippedOnCancel`

Use doFinally(signal -> decoder.discard()) so the resource is released on complete, error and cancel, or wrap the resource in Mono.using or Flux.usingWhen, or add doOnCancel next to the cleanup. A callback of doOnTerminate, doAfterTerminate, or of doOnComplete together with doOnError, runs when the source completes or fails but not when the subscriber cancels (a client disconnects, take(n), a timeout), so a buffer, decoder or stream released there leaks on cancel. A callback that only logs or counts is fine.

- **Labels:** bug, async
- **Scope:** Main sources of a project with Reactor on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/ReactorCleanupSkippedOnCancel","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reactorresourcenotreleasedoncancel"></a>

### `pmd/ReactorResourceNotReleasedOnCancel`

Add sink.onDispose(stream::close) (or sink.onCancel) right after opening the resource inside Flux.create, Flux.push or Mono.create, or close it in a try/finally that covers its whole use. This lambda opens an AutoCloseable or Disposable and never registers its release, so when the subscriber cancels (a client disconnects, take(n), a timeout) the stream stays open and its buffers and connection leak.

- **Labels:** bug, async
- **Scope:** Main sources of a project with Reactor on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/ReactorResourceNotReleasedOnCancel","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-readallbeforepass"></a>

### `pmd/ReadAllBeforePass`

In main sources: a local list filled in a loop with `add(...)` of a whole-file or whole-document read (`Files.readString`, `Files.readAllBytes`, `Files.readAllLines`, Jackson `ObjectMapper.readValue` or `readTree`), or collected from `stream().map(...)` of one, that is then only walked once by an enhanced `for`. Every input sits in memory at once.

- **Labels:** performance, reliability
- **Scope:** Main sources only.
- **Allowed form:** Every input is read into this list before the one pass over it, so all of them sit in memory at once and peak memory grows with the number of inputs. Read and handle one input at a time (read, handle and drop each in one loop), use a bounded pool for parallel reads, or keep only what the pass needs from each input.
- **Exception:** If this is intended, add `{"rule":"pmd/ReadAllBeforePass","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-read-all-before-pass`](typescript-nitpicker.md#eslint-nitpicker-no-read-all-before-pass), [Python counterpart `read-all-before-pass`](python-nitpicker.md#python-rules-read-all-before-pass)

<a id="pmd-realclockintest"></a>

### `pmd/RealClockInTest`

In tests: a read of the real clock that an assertion compares (see below): `now()` of `Instant`, `LocalDate`, `LocalDateTime`, `LocalTime`, `ZonedDateTime`, `OffsetDateTime`, `OffsetTime`, `Year`, `YearMonth` or `MonthDay` without a `Clock` (a `ZoneId` still reads the real clock), `System.currentTimeMillis()`, `Clock.systemUTC()`, `Clock.systemDefaultZone()`, `Clock.system(zone)`, `InstantSource.system()` and `new Date()`. A read that only measures time is not flagged (see below), nor a class that replaces the time type with `mockStatic`.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This test reads the real clock, so its result depends on when it runs. Pass a fixed time in: a Clock.fixed(...) the subject takes, now(clock) with that clock, or a fixed Instant. An Instant that only marks presence (setDeletedAt(Instant.now())), bases relative values or feeds Clock.fixed is allowed, so is a read shifted by an amount (System.currentTimeMillis() + 60_000, now().plusDays(1)) or joined into a unique name, and so is measuring elapsed time or a polling deadline: System.nanoTime(), a start time subtracted later, or now() compared in a loop.
- **Exception:** If this is intended, add `{"rule":"pmd/RealClockInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-receiverpassedasargument"></a>

### `pmd/ReceiverPassedAsArgument`

In main sources: a call with exactly one argument that passes the receiver variable itself (`defaults.putAll(defaults)`, `node.setPeer(node)`, `node.attach(node)`), when the method name starts with `set`, `put`, `add`, `remove`, `register`, `append`, `insert`, `link`, `attach`, `assign`, `bind`, `apply`, `update` or `with` (as a whole word, so `setPeer` and `putAll` count and `address` does not), and another local, parameter, loop variable or field of the same declared type is in scope, in a method, constructor or initializer. The author typed the wrong name, so the call is a no-op or corrupts the object and the intended argument is never used. Pass the variable that was meant (`defaults.putAll(transientVariables)`). Not read: every other method name (`dot`, `cross`, `mul`, `sub`, `dist`, `overlaps`, `union`, `accept`, `sameAs`, `copyFrom`, `refine`, `isInstance`, `equals` and the like, where a value with itself is a normal operation or another rule reports it), `add`, `addAll` and `removeAll` (a value added to itself, other rules cover the collection forms), method names with `Next`, `Prev`, `Previous`, `Head`, `Tail`, `Link`, `Parent` or `List` as a word (the self-link of a circular structure), calls with more than one argument (`x.m(x, y)`), receivers written differently (`this.head.attach(head)`), arguments that are more than the variable (`node.attach(node.getNext())`), and a variable with no other variable of its type in scope.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** A call passes its own receiver as an argument (defaults.putAll(defaults), node.setPeer(node)). Another variable of the same type is in scope, so the author most likely typed the wrong name: the call is then a no-op or corrupts the object, and the intended argument is never used. Pass the variable that was meant (defaults.putAll(transientVariables)). An exception fits a method that really takes the object it is called on, such as a self-registration or a self-comparison in a contract test.
- **Exception:** If this is intended, add `{"rule":"pmd/ReceiverPassedAsArgument","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-recursivemapupdate"></a>

### `pmd/RecursiveMapUpdate`

In main sources: a call that changes a map (`put`, `putAll`, `putIfAbsent`, `remove`, `clear`, `compute*`, `merge`, `replace`, `replaceAll`, or `remove`, `removeIf`, `removeAll`, `retainAll`, `clear` on its `keySet()`, `values()` or `entrySet()`) inside the lambda or anonymous class passed to that same map's `computeIfAbsent`, `compute`, `computeIfPresent` or `merge`, also in a callback created there (`whenComplete`, `thenRun`, `subscribe`, ...); and a `this::helper` reference or a same-class helper call there whose method changes the same field. The same map is the same local, or the same field read bare or through `this.`; both sides must be typed `java.util.Map`.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** Change the map after its computeIfAbsent, compute, computeIfPresent or merge returns, not inside the function passed to it or a callback or same-class method that function starts: build the value there and attach the cleanup to the result (map.computeIfAbsent(key, k -> start(k)).whenComplete((r, e) -> map.remove(key, r))). A ConcurrentHashMap otherwise throws IllegalStateException (Recursive update) or deadlocks, and a HashMap throws ConcurrentModificationException.
- **Exception:** If this is intended, add `{"rule":"pmd/RecursiveMapUpdate","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-recursivewalkpervisitednode"></a>

### `pmd/RecursiveWalkPerVisitedNode`

In main sources: a `visit`, `enter`, `exit`, `preVisit`, `postVisit`, `endVisit` or `leave` method (alone or followed by a capital letter) with a parameter, in a class or anonymous class that extends or implements a `*Visitor`, `*Scanner`, `*Walker`, `*BaseListener` or `*TreeListener` type, that passes the visited node (a parameter, or a cast of it) to a recursive method of the same class, plainly or through `this`: one that calls itself with a child of its first parameter (a call, field or array access on it, a for-each element over it, a lambda parameter of a call on it, or a local taken from one); or that climbs from the visited node in a `while` or `for` loop tested only with `x != null` and stepping `x = x.getParent()` (or `getParentNode`, `parent`, `getParentElement`, `getEnclosingElement`, `getParentPath`) with no `break`, `return`, `throw` or `yield`. Left out: a visitor method that returns `false` outside a lambda (it does not descend) or calls `getCurrentPath()`; for the call, a visitor that reads its node's parent (it acts only at the outermost node) and a visitor or helper that reads a map (`get` on a `Map`, `getOrDefault`, `computeIfAbsent`, `containsKey`, `putIfAbsent`); and a climb that stops at the first ancestor that answers. Every level repeats the work of the levels below or above it, so the cost grows with the square of the depth: one long `a + b + c + ...` chain can take minutes. Act only at the outermost node, keep the answer per node, or pass what the walk knows down to the children.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This visitor method runs for every node of the tree and walks the whole subtree under the node (a recursive method) or climbs every ancestor up to the root, so every level repeats the work of the levels below or above it. The cost grows with the square of the depth of the tree: it stays small on ordinary code and can take minutes on one deep chain, such as a long a + b + c + ... expression. Do the cheap check first and act only at the outermost node (is the parent part of the same chain?), keep the answer per node in a map, or pass what the walk already knows down to the children.
- **Exception:** If this is intended, add `{"rule":"pmd/RecursiveWalkPerVisitedNode","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-recursive-walk-per-visited-node`](typescript-nitpicker.md#eslint-nitpicker-no-recursive-walk-per-visited-node)

<a id="pmd-redundantstreamstep"></a>

### `pmd/RedundantStreamStep`

In main sources: a step whose result is thrown away. `filter(...)` then `findFirst()` or `findAny()` read only by `isPresent()` or `isEmpty()`, `filter(...).count()` compared with zero or one (`anyMatch` and `noneMatch` stop at the first hit), and a `toList()`, `collect(toList())` or `new ArrayList<>(source)` copy read only by `size()` or `isEmpty()`.

- **Labels:** simplification
- **Scope:** Main sources only.
- **Allowed form:** This builds an Optional, a count or a list only to ask whether anything matched or how many items there are, or copies a collection only to ask its size. Ask the stream or the collection itself: anyMatch(p) or noneMatch(p) instead of filter(p).findFirst().isPresent() or filter(p).count() > 0, count() instead of toList().size(), and no copy before size() or isEmpty().
- **Exception:** If this is intended, add `{"rule":"pmd/RedundantStreamStep","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reflectiononprivatememberintest"></a>

### `pmd/ReflectionOnPrivateMemberInTest`

In tests: `ReflectionTestUtils.getField` or `invokeMethod` naming, by a constant, a private field or method of a class in the same module (inherited ones too). Library targets, `setField`, members that are not private and names computed at run time, classes the test file declares, private members that Lombok makes private and a private overload beside a visible one are left alone.

- **Labels:** maintainability, tests
- **Scope:** Test sources only, read against the classes of the same run.
- **Allowed form:** Test the class through a method callers use, or move the hidden logic into a class of its own with its own interface. A test that reaches a private member by reflection keeps the class from changing behind its interface.
- **Exception:** If this is intended, add `{"rule":"pmd/ReflectionOnPrivateMemberInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-regexcompiledinloop"></a>

### `pmd/RegexCompiledInLoop`

In main sources: `String.matches`, `replaceAll`, `replaceFirst` or `Pattern.matches` with a constant regex, inside a `for`, `foreach`, `while` or `do` statement (for a `foreach`, its body, not the iterated expression; for a `for`, not its init part when that is the only loop), or inside a lambda passed to `map`, `filter`, `forEach`, `anyMatch`, `allMatch`, `noneMatch`, `flatMap` or `peek` of a `Stream` (`forEach` also of an `Iterable` or `Map`). A constant regex is a string literal, or an upper-case `static final String` of the same class initialised with a literal, that contains a regex metacharacter (`\ [ ] ( ) { } . * + ? ^ $ |`). Left out: calls outside loops, runtime patterns, plain-text patterns without a metacharacter, `replace`, and `String.split`. These calls compile the pattern on every call, so the loop compiles the same regex once per element. Compile it once in a `private static final Pattern` and use `PATTERN.matcher(text).matches()` or `.replaceAll(...)`. A call in a branch that always returns, throws or breaks out of every loop runs once and is left out (#5831).

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** String.matches, replaceAll, replaceFirst and Pattern.matches compile their regex on every call, so with a constant pattern in a loop or a stream lambda the same pattern is compiled once per element. Compile it once: private static final Pattern DATED = Pattern.compile(...) and then DATED.matcher(line).matches() or DATED.matcher(line).replaceAll(...). An exception fits a loop that runs a few times, or a pattern that is cheap to compile.
- **Exception:** If this is intended, add `{"rule":"pmd/RegexCompiledInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-regexpartdefect"></a>

### `pmd/RegexPartDefect`

In main sources: a string literal pattern of `Pattern.compile` (no flags, `0`, or `CASE_INSENSITIVE`, `UNICODE_CASE`, `MULTILINE`, `DOTALL`), `Pattern.matches`, `String.matches`, `replaceAll`, `replaceFirst`, `split` or `splitWithDelimiters` with a part that never changes what it matches (`"a|b|a"`, `"[\\w_]"`), that does not do what it looks like (`"a\\bb"`), or that has a shorter form with the same meaning (`"x{1}"`).

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** Remove the part of this regex that never changes what it matches, rewrite the part that does not do what it looks like, or write the shorter form with the same meaning.
- **Exception:** If this is intended, add `{"rule":"pmd/RegexPartDefect","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-removebykeydropsnewervalue"></a>

### `pmd/RemoveByKeyDropsNewerValue`

In main sources: `remove(key)` on a `ConcurrentMap` that deletes a newer value stored under the same key. Two forms. In a lambda of the method that stored the value (`map.put(key, future)` or `putIfAbsent` of a local) and attaches it to that value or captures it (`future.whenComplete((result, error) -> map.remove(key))`). Or in a method of the class that is the map's value type whose name says it ends the value's life (`close*`, `unregister*`, `deregister*`, `release*`, `evict*`, `dispose*`, `cancel*`, `complete*`, `expire*`, `timeout*`, `*fail*`, `disconnect*`, `destroy*`, `on*`), on a map field of an enclosing class declared `ConcurrentMap<K, ThatClass>` (`peersByAddress.remove(address)` inside `Peer`). A stale callback or instance then removes the entry of whoever registered the key later: an active request or a valid connection disappears. Allowed: `map.remove(key, value)` or `map.remove(key, this)`, `computeIfPresent(key, (k, current) -> current == value ? null : current)`. A lambda or method that compares the map entry with the value (`== value`, `== this`, `equals`) is not reported, nor is `remove(key)` outside such a callback or value class, or on a map that is not a `ConcurrentMap` (a `Map` field created as `new ConcurrentHashMap<>()` counts as one). The Kotlin form is not covered.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** Remove only the entry this callback owns: map.remove(key, value) (or map.remove(key, this) inside the value class), or computeIfPresent(key, (k, current) -> current == value ? null : current). By the time this callback runs, another caller may have stored a newer value under the same key, and remove(key) deletes that one: an active request or a valid connection disappears. An exception fits when the key can never be stored again while this callback is pending.
- **Exception:** If this is intended, add `{"rule":"pmd/RemoveByKeyDropsNewerValue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-repeatedcall"></a>

### `pmd/RepeatedCall`

In main sources: a call whose name says it looks something up or works something out (`resolve`, `find`, `lookup`, `search`, `compute`, `calculate`, `derive`, `infer`, `evaluate`, `analyze`, `collect`, `query`, `render`, `normalize` and similar), with arguments that make no calls of their own, made once to test its result (`resolve(key).isPresent()`, `isEmpty()`, `find(key) != null`) and again with the same receiver and arguments in the branch, the right side of `&&` or `||`, or the arms of `?:` that the test guards; and a recursive call repeated with the same arguments in one statement and one branch (`f(n - 1) + f(n - 1)`), in a method that assigns no field and whose name is not a verb that changes state.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This call runs again with the same arguments: once to test the result and once more to use it, or twice in one expression of a recursive method, with nothing in between that could change the answer. Keep the first result in a local and use that (var found = resolve(key); if (found.isPresent()) ...).
- **Exception:** If this is intended, add `{"rule":"pmd/RepeatedCall","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-repeated-call`](typescript-nitpicker.md#eslint-nitpicker-no-repeated-call), [Python counterpart `repeated-call`](python-nitpicker.md#python-rules-repeated-call)

<a id="pmd-repeatedkeyedscan"></a>

### `pmd/RepeatedKeyedScan`

In main sources: inside an enhanced `for` or an iterating lambda, `map.get(key).stream().anyMatch(test)` (also `allMatch`, `noneMatch`, `filter`, and `getOrDefault`, directly or through a local assigned from the lookup) where the key reads the loop element and the test, a lambda or a method reference, reads nothing of it. Every element with the same key repeats the same scan.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This scans the collection looked up by the key of the current element with a test that reads nothing of the element, so every element with the same key repeats the same scan. Work the answer out once per key (before the loop, or kept in a Map by key) and read it here.
- **Exception:** If this is intended, add `{"rule":"pmd/RepeatedKeyedScan","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-repeated-keyed-scan`](typescript-nitpicker.md#eslint-nitpicker-no-repeated-keyed-scan), [Rust counterpart `no-repeated-keyed-scan`](rust-nitpicker.md#rust-rules-no-repeated-keyed-scan)

<a id="pmd-replacewithwrongliteralkind"></a>

### `pmd/ReplaceWithWrongLiteralKind`

In main sources: a call with a string literal that is the wrong kind for the method. `replace(a, b)` where `a` uses a regex construct that means nothing as text: `\d`, `\s`, `\w` and `\b` (and their capitals), `(?`, `.*`, `.+`, `[^`, a character range such as `[0-9]`, or an escaped metacharacter (`"\\s+"`, `"(?<!x)y"`, `"[0-9]+"`, `"\\$\\$"`). Skipped when `b` is a regex class too (a call that rewrites regex text) and when `a` is a single escape such as `"\\."`, `"\\s"` or `"\\$"` (an unescape). `replaceAll` or `replaceFirst` whose pattern is exactly one of `?`, `*`, `+`, `|`, `(`, `[`, `{` or `\`, or a file extension with an unescaped dot, written as a dot, a letter, one to five letters or digits and an optional `$` (`".tmp"`, `".class$"`), or has a metacharacter and a replacement literal with a backslash or a dollar sign that is not an escape or a group reference (`"C:\\temp"` reads as `C:temp`). Also any `replaceAll` or `replaceFirst` whose replacement is or contains `File.separator` outside `Matcher.quoteReplacement`, with a pattern that is not a constant or has a metacharacter (`pkg.replaceAll("\\.", File.separator)`). `replace` looks for the text `\s+` and removes nothing, the unescaped dot matches any character, a lone `?` throws `PatternSyntaxException`, and a backslash in the replacement is an escape, which breaks on Windows. Use `replaceAll` for a regex, `replace` for text (`sql.replace("?", value)`, `pkg.replace('.', File.separatorChar)`) and `Matcher.quoteReplacement` for a replacement. Allowed: plain text patterns for `replace`, regex patterns for `replaceAll`, the lone `.`, `^` and `$` (`replaceAll(".", "*")` masks), escaped replacements (`"\\\\"`, `"\\$"`, `"$1"`), non-literal arguments and `StringBuilder.replace`. A constant pattern with no metacharacter at all (`replaceAll("/", File.separator)`) is reported by `PlainTextRegex` only, which owns that line, and `split` is not read.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** String.replace takes plain text and replaceAll and replaceFirst take a regex, and this call mixes them up. replace("\\s+", "") looks for the three characters \s+ and removes nothing; replaceAll(".tmp", "") treats the dot as any character; replaceAll("?", value) throws PatternSyntaxException; and a File.separator or a backslash or dollar sign in the replacement is read as an escape or a group reference, which breaks on Windows. Use replaceAll for a regex (path.replaceAll("\\s+", "")), replace for text (sql.replace("?", value), file.replace(".tmp", "")), and Matcher.quoteReplacement(File.separator) for a replacement. An exception fits text that really contains the escape characters.
- **Exception:** If this is intended, add `{"rule":"pmd/ReplaceWithWrongLiteralKind","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-replacingcollectionmerge"></a>

### `pmd/ReplacingCollectionMerge`

In main sources: a map whose declared value type is a collection or a map (`Map<String, Set<String>>`), declared outside a loop or an iterating lambda, that gets `putAll(part)` of the loop element (or `putAll(...)` of anything in a `parallelStream().forEach` callback), or `put(entry.getKey(), entry.getValue())` from an `entrySet()` loop (or `source.forEach((key, values) -> target.put(key, values))`) nested in it. A `put` guarded by `containsKey`, `get` or `isEmpty` on the target, and a key built from more than the entry key, are left alone. A key seen in two sources keeps only the collection of the last one, and with a parallel stream which one wins changes from run to run.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This merges maps whose values are collections into one target from more than one source by replacing the whole collection of a key that an earlier source may already have filled, so the values of a key seen twice are lost and the result depends on the order of the sources. Merge the values instead: target.computeIfAbsent(key, k -> new HashSet()).addAll(values), or target.merge(key, values, combine).
- **Exception:** If this is intended, add `{"rule":"pmd/ReplacingCollectionMerge","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-replacing-collection-merge`](typescript-nitpicker.md#eslint-nitpicker-no-replacing-collection-merge), [Rust counterpart `no-replacing-collection-merge`](rust-nitpicker.md#rust-rules-no-replacing-collection-merge)

<a id="pmd-requestthreadlocalnotcleared"></a>

### `pmd/RequestThreadLocalNotCleared`

In main sources: inside a method that runs on a pooled thread (`doFilter` or `doFilterInternal` with three parameters of a `jakarta.servlet.Filter`, `javax.servlet.Filter` or Spring `OncePerRequestFilter`; `preHandle` of a Spring `HandlerInterceptor`; `onMessage` of a JMS or Spring Kafka `MessageListener`; a method annotated `@Scheduled`, `@Async`, `@KafkaListener`, `@RabbitListener`, `@JmsListener` or `@SqsListener`; `run()` or `call()` of a `Runnable` or `Callable` that is not a `Thread` subclass), a `set(value)` on a `ThreadLocal` or `InheritableThreadLocal` read by field name (not a method accessor), or a `MDC.put` / Log4j `ThreadContext.put`, when the same class never clears it: no `remove()` and no `set(null)` on that field name, no call of a `remove`, `clear`, `reset`, `cleanup`, `release`, `restore`, `close`, `detach`, `end` or `pop` method on the class that holds the field, no `MDC.remove` or `ThreadContext.remove` of the same key (keys are compared by value: a string literal, or the literal initializer of a static final String field of the class; a key that cannot be resolved matches any remove), and no `MDC.clear`, `MDC.putCloseable`, `MDC.setContextMap`, `ThreadContext.removeAll`, `clearAll` or `clearMap`. A `set(...)` of the same ThreadLocal inside any `finally` of the class (restoring a saved value), a `put` of the same key inside a `finally`, and `set(null)` count as clearing and are left out. Pooled threads are reused, so the value is still there when the thread runs the next request or task: the next user reads the previous tenant, locale or security context and log lines carry stale keys. Remove it in a `finally` around the work (`chain.doFilter`, the task body), or use `try (var ignored = MDC.putCloseable(key, value))`. Lambdas are not covered yet; a field that main code sets and never removes anywhere is `pmd/ThreadLocalNeverRemoved`.

- **Labels:** bug, reliability, security
- **Scope:** Main sources only.
- **Allowed form:** This code stores a value in a ThreadLocal (set) or in the logging context (MDC.put, ThreadContext.put) on a pooled thread (a servlet filter, an interceptor, a message listener, a @Scheduled or @Async method, a Runnable or Callable), and the class never removes it. Pooled threads are reused, so the value is still there when the thread runs the next request or task: the next user reads the previous tenant, locale or security context, and the log lines of unrelated work carry the old values. Remove the value in a finally block that wraps the work (chain.doFilter, the task body): threadLocal.remove(), MDC.remove(key), a set or put that restores the saved previous value, or use try (var ignored = MDC.putCloseable(key, value)). An exception fits a value that is meant to live as long as the thread and is cleared by another class.
- **Exception:** If this is intended, add `{"rule":"pmd/RequestThreadLocalNotCleared","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-retryintest"></a>

### `pmd/RetryInTest`

In tests: JUnit Pioneer `@RetryingTest`, rerunner-jupiter `@RepeatedIfExceptionsTest`, TestNG `@Test(retryAnalyzer = ...)`, a class, enum or record that implements `IRetryAnalyzer`, a class that extends `RetryAnalyzerCount`, a lambda or method reference typed as `IRetryAnalyzer`, and a `setRetryAnalyzer(...)` call on `ITestAnnotation` (for example in an `IAnnotationTransformer`). The rule matches by resolved type, so an aliased or fully qualified annotation is caught, and any retry annotation is reported (`@RetryingTest(1)` too, and a meta-annotation declared with one, at its use). Each lets a failing test pass on a later attempt. `@RepeatedTest` and Spring `@Repeat` are not retries (every repetition must pass) and stay allowed.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** Remove the retry: a test that passes on a later attempt hides a flaky or racy test. Fix the cause, such as waiting on the condition instead of a fixed delay or isolating shared state.
- **Fix:** With `nitpicker --fix --rule pmd/RetryInTest`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/RetryInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reusableobjectpercall"></a>

### `pmd/ReusableObjectPerCall`

In main sources: an object that is safe to share once built and costly to build, made in a method that runs on every call: `ObjectMapper`, `JsonMapper`, `XmlMapper`, `YAMLMapper` (Jackson 2 and 3, also `JsonMapper.builder()`), `Gson` and `GsonBuilder`, `JAXBContext.newInstance`, `Validation.buildDefaultValidatorFactory()`/`byDefaultProvider()`/`byProvider()` and `DateTimeFormatter.ofPattern` with a constant pattern. A call whose arguments read a parameter or local of the method is not reported (it needs a cache, not a constant). The type list is `languages/java/messages/reuse/reusable-objects.mts`.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** Build this once and reuse it: once built it is safe to share between threads, and building it costs far more than using it. Keep it in a static final constant, a final field set in the constructor, or a @Bean.
- **Fix:** With `nitpicker --fix --rule pmd/ReusableObjectPerCall`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/ReusableObjectPerCall","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-reversedassignablecheck"></a>

### `pmd/ReversedAssignableCheck`

In main sources: `type.isAssignableFrom(Foo.class)` (`type` is not a class literal: a variable, parameter, field or `getClass()`), or Spring or Apache Commons Lang `ClassUtils.isAssignable(type, Foo.class)`, where the branch that runs when the test is true casts a variable or field to `Foo` (the `then` branch of `if (type.isAssignableFrom(Foo.class))`, the `else` branch of a negated test), or an `if (!test)` without `else` that returns, throws, continues or breaks and is followed by such a cast in the same block. The cast operand must be a plain variable (not a call result such as `list.get(0)` and not a local created with `new`), and when the tested type comes from `x.getClass()` it must be `x`. A test with `.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** The operands of this type test are reversed: type.isAssignableFrom(Foo.class) is true only when type is Foo or one of its supertypes, so every subclass of Foo is rejected, yet the code then casts a value to Foo as if the test had passed. Put the type of the value on the argument side: Foo.class.isAssignableFrom(type) (ClassUtils.isAssignable(Foo.class, type) in Spring), or test the value itself with value instanceof Foo or Foo.class.isInstance(value). A test that asks whether a Foo can be injected into a parameter of type type is right as written and has no cast after it.
- **Exception:** If this is intended, add `{"rule":"pmd/ReversedAssignableCheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-scanpercalloverfixedcollection"></a>

### `pmd/ScanPerCallOverFixedCollection`

In main sources: a method whose parameter is looked up by scanning a field collection (or its `values()`, `keySet()`, `entrySet()`) that only constructors and initializers change: `field.stream().filter(e -> ...).findFirst()` or `findAny()`, `anyMatch`, `noneMatch`, or an enhanced `for` that returns from an `if`, where the test compares (`equals`, `equalsIgnoreCase`, `Objects.equals`, `==`) a side reading the element with a side reading a parameter; the method has no overload of the same arity and is called from a loop or iteration lambda of its class, or from three or more places in it. A field set from a literal list (`List.of`, `Arrays.asList`, `Map.ofEntries`, an array initializer) is left alone, and a scan that itself runs in a loop is left to `pmd/LinearLookupInLoop`.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This method scans every element of a field collection for one that matches its parameter, and it runs from a loop or from many call sites while the collection does not change after construction, so each call repeats the whole scan. Build an index once (a Map from the compared value to the element, filled where the field is filled) and look the parameter up in it.
- **Exception:** If this is intended, add `{"rule":"pmd/ScanPerCallOverFixedCollection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-scan-per-call-over-fixed-collection`](typescript-nitpicker.md#eslint-nitpicker-no-scan-per-call-over-fixed-collection)

<a id="pmd-scheduledtaskstopsonfailure"></a>

### `pmd/ScheduledTaskStopsOnFailure`

In main sources: a statement `scheduleAtFixedRate(...)` or `scheduleWithFixedDelay(...)` on a `ScheduledExecutorService` (returned future not kept) whose task is a lambda, an anonymous `Runnable` (its `run` method) or `this::method` resolved to one no-argument method of the class, when the task body has no catch of `Exception`, `RuntimeException` or `Throwable` and directly calls, outside any try that has a catch clause, a method on a receiver typed as a Spring Data `Repository`, `EntityManager`, `JdbcOperations`, `NamedParameterJdbcOperations`, `RestOperations`, `RestClient`, JMS `JMSContext`, `JMSProducer` or `JMSConsumer`, Kafka `Producer` or `Consumer`, or `block()` on a `WebClient` chain. Only calls made by the task itself count: calls inside a nested lambda or anonymous class (handed to another executor) are left out, as are types whose failures are checked exceptions (JDBC, sockets, `Files`, `HttpClient`), which the task must already catch. Calls hidden behind another method of the class, `TaskScheduler` and `@Scheduled` are left out. After one failed run the executor suppresses every later run and keeps the exception in a future nobody reads, so a heartbeat, refresh or cleanup silently stops and nothing is logged. Wrap the whole body in a try with `catch (RuntimeException e)` that logs it.

- **Labels:** bug, reliability, async
- **Scope:** Main sources only.
- **Allowed form:** This task is scheduled on a ScheduledExecutorService with scheduleAtFixedRate or scheduleWithFixedDelay and its body does I/O (a repository, database, REST or messaging call) without catching Exception, RuntimeException or Throwable. When one run throws, the executor suppresses every later run and keeps the exception in a ScheduledFuture nobody reads, so nothing is logged and the task silently stops until the process restarts. A failing database or remote call is a matter of time. Wrap the whole body in a try block with catch (RuntimeException e) that logs the failure, so the next run still happens. An exception fits a task that must stop on its first failure, in which case keep the returned future and handle its failure.
- **Exception:** If this is intended, add `{"rule":"pmd/ScheduledTaskStopsOnFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-secretdigestequals"></a>

### `pmd/SecretDigestEquals`

In main sources: `equals` or `contentEquals` (or `Arrays.equals`) where one operand is the result of `PasswordEncoder.encode` or `Mac.doFinal`, or of `MessageDigest.digest` or a call named `hash...`, `digest...`, `hmac...`, `crypt...`, `sha1...`, `sha256...`, `md5...` or `computeHash`, `calculateDigest`, `createHmac` and the like (directly, wrapped once in `new String(...)`, or through a never reassigned local). For the digest forms the other operand must also be named exactly like a secret: its whole name ends in `password`, `passwd`, `passphrase`, `secret`, `signature`, `hmac`, `crypted` or `apiKey`, optionally followed by `Hash`, `Digest` or `Value` (so `storedPasswordHash` counts, `passwordHint`, `pageToken` and `credentialsId` do not). A salted encoder never reproduces the stored hash from `encode`, so use `passwordEncoder.matches(raw, stored)`. Digests, MACs and `crypt(raw, salt)` results compared with `equals` leak timing, so use `MessageDigest.isEqual(expected, actual)`. Digests of public data (file checksums, cache keys) and `==` are not reported.

- **Labels:** bug, security
- **Scope:** Main sources only.
- **Allowed form:** A password hash or secret digest is compared with equals. PasswordEncoder.encode of a salted encoder (bcrypt, PBKDF2, Argon2) picks a new salt on every call, so its result never equals the stored value: use passwordEncoder.matches(raw, stored). Any other digest, HMAC or crypt(raw, salt) result compared with equals stops at the first differing character and leaks timing: use MessageDigest.isEqual(expected.getBytes(UTF_8), actual.getBytes(UTF_8)). Compare checksums of public data (a file hash, a cache key) with equals.
- **Exception:** If this is intended, add `{"rule":"pmd/SecretDigestEquals","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-secretinlog"></a>

### `pmd/SecretInLog`

In main sources: a secret-named variable, field or getter (`user.getPassword()`) passed to a log call (`log`, `logger` or a field of an SLF4J, Log4j, `java.util.logging`, Commons Logging or JBoss logger type, also the fluent `atInfo` family), `System.out` or `System.err` `print`, `println`, `printf` or `format`, SLF4J `addKeyValue`, `MDC.put` or an exception message (`new IllegalStateException("..." + password)`), directly, in a `+`, a conditional, a cast, `String.valueOf` or `.toString()`, or as an environment read of such a name (`System.getenv("API_TOKEN")`). `hasToken`, a `SCREAMING_CASE` constant, `token.length()` and a masking call are fine. Log that the secret is set, or a masked tail.

- **Labels:** security
- **Scope:** Main sources only.
- **Allowed form:** Log that the secret is set, or a masked tail, instead of the secret itself.
- **Exception:** If this is intended, add `{"rule":"pmd/SecretInLog","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-selfbuiltclient"></a>

### `pmd/SelfBuiltClient`

In main sources: a Spring `@Component`, `@Service`, `@Repository`, `@Controller` or `@RestController` class that builds an outbound client (OkHttp, the JDK or Apache HTTP client, a Kafka producer or consumer, a Hikari, Jedis, Lettuce or Mongo client, an S3, SQS, SNS or DynamoDB client) with `new`, a `builder`, or a `new...` or `create...` factory, and keeps it in an instance field, unconditionally in a constructor or in a `@PostConstruct` method. A class of the project counts as such a client when it keeps one that it builds itself, in a field or a constructor, directly, through a superclass or through another such class, also when built through its static factory method; the message names that class. Only what the used constructor does counts: a setter on that class does not lift the finding, and a class that is handed the client, or builds it only under a condition, does not count. Silent too when the client is then passed to that class through its setter, and when `HandBuiltBean` already reports the copy. Silent when the class takes that client, an interface of it or its pool or factory configuration, or hands it out; for a field Spring or Lombok can fill; for factory and configuration classes and wrappers named after the client; and for Spring's own HTTP clients.

- **Labels:** maintainability
- **Scope:** Main sources: Spring stereotype classes.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Take the client as a constructor parameter: one built inside the class cannot be replaced by a test or configured by the application.
- **Exception:** If this is intended, add `{"rule":"pmd/SelfBuiltClient","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-serverorcontainerpertest"></a>

### `pmd/ServerOrContainerPerTest`

In tests: a non-static Testcontainers `@Container` field or `@RegisterExtension` `WireMockExtension` outside a `@TestInstance(PER_CLASS)` class; a JUnit 4 `@Rule` field that is a container, a WireMock server, an OkHttp `MockWebServer`, an `EmbeddedKafkaRule` or a `MockServerRule`; and a start in `@BeforeEach`, `@Before` or `@BeforeMethod` (or in a method of the class that one calls) of a Testcontainers container, a WireMock, OkHttp `MockWebServer`, JDK `HttpServer`, Jetty, Tomcat, Undertow, Javalin or embedded Redis server, `SpringApplication.run`, an `EmbeddedKafkaBroker`, MockServer's `startClientAndServer`, `ProcessBuilder.start` or `Runtime.exec`, on an object made for each test. The same start in two or more test methods of one class is reported too.

- **Labels:** tests, performance
- **Scope:** Test sources only.
- **Allowed form:** Do not start a container, server or process for each test: a non-static @Container field, a @Rule or an instance @RegisterExtension of one, a start in @BeforeEach, @Before or @BeforeMethod (or a method of the class it calls) on an object made for each test, or the same start in two or more tests of a class. Start it once (a static @Container, a @ClassRule, a static @RegisterExtension or @BeforeAll) and reset its state between tests, or test the logic against an in-memory implementation and keep the real transport for transport tests. An exception fits only when each test needs a fresh instance. A Spring application that the same method starts with WebApplicationType.NONE (or web-application-type=none) starts no server and is not reported.
- **Exception:** If this is intended, add `{"rule":"pmd/ServerOrContainerPerTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-serviceconstraintsnotvalidated"></a>

### `pmd/ServiceConstraintsNotValidated`

In main sources: a `@Service`, `@Component` or `@Repository` class with a method that is not private or static whose parameter carries a `jakarta.validation`, `javax.validation` or Hibernate Validator constraint, with no `@Validated` on the class, what it extends or implements. A lone `@NotNull` is not reported (often documentation); with `@Valid` it is. Not reported: abstract classes, controllers, `@Override` methods (an override may not add constraints), a parameter the method tests in an `if` or `?:` or passes to a `require`, `assert`, `validate`, `verify`, `check` or `Validator`/`Assert`/`Preconditions` call, a file that calls `validate` itself or names JAX-RS, Spring Shell, Hilla or `DubboService`, and a whole run whose main sources name `MethodValidationInterceptor`, `setValidatedAnnotationType`, `ExecutableValidator` or `forExecutables` or extend `MethodValidationPostProcessor`.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Add @Validated to the class. Spring validates the arguments of a bean method only for a @Validated bean, so without it these constraints are never checked.
- **Exception:** If this is intended, add `{"rule":"pmd/ServiceConstraintsNotValidated","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-servicelocatorlookup"></a>

### `pmd/ServiceLocatorLookup`

In main sources: a dependency looked up from a container where it is used, as a call or a method reference (`injector::getInstance`): Guice `Injector.getInstance`, `getProvider`, `getBinding` and `getExistingBinding`; CDI `CDI.current()` and `select` on a `CDI`, `BeanManager.getReference`, `getInjectableReference` and `createInstance`; JNDI `Context.lookup` and `lookupLink` (`InitialContext` included) and Spring's `JndiTemplate.lookup` and `JndiLocatorDelegate.lookup`.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** Take the dependency as a constructor parameter (a Provider or Instance parameter when it is optional or created per use) instead of looking it up from a Guice Injector, CDI, a BeanManager or a JNDI context where it is used: the lookup hides what the class needs. The main method, the configure method of a Guice Module, @Provides and @Produces methods, @Bean methods of a @Configuration class and CDI extensions may look dependencies up.
- **Exception:** If this is intended, add `{"rule":"pmd/ServiceLocatorLookup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-sharedstatefulhelperfield"></a>

### `pmd/SharedStatefulHelperField`

In main sources: a `static` field, or a field of a Spring singleton bean (`@Component`, `@Service`, `@Repository`, `@Controller`, `@RestController`, `@Singleton`, not scoped with `@Scope`, `@RequestScope` or `@SessionScope`), whose declared type is `DateFormat` (`SimpleDateFormat`), `NumberFormat` (`DecimalFormat`), `Calendar`, `Matcher`, `Cipher`, `Mac`, `Deflater`, `Inflater`, `CRC32`, Spring's `BeanWrapper` or Google's `ExponentialBackOff`/`BackOff`. These keep state between calls, so concurrent use corrupts results. Use `DateTimeFormatter`, a `Pattern` constant with a matcher per call, a per-call instance or a `ThreadLocal`. Allowed: a `private` field that is never used (left to other rules) or only used inside `synchronized` (a block or a method). Also allowed: a field whose every use is `clone()` (a prototype) or an argument of `getTimestamp`, `getDate`, `getTime`, `setTimestamp`, `setDate`, `setTime` (a calendar passed as a time zone), and a field assigned from a method or constructor parameter (injected). `MessageDigest` is covered by `pmd/AvoidMessageDigestField`.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** This field keeps a stateful helper (SimpleDateFormat, DateFormat, NumberFormat, Calendar, Matcher, Cipher, Mac, Deflater, Inflater, CRC32, BeanWrapper, ExponentialBackOff) in a static field or in a singleton bean, so every thread shares one instance. These types keep state between calls, so concurrent use gives wrong dates, wrong matches or the retry state of one caller shared with everyone. Use an immutable replacement (DateTimeFormatter, a Pattern constant with pattern.matcher(text) per call), create the instance per call (new ExponentialBackOff.Builder().build() in a method), or hold it in a ThreadLocal. An exception fits a field that is only used inside synchronized on one lock.
- **Exception:** If this is intended, add `{"rule":"pmd/SharedStatefulHelperField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-sharedtemppathintest"></a>

### `pmd/SharedTempPathInTest`

In tests: a temp path every run builds the same way that the test writes, deletes or hands to a process. The path is a `java.io.File`, `Path.of`, `Paths.get`, `resolve` or string concatenation rooted at `System.getProperty("java.io.tmpdir")`, commons-io `FileUtils.getTempDirectory()` or a `/tmp/...` literal (directly or through a local variable or `final` field holding one), and its other parts are literals, `final` constants or `ProcessHandle.current().pid()`; a parameter of the method that returns it counts only next to the process id. It is reported when it reaches `Files.write`, `writeString`, `createDirectories`, `createFile`, `copy` (as its target), `move`, `delete`, `deleteIfExists` and the other `Files` writes (as the path argument, not the written content), `File.mkdir(s)`, `createNewFile`, `delete`, `deleteOnExit`, `renameTo`, a `FileOutputStream`, `FileWriter`, `PrintWriter`, `PrintStream` or `RandomAccessFile`, commons-io writes, a `ProcessBuilder` or `Runtime.exec`, directly, through `toFile()`/`toPath()`/`getPath()`, through a variable or field, or through a method of the class that returns it. Not flagged: a name with a random part or a counter (`UUID.randomUUID()`, `incrementAndGet()`), a `@TempDir` directory, `Files.createTempFile`/`createTempDirectory` and their directory argument, and a path that is only read or checked (a missing file).

- **Labels:** tests, reliability
- **Scope:** Test sources only.
- **Allowed form:** This test writes, deletes or hands to a process a temp path that every run builds the same way: a fixed name under java.io.tmpdir or /tmp, or one whose only varying part is the process id. Tests that run at the same time (JUnit parallel execution, forked test JVMs, a second build) then share the file, and one overwrites or deletes the file the other uses. Write inside a @TempDir directory, or create the file with Files.createTempFile or Files.createTempDirectory.
- **Exception:** If this is intended, add `{"rule":"pmd/SharedTempPathInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-sharedteststate"></a>

### `pmd/SharedTestState`

In tests: a change to a field that all tests of the class share: an assignment, `++`, `--` or compound assignment of a static non-final field; an element write of a static array; or a mutating call (`add`, `put`, `remove`, `clear`, `merge`, `append`, `incrementAndGet` and the like) on a static collection, map, `StringBuilder`, array or atomic. In a class with `@TestInstance(PER_CLASS)`, or a TestNG class (one instance runs all its tests), instance fields count too. It is reported in a test method, a per-test hook (`@BeforeEach`, `@AfterEach`, `@Before`, `@After`, `@BeforeMethod`, `@AfterMethod`) and a method of the class the tests call. Not reported: a field that a per-test hook (or a method of the class it calls) assigns or resets (`clear()`, `set(...)`, `reset()`, `setLength(...)`), writes in `@BeforeAll`, `@BeforeClass` and the other once-per-class hooks (and in a method only they call), constructors and initializers, and annotated fields (`@Mock`, `@TempDir`, `@Container`, which a framework sets).

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** All tests of this class share this field, and this test changes it, so a test passes or fails depending on the tests that ran before it. Shared fields are static ones, and every field of a class with @TestInstance(PER_CLASS) or of a TestNG class (one instance runs all its tests). Create the state in the test, or assign it (or clear() it) in @BeforeEach, @Before or @BeforeMethod so every test starts from the same value. State built once in @BeforeAll that the tests only read is fine, and so is a hook or reset helper (reset\*, clear\*, init\*, setUp\*) that stores the same constants every time.
- **Exception:** If this is intended, add `{"rule":"pmd/SharedTestState","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-shrinkingworklistjoin"></a>

### `pmd/ShrinkingWorklistJoin`

In main sources: a `while` worklist loop (`poll`, `pop`, `removeFirst` and similar on a queue) that adds a successor back when a join into its stored state changed (`input.get(next).addAll(out)`, or a `join`, `merge`, `union`, `meet` or `widen` call on `state.get(next)`), while the loop, or a method of the class it calls with the state, removes facts from a copy of the state depending on the facts it holds (`removeIf`, `retainAll`, `clear`, or `remove`/`removeAll` of a value taken from the copy or the state). A join never takes back what an earlier pass sent along the same edge, so the stored input keeps an old, stronger fact. A fixed kill set taken from the block (`out.removeAll(block.assigned())`) is monotone and not reported. Allowed: keep the last output per edge and recompute the input from all of them, or a transfer that only adds.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This worklist pass joins the output of each block into the stored input of its successor (input.get(next).addAll(out)), but the transfer removes facts from a copy of the state depending on the facts it holds (removeIf, retainAll, clear, or remove and removeAll of values taken from the state). A join never takes back what an earlier pass sent along the same edge, so the successor keeps an old, stronger fact after the loop comes round with a weaker one, and the pass reports results that are not true. Store the last output per edge and recompute the input of a block from all of them whenever one changes, or make the transfer only add facts.
- **Exception:** If this is intended, add `{"rule":"pmd/ShrinkingWorklistJoin","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-shrinking-worklist-join`](typescript-nitpicker.md#eslint-nitpicker-no-shrinking-worklist-join), [Rust counterpart `no-shrinking-worklist-join`](rust-nitpicker.md#rust-rules-no-shrinking-worklist-join)

<a id="pmd-siblingvaluepassed"></a>

### `pmd/SiblingValuePassed`

In main sources: a one-argument call on a receiver (`config.tableName(timeColumn)`, `m.setContentEncoding(ct)`; builder form `x(v)` or `setX(v)`) in a method that is not an `@Override`, whose argument is a plain variable with a different name, while a parameter or local named for the property (`tableName`) is declared in that method and never read; and a call of three or more plain variables that passes one numbered variable twice (`onException(type1, type2, type2)`) while another variable of the same family (`type3`) is declared in the method, not passed and never read. The value of a sibling property fills the slot, a copy-paste slip that compiles. Pass the matching variable. Allowed: matching names, an override whose signature is fixed by an interface (the unused parameter is deliberate there), a family member that is read elsewhere. Getter-to-setter copies (`setX(source.getY())`) are not read, because the engine cannot tell a renaming copy from a slip.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** A value that belongs to another property fills this slot: the call sets one property from a variable named for a different one while a variable named for this property is never read, or an argument is repeated while its numbered sibling is left out. This is a copy-paste slip that compiles and shows up only at runtime. Pass the matching value (config.timeColumn(timeColumn), onException(type1, type2, type3)). An exception fits a converter that renames on purpose.
- **Exception:** If this is intended, add `{"rule":"pmd/SiblingValuePassed","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-signaturedeclarethrowsexception"></a>

### `pmd/SignatureDeclareThrowsException`

Declare the checked exceptions the method throws (IOException, SQLException or a project exception), not Exception or Throwable.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/SignatureDeclareThrowsException","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-singularandpluralmember"></a>

### `pmd/SingularAndPluralMember`

In main sources: two members named `tag` and `tags` (`-s`, `-es`, `y`/`ies` and irregular plurals such as `child`/`children`) where the plural is a `List`, `Set`, `Collection`, `Iterable` or array of the singular's type, in a record, a `@ConfigurationProperties` class or a class nested in one, a data class (Lombok `@Value`, `@Data`, `@Builder` or `@SuperBuilder`, Jackson annotations on the class, its fields or constructors, or only getters, setters, `equals`, `hashCode` and `toString`; JPA entities and Spring stereotypes excluded), or two `@Nullable` parameters of a public method or constructor of a public type.

- **Labels:** style
- **Scope:** Main sources only.
- **Allowed form:** A member and its plural (tag and tags) are two ways to pass the same data. Keep the plural and pass one item as a one-element list.
- **Exception:** If this is intended, add `{"rule":"pmd/SingularAndPluralMember","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-sneakythrows"></a>

### `pmd/SneakyThrows`

Declare the checked exception or wrap it in a specific unchecked exception. @SneakyThrows hides it from callers.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/SneakyThrows","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-sortedrangescan"></a>

### `pmd/SortedRangeScan`

In main sources: an enhanced `for` over a `SortedSet` or `NavigableSet` (also the `keySet()`, `navigableKeySet()` or `entrySet()` of a `SortedMap`) whose body is only an `if` that compares the element itself (or `entry.getKey()`) with a lower and an upper bound (`x >= low && x <= high`) and returns or breaks on the first hit. The loop walks every element below the range.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This loop walks a sorted set or map from the start only to find the first element between a lower and an upper bound, which costs one step per element below the range. Ask the sorted collection for the range instead: subSet(low, true, high, true), tailSet(low) or ceiling(low) on a NavigableSet, subMap or ceilingKey on a NavigableMap, all logarithmic.
- **Exception:** If this is intended, add `{"rule":"pmd/SortedRangeScan","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-sortforextreme"></a>

### `pmd/SortForExtreme`

In main sources: a `Stream` that is `sorted(...)` and then `findFirst()`, or collected with `toList()` or `collect(...)` and then `get(0)`, `getFirst()` or `getLast()`. `min(comparator)` and `max(comparator)` take one pass.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This stream is sorted only to take its first or last element, which costs a full sort. Take it in one pass with min(comparator) or max(comparator) on the stream, or Collections.min and Collections.max on a collection. An exception fits only for a stream that always stays a handful of items.
- **Fix:** With `nitpicker --fix --rule pmd/SortForExtreme`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/SortForExtreme","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springannotationbeforeproxy"></a>

### `pmd/SpringAnnotationBeforeProxy`

Move this work to an @EventListener(ApplicationReadyEvent.class) method or an ApplicationRunner, where the annotation applies: @PostConstruct, afterPropertiesSet and a @Bean initMethod run on the raw bean before Spring wraps it in its proxy, so @Transactional, @Async, @Cacheable, @CachePut, @CacheEvict, @Retryable and @PreAuthorize do nothing on them.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringAnnotationBeforeProxy","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springasyncexecutor"></a>

### `pmd/SpringAsyncExecutor`

Name a bounded executor bean, @Async("executorName"), and return CompletableFuture when the caller needs the outcome. A void method never hands its failure to the caller: it goes to the AsyncUncaughtExceptionHandler, which logs it by default.

- **Labels:** reliability, spring, async
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Name a bounded executor bean, @Async("executorName"), and return CompletableFuture when the caller needs the outcome. A function that returns Unit never hands its failure to the caller: it goes to the AsyncUncaughtExceptionHandler, which logs it by default.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringAsyncExecutor","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springbeancollectionstate"></a>

### `pmd/SpringBeanCollectionState`

Fill a plain collection of a shared singleton bean only at startup (the constructor, @PostConstruct, afterPropertiesSet, an injection method or a start-up runner) and keep it as Map.copyOf or List.copyOf, or use a ConcurrentHashMap or a cache (@Cacheable). Changed after startup, request threads would write to it at once.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Fill a plain collection of a shared singleton bean only at startup (the constructor, an init block, @PostConstruct or afterPropertiesSet) and keep it read-only (toMap(), toList()), or use a ConcurrentHashMap or a cache (@Cacheable). Changed after startup, request threads would write to it at once.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringBeanCollectionState","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springcachekeyomitsparameter"></a>

### `pmd/SpringCacheKeyOmitsParameter`

Name every parameter this method reads in its @Cacheable key (both #customerId and #status, not only #customerId), or drop the key attribute so all parameters form the key: calls that differ only in a parameter the key leaves out share one cache entry, and the second caller gets the result cached for the first.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringCacheKeyOmitsParameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springcachewriteintransaction"></a>

### `pmd/SpringCacheWriteInTransaction`

Write the cache after the commit (in a TransactionSynchronization afterCommit callback, a @TransactionalEventListener, or the caller once the transactional call returns), or make the cache manager transaction-aware (TransactionAwareCacheManagerProxy, or transactionAware() on its builder). Written inside the transaction, the cache keeps a value that a rollback undoes, and an early evict lets a concurrent reader put the old value back.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write the cache after the commit (in a TransactionSynchronization afterCommit callback, a @TransactionalEventListener, or the caller once the transactional call returns), or make the cache manager transaction-aware (TransactionAwareCacheManagerProxy, or transactionAware() on its builder). Written inside the transaction, the cache keeps a value that a rollback undoes, and an early evict lets a concurrent reader put the old value back.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringCacheWriteInTransaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springcomposedmapping"></a>

### `pmd/SpringComposedMapping`

Use @GetMapping, @PostMapping, @PutMapping, @PatchMapping or @DeleteMapping on methods, one per HTTP verb. A method-level @RequestMapping without a single method accepts every verb it lists, or all of them, so a state-changing handler also answers GET. @RequestMapping belongs only on the class, for the path prefix.

- **Labels:** style, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Message in Kotlin:** Use @GetMapping, @PostMapping, @PutMapping, @PatchMapping or @DeleteMapping on functions, one per HTTP verb. A function-level @RequestMapping without a single method accepts every verb it lists, or all of them, so a state-changing handler also answers GET. @RequestMapping belongs only on the class, for the path prefix.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringComposedMapping","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springconstructorinjection"></a>

### `pmd/SpringConstructorInjection`

Inject through the constructor into private final fields. Do not put @Autowired, @Inject, @Resource or @Value on fields or setters. On a static member Spring skips them and only logs it, so the value never arrives.

- **Labels:** maintainability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Fix:** With `nitpicker --fix --rule pmd/SpringConstructorInjection`: `--fix` alone skips the rewrite, because it needs a review.
- **Message in Kotlin:** Inject through the primary constructor into private val properties. Do not put @Autowired, @Inject, @Resource or @Value on properties, lateinit vars or setter functions, and drop @Autowired from the only constructor. In a companion object Spring skips them and only logs it, so the value never arrives.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringConstructorInjection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springcorswildcard"></a>

### `pmd/SpringCorsWildcard`

List the allowed origins from configuration instead of "\*" when credentials are allowed; any site could then call this API as the signed-in user.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** List the allowed origins from configuration instead of "\*" when credentials are allowed; any site could then call this API as the signed-in user.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringCorsWildcard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springcsrfdisabled"></a>

### `pmd/SpringCsrfDisabled`

Keep CSRF protection on for session-based security. Turn it off only for a stateless API, in the same filter chain: SessionCreationPolicy.STATELESS or a NullSecurityContextRepository on servlet security, NoOpServerSecurityContextRepository on WebFlux, or oauth2ResourceServer with jwt, opaqueToken or authenticationManagerResolver and every login form disabled.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Keep CSRF protection on for session-based security. Turn it off only for a stateless API, in the same filter chain: SessionCreationPolicy.STATELESS or a NullSecurityContextRepository on servlet security, NoOpServerSecurityContextRepository on WebFlux, or oauth2ResourceServer with jwt, opaqueToken or authenticationManagerResolver and every login form disabled.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringCsrfDisabled","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatabatchofone"></a>

### `pmd/SpringDataBatchOfOne`

Collect the entities of the whole loop and call saveAll or deleteAll once. Calling it with a one-element list on each iteration is still one write per entity.

- **Labels:** performance, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Fix:** With `nitpicker --fix --rule pmd/SpringDataBatchOfOne`: `--fix` alone skips the rewrite, because it needs a review.
- **Message in Kotlin:** Collect the entities of the whole loop and call saveAll or deleteAll once. Calling it with a one-element list on each iteration is still one write per entity.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataBatchOfOne","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdataderivedquery"></a>

### `pmd/SpringDataDerivedQuery`

Write this repository method with @Query (JPQL in a text block for JPA), naming the entity and every condition, instead of a query derived from the method name.

- **Labels:** maintainability, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write this repository function with @Query (JPQL in a raw string for JPA), naming the entity and every condition, instead of a query derived from the function name.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataDerivedQuery","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatafilterinquery"></a>

### `pmd/SpringDataFilterInQuery`

Move the filter, count, sort or total into the query instead of doing it on the loaded rows: a where clause or an exists query for a filter, a count or exists query for a size or emptiness check, order by or a Sort argument for a sort, and an aggregate @Query (sum, max, group by) for a total.

- **Labels:** performance, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** See the guide: [TypeScript and JavaScript counterpart `nitpicker/no-in-memory-query`](typescript-nitpicker.md#eslint-nitpicker-no-in-memory-query).
- **Message in Kotlin:** Move the filter, count, sort or total into the query instead of doing it on the loaded rows: a where clause or an exists query for a filter, a count or exists query for a size or emptiness check, order by or a Sort argument for a sort, and an aggregate @Query (sum, max, group by) for a total.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataFilterInQuery","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-in-memory-query`](typescript-nitpicker.md#eslint-nitpicker-no-in-memory-query), [Python counterpart `in-memory-query`](python-nitpicker.md#python-rules-in-memory-query)

<a id="pmd-springdatamodifyingquery"></a>

### `pmd/SpringDataModifyingQuery`

Write @Modifying(clearAutomatically = true, flushAutomatically = true), so pending changes are flushed first and no stale entities stay in the persistence context.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write @Modifying(clearAutomatically = true, flushAutomatically = true), so pending changes are flushed first and no stale entities stay in the persistence context.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataModifyingQuery","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatanamedparameters"></a>

### `pmd/SpringDataNamedParameters`

Bind query parameters by name (:email), not by position (?1); positions break silently when parameters are reordered.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Bind query parameters by name (:email), not by position (?1); positions break silently when parameters are reordered.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataNamedParameters","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatanativequery"></a>

### `pmd/SpringDataNativeQuery`

Write the query in JPQL; native SQL is not checked at startup. If this one needs SQL, mark this method with @SuppressWarnings("PMD.SpringDataNativeQuery"), the only inline suppression nitpicker accepts.

- **Labels:** maintainability, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write the query in JPQL; native SQL is not checked at startup. If this one needs SQL, mark this function with @Suppress("PMD.SpringDataNativeQuery"), the only inline suppression nitpicker accepts.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataNativeQuery","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatanoflush"></a>

### `pmd/SpringDataNoFlush`

Let the transaction write changes at commit and remove this flush; in a batch loop, flush and then call entityManager.clear() every N entities. Any other early flush defeats JDBC batching and hides ordering bugs.

- **Labels:** performance, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Let the transaction write changes at commit and remove this flush; in a batch loop, flush and then call entityManager.clear() every N entities. Any other early flush defeats JDBC batching and hides ordering bugs.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataNoFlush","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatanosaveinloop"></a>

### `pmd/SpringDataNoSaveInLoop`

Collect the entities and call saveAll or deleteAll once, instead of saving or deleting one entity per loop iteration.

- **Labels:** performance, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Fix:** With `nitpicker --fix --rule pmd/SpringDataNoSaveInLoop`: `--fix` alone skips the rewrite, because it needs a review.
- **Message in Kotlin:** Collect the entities and call saveAll or deleteAll once, instead of saving or deleting one entity per loop iteration.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataNoSaveInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdataquerytextblock"></a>

### `pmd/SpringDataQueryTextBlock`

Write a multi-part query as one text block (""") instead of joining strings with +.

- **Labels:** style, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write a multi-part query as one raw string (""") instead of joining strings with +, plus() or string templates.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataQueryTextBlock","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatarowwriteinloop"></a>

### `pmd/SpringDataRowWriteInLoop`

Write one set-based @Query that takes the whole list, for example where id in :ids, and call it once after the loop instead of one repository update or delete per iteration.

- **Labels:** performance, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write one set-based @Query that takes the whole list, for example where id in :ids, and call it once after the loop instead of one repository update or delete per iteration.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataRowWriteInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatasaveinloophelper"></a>

### `pmd/SpringDataSaveInLoopHelper`

Collect the entities and call saveAll or deleteAll once after the loop; when rows must fail one by one, call saveAll per batch and handle the error per batch. This loop calls a method of this class that saves or deletes one entity, so it still writes once per iteration.

- **Labels:** performance, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Collect the entities and call saveAll or deleteAll once after the loop; when rows must fail one by one, call saveAll per batch and handle the error per batch. This loop calls a function of this class that saves or deletes one entity, so it still writes once per iteration.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataSaveInLoopHelper","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springdatawritewithouttransaction"></a>

### `pmd/SpringDataWriteWithoutTransaction`

Put @Transactional on this repository method, or on the repository interface. Spring Data opens a transaction only for the CRUD methods a repository inherits, so a declared @Modifying query or derived delete fails with TransactionRequiredException whenever its caller has no transaction.

- **Labels:** reliability, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Put @Transactional on this repository function, or on the repository interface. Spring Data opens a transaction only for the CRUD functions a repository inherits, so a declared @Modifying query or derived delete fails with TransactionRequiredException whenever its caller has no transaction.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringDataWriteWithoutTransaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springhardcodeduser"></a>

### `pmd/SpringHardcodedUser`

Load users from a UserDetailsService backed by the database, with passwords hashed by the delegating encoder. Do not put a user password in source code.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Load users from a UserDetailsService backed by the database, with passwords hashed by the delegating encoder. Do not put a user password in source code.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringHardcodedUser","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springhttpclientpercall"></a>

### `pmd/SpringHttpClientPerCall`

Build the HTTP client once, from the injected RestClient.Builder or RestTemplateBuilder, and keep it in a final field or a @Bean. A client built in each call throws away its connection pool.

- **Labels:** performance, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** See the guide: [Rust counterpart `no-http-client-per-call`](rust-nitpicker.md#rust-rules-no-http-client-per-call).
- **Message in Kotlin:** Build the HTTP client once, from the injected RestClient.Builder or RestTemplateBuilder, and keep it in a private val or a @Bean. A client built in each call throws away its connection pool.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringHttpClientPerCall","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust counterpart `no-http-client-per-call`](rust-nitpicker.md#rust-rules-no-http-client-per-call)

<a id="pmd-springhttpclienttimeouts"></a>

### `pmd/SpringHttpClientTimeouts`

Build this HTTP client with connect and read timeouts, from the injected RestClient.Builder or RestTemplateBuilder (spring.http.client.\* properties), with a request factory or connector that sets them, or with connectTimeout and readTimeout on the builder; give a Reactor Netty HttpClient a responseTimeout. A client without timeouts waits forever for a slow server.

- **Labels:** reliability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Build this HTTP client with connect and read timeouts, from the injected RestClient.Builder or RestTemplateBuilder (spring.http.client.\* properties), with a request factory or connector that sets them, or with connectTimeout and readTimeout on the builder; give a Reactor Netty HttpClient a responseTimeout. A client without timeouts waits forever for a slow server.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringHttpClientTimeouts","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springimmutablebeans"></a>

### `pmd/SpringImmutableBeans`

Make this field of a bean final, static fields too. Beans are shared singletons, so keep per-call state in locals.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Make this property of a bean a val. Beans are shared singletons, so keep per-call state in locals.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringImmutableBeans","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springliteconfiguration"></a>

### `pmd/SpringLiteConfiguration`

Write @Configuration(proxyBeanMethods = false) and take dependencies as @Bean method parameters instead of calling other @Bean methods.

- **Labels:** performance, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write @Configuration(proxyBeanMethods = false) and take dependencies as @Bean function parameters instead of calling other @Bean functions.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringLiteConfiguration","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springlocalcachewriteintransaction"></a>

### `pmd/SpringLocalCacheWriteInTransaction`

Write this in-memory cache or memo map after the commit (in a TransactionSynchronization afterCommit callback, a @TransactionalEventListener, or the caller once the transactional call returns). Written inside the transaction, it keeps a value or a generated id that a rollback undoes, and other threads read it until it expires.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Write this in-memory cache or memo map after the commit (in a TransactionSynchronization afterCommit callback, a @TransactionalEventListener, or the caller once the transactional call returns). Written inside the transaction, it keeps a value or a generated id that a rollback undoes, and other threads read it until it expires.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringLocalCacheWriteInTransaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springlockreleasedbeforecommit"></a>

### `pmd/SpringLockReleasedBeforeCommit`

Move the lock to a caller around the transactional call, or lock in the database with @Version or a @Lock(PESSIMISTIC_WRITE) query, instead of synchronized on this @Transactional method: the monitor is released when the method returns and the proxy commits after that, so a second thread can take the lock and still read the rows from before the commit.

- **Labels:** bug, spring, persistence, async
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringLockReleasedBeforeCommit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springmultiwritewithouttransaction"></a>

### `pmd/SpringMultiWriteWithoutTransaction`

Put @Transactional on this method, or run its writes inside TransactionTemplate.execute. It writes to the database more than once outside a transaction, so when a later write fails the earlier ones stay committed.

- **Labels:** reliability, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Put @Transactional on this function, or run its writes inside transactionTemplate.execute { }. It writes to the database more than once outside a transaction, so when a later write fails the earlier ones stay committed.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringMultiWriteWithoutTransaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnocomponentscan"></a>

### `pmd/SpringNoComponentScan`

Put the @SpringBootApplication class in the top package and let it scan its own packages; do not add @ComponentScan or scanBasePackages.

- **Labels:** maintainability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Put the @SpringBootApplication class in the top package and let it scan its own packages; do not add @ComponentScan or scanBasePackages.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoComponentScan","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnocrossorigin"></a>

### `pmd/SpringNoCrossOrigin`

Configure CORS once, in a CorsConfigurationSource bean with origins from configuration, instead of @CrossOrigin on controllers.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Configure CORS once, in a CorsConfigurationSource bean with origins from configuration, instead of @CrossOrigin on controllers.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoCrossOrigin","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnoerrorleak"></a>

### `pmd/SpringNoErrorLeak`

Log the exception and return a ProblemDetail with a fixed detail from this @ExceptionHandler. The message or stack trace of a generic, JDK or persistence exception exposes internals; messages of your own exception types are fine.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Log the exception and return a ProblemDetail with a fixed detail from this @ExceptionHandler. The message or stack trace of a generic, JDK or persistence exception exposes internals; messages of your own exception types are fine.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoErrorLeak","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnolazyinjection"></a>

### `pmd/SpringNoLazyInjection`

Remove @Lazy from this injection point. It hides a dependency cycle; break the cycle with a new component or an event instead.

- **Labels:** maintainability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Remove @Lazy from this injection point. It hides a dependency cycle; break the cycle with a new component or an event instead.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoLazyInjection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnopostconstructio"></a>

### `pmd/SpringNoPostConstructIo`

Move startup work that calls a database or a remote service out of @PostConstruct, afterPropertiesSet or a @Bean initMethod (and the private helpers only they call) into an ApplicationRunner or an @EventListener(ApplicationReadyEvent). These run before the context is ready: there is no transaction around this call, other beans may not be proxied yet, and a failure stops the application from starting.

- **Labels:** reliability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Move startup work that calls a database or a remote service out of @PostConstruct, afterPropertiesSet or a @Bean initMethod (and the private helpers only they call) into an ApplicationRunner or an @EventListener(ApplicationReadyEvent::class). These run before the context is ready: there is no transaction around this call, other beans may not be proxied yet, and a failure stops the application from starting.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoPostConstructIo","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnorequiresnew"></a>

### `pmd/SpringNoRequiresNew`

Keep the default REQUIRED propagation and drop Propagation.REQUIRES_NEW: each nested transaction holds a second connection and can exhaust the pool under load. It is right for a write that must survive the rollback of the caller, such as recording a failure status: keep that one with an exception, after checking that the caller holds no lock on the same row.

- **Labels:** reliability, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Keep the default REQUIRED propagation and drop Propagation.REQUIRES_NEW: each nested transaction holds a second connection and can exhaust the pool under load. It is right for a write that must survive the rollback of the caller, such as recording a failure status: keep that one with an exception, after checking that the caller holds no lock on the same row.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoRequiresNew","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnoservicelocator"></a>

### `pmd/SpringNoServiceLocator`

Inject the bean you need through the constructor instead of looking it up in the ApplicationContext or BeanFactory. Use ObjectProvider for optional or prototype beans.

- **Labels:** maintainability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Inject the bean you need through the constructor instead of looking it up in the ApplicationContext or BeanFactory. Use ObjectProvider for optional or prototype beans.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoServiceLocator","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnoswallowedtransactionexception"></a>

### `pmd/SpringNoSwallowedTransactionException`

Rethrow a broad or persistence exception caught inside a @Transactional method, or catch it in the caller. Swallowed there, by a catch without throw, it leaves the transaction rollback-only, so the commit fails anyway.

- **Labels:** reliability, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Rethrow a broad or persistence exception caught inside a @Transactional function (throw, error(), getOrThrow(), or a getOrElse, onFailure or fold that throws), or catch it in the caller. Swallowed there, by a catch without throw or a runCatching that never rethrows, it leaves the transaction rollback-only, so the commit fails anyway.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoSwallowedTransactionException","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnotransactionalcontroller"></a>

### `pmd/SpringNoTransactionalController`

Put @Transactional on a service method, not on a controller; a controller transaction spans the whole request and response serialization.

- **Labels:** maintainability, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Put @Transactional on a service function, not on a controller; a controller transaction spans the whole request and response serialization.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNoTransactionalController","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springnullonlyconfigcheck"></a>

### `pmd/SpringNullOnlyConfigCheck`

Use StringUtils.hasText (or hasLength, or isBlank next to the null test) to test this configuration string, not only a null check. A property set to an empty value binds as an empty string, which passes a null check, so the feature turns on with nothing to use; requireNonNullElse, Optional.orElse and Environment.containsProperty count the empty value as set too. An exception fits only when an empty value is a real setting here.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Use isNullOrBlank() (or isNullOrEmpty()) to test this configuration string, not only a null check: if (props.issuerUri.isNullOrBlank()), props.issuerUri?.ifBlank { null } ?: fallback. A property set to an empty value binds as an empty string, which passes != null, ?.let and ?:, so the feature turns on with nothing to use. An exception fits only when an empty value is a real setting here.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringNullOnlyConfigCheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springopenredirect"></a>

### `pmd/SpringOpenRedirect`

Redirect to a fixed route, or check the target against an allow-list of paths; a fixed path with a changing last segment, such as redirect:/orders/ plus an id, is fine. A redirect to a value taken from the request can send users to any site.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Redirect to a fixed route, or check the target against an allow-list of paths; a fixed path with a changing last segment, such as "redirect:/orders/$id", is fine. A "redirect:$next" or RedirectView(next) built from a request value can send users to any site.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringOpenRedirect","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springorderedprovider"></a>

### `pmd/SpringOrderedProvider`

Use orderedStream() on the ObjectProvider, so the beans come in @Order and Ordered order. stream(), forEach, iterator() and a for-each loop give them in registration order.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Use orderedStream() on the ObjectProvider, so the beans come in @Order and Ordered order. Iterating the provider itself (a for loop, forEach, map, toList, stream() or iterator()) gives them in registration order.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringOrderedProvider","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springoutboundurl"></a>

### `pmd/SpringOutboundUrl`

Keep the host of an outgoing request fixed, a configured base URL, and pass the changing parts as URI template variables; a URL built from a method parameter can reach any host.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Keep the host of an outgoing request fixed: a base URL from a @ConfigurationProperties class, with the changing parts as URI template variables, such as client.get().uri("/rates/{currency}", currency). A URL built from a function parameter, also through a string template such as "https://$host/rates", can reach any host.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringOutboundUrl","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springpagedcollectionfetch"></a>

### `pmd/SpringPagedCollectionFetch`

Load a page of ids first and fetch the collection for those ids in a second query (where o.id in :ids), or load it with @BatchSize or @Fetch(FetchMode.SUBSELECT): a paged query that fetches a collection cannot be limited in SQL, so Hibernate reads every matching row and cuts the page in memory (HHH90003004).

- **Labels:** performance, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringPagedCollectionFetch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springpasswordencoder"></a>

### `pmd/SpringPasswordEncoder`

Hash passwords with PasswordEncoderFactories.createDelegatingPasswordEncoder(). NoOpPasswordEncoder stores them in plain text, and the MD4, message-digest, LDAP SHA and standard SHA-256 encoders and User.withDefaultPasswordEncoder() are not safe for passwords.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Hash passwords with PasswordEncoderFactories.createDelegatingPasswordEncoder(). NoOpPasswordEncoder stores them in plain text, and the MD4, message-digest, LDAP SHA and standard SHA-256 encoders and User.withDefaultPasswordEncoder() are not safe for passwords.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringPasswordEncoder","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springpermitallanyrequest"></a>

### `pmd/SpringPermitAllAnyRequest`

Name the public paths in requestMatchers(...).permitAll(), or pathMatchers(...).permitAll() on WebFlux, and end with anyRequest().authenticated(), or anyExchange().authenticated(), so a new endpoint is protected by default.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Name the public paths in requestMatchers(...).permitAll() (authorize("/public/\*\*", permitAll) in the Kotlin DSL), or pathMatchers(...).permitAll() on WebFlux, and end with anyRequest().authenticated() (authorize(anyRequest, authenticated)), or anyExchange().authenticated(), so a new endpoint is protected by default.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringPermitAllAnyRequest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springprofileonconfiguration"></a>

### `pmd/SpringProfileOnConfiguration`

Put @Profile only on a @Configuration class or a @Bean method, so profiles choose beans and never branch business code.

- **Labels:** maintainability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Put @Profile only on a @Configuration class or a @Bean function, so profiles choose beans and never branch business code.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringProfileOnConfiguration","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springproxymethodvisibility"></a>

### `pmd/SpringProxyMethodVisibility`

A method with one of the annotations of `SpringProxySelfCall` that is not public, or is `final` or `static`, and one of them on a `final` class. Interface methods are left out.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Make this proxied method public, non-final and non-static, in a non-final class. Spring never proxies final or static methods, and nitpicker keeps proxied methods public.
- **Allowed form in Kotlin:** Make this proxied function public, and let Spring subclass it: apply the Kotlin spring compiler plugin (kotlin("plugin.spring") on Gradle, \<compilerPlugins>\<plugin>spring\</plugin> with the kotlin-maven-allopen dependency on Maven) or write open class and open fun, and keep it out of objects and companion objects. Spring never proxies private, final or static functions, and nitpicker keeps proxied functions public.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringProxyMethodVisibility","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springproxyselfcall"></a>

### `pmd/SpringProxySelfCall`

A call from a class to its own method (`name(...)`, `this.name(...)` or `this::name`) that carries an annotation only a Spring proxy applies: Spring's `@Transactional` (except a call from a transactional method to one that would only join its transaction), `@Async`, the cache annotations, `@Retryable` (Spring Retry and Spring Framework 7), Spring Retry's `@CircuitBreaker`, `@ConcurrencyLimit`, `@PreAuthorize`, `@PostAuthorize`, `@PreFilter`, `@PostFilter` and `@Secured`; JSR-250 `@RolesAllowed` and `@DenyAll`; Resilience4j `@Retry`, `@CircuitBreaker`, `@RateLimiter`, `@Bulkhead` and `@TimeLimiter`; Micrometer `@Timed`, `@Counted` and `@Observed`; in a `@Validated` class, a Bean Validation or Hibernate Validator constraint or `@Valid` on a parameter, a type argument of one, or the method, of a method that is neither private nor static (a getter's own constraints count as a property's, not the method's); an annotation of the project meta-annotated with one of the Spring or JSR-250 ones, or with `@Constraint`; an annotation an `@Aspect` of the project names in `@annotation(...)`.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Move the annotated method to another bean and call it there. This call stays inside the class, so it skips the proxy and the called method's annotation does nothing.
- **Allowed form in Kotlin:** Move the annotated function to another bean and call it there. This call stays inside the class, so it skips the proxy and the called function's annotation does nothing.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringProxySelfCall","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springqueryconcatenation"></a>

### `pmd/SpringQueryConcatenation`

Write the query as constant text (a text block) and pass values as bind parameters; for a list of values use NamedParameterJdbcTemplate or JdbcClient with in (:ids). Joining or formatting values into SQL or JPQL allows injection. A column name chosen from a fixed list can be intended.

- **Labels:** security, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringQueryConcatenation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springrestcontroller"></a>

### `pmd/SpringRestController`

Use @RestController for a JSON controller and drop @ResponseBody.

- **Labels:** simplification, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Message in Kotlin:** Use @RestController for a JSON controller and drop @ResponseBody.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringRestController","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springscheduledfixeddelay"></a>

### `pmd/SpringScheduledFixedDelay`

Use fixedDelay and drop @Async, so the next run waits for the last one. Runs of this fixedRate task can overlap, and an @Async method returns before its work ends.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Use fixedDelay and drop @Async, so the next run waits for the last one. Runs of this fixedRate task can overlap, and an @Async method returns before its work ends.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringScheduledFixedDelay","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springsecurityshadowedmatcher"></a>

### `pmd/SpringSecurityShadowedMatcher`

In main sources: a Spring Security `requestMatchers`, `antMatchers`, `mvcMatchers` or `pathMatchers` rule whose path an earlier rule of the same chain already matches, with another access, so it never applies. The HTTP method counts; paths must be literals or constants of the same file; an earlier rule under a condition or branch the later one is not under is not compared, and neither is access that may be the same.

- **Labels:** bug, security
- **Scope:** Main sources only.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Spring Security applies the first matcher that matches a request, so for a path that an earlier rule of the same chain already matches, the later rule never applies and its access is not enforced. Put the narrower rule first. Only paths written as literals or constants of the same file are compared.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringSecurityShadowedMatcher","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springstartupcleanup"></a>

### `pmd/SpringStartupCleanup`

Release what this startup method already started when this call fails: put the call in a try and shut the event loops, executors or servers down in its catch before rethrowing, or in a finally. Spring does not call @PreDestroy on a bean whose startup failed, so the started threads keep the JVM running and the application hangs instead of exiting.

- **Labels:** reliability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Release what this startup function already started when this call fails: put the call in a try and shut the event loops, executors or servers down in its catch before rethrowing, or in a finally. Spring does not call @PreDestroy on a bean whose startup failed, so the started threads keep the JVM running and the application hangs instead of exiting.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringStartupCleanup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springstaticpostprocessorbean"></a>

### `pmd/SpringStaticPostProcessorBean`

Make this @Bean method static and give it only Environment or ObjectProvider parameters. A post-processor or @ConfigurationPropertiesBinding bean is created before post-processing is ready, so an instance method creates its configuration class, and each parameter its bean, too early; those beans then miss proxies such as @Transactional and @Async.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Move this @Bean function into a companion object, mark it @JvmStatic and give it only Environment or ObjectProvider parameters. A post-processor or @ConfigurationPropertiesBinding bean is created before post-processing is ready, so an instance function creates its configuration class, and each parameter its bean, too early; those beans then miss proxies such as @Transactional and @Async.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringStaticPostProcessorBean","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springtransactionalannotation"></a>

### `pmd/SpringTransactionalAnnotation`

Use org.springframework.transaction.annotation.Transactional. The jakarta and javax annotations have no readOnly or timeout and roll back on different exceptions.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Use org.springframework.transaction.annotation.Transactional. The jakarta and javax annotations have no readOnly or timeout and roll back on different exceptions.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringTransactionalAnnotation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springtransactionalcheckedrollback"></a>

### `pmd/SpringTransactionalCheckedRollback`

Add rollbackFor = Exception.class to this @Transactional, or throw an unchecked exception. A checked exception commits the work done so far instead of rolling it back.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Add rollbackFor = [Exception::class] to this @Transactional, or throw an unchecked exception. Kotlin lets any function throw a checked exception, and a checked exception commits the work done so far instead of rolling it back.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringTransactionalCheckedRollback","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springtransactionalhttptest"></a>

### `pmd/SpringTransactionalHttpTest`

In tests: `@Transactional` (Spring, `jakarta.transaction` or `javax.transaction`) on a `@SpringBootTest` class with `webEnvironment = RANDOM_PORT` or `DEFINED_PORT` whose methods call a `TestRestTemplate` or `WebTestClient` or read a `@LocalServerPort` field or a `@Value` field of `local.server.port`; and on a test method of such a class that calls a `TestRestTemplate` or `WebTestClient`. The request runs on a server thread in its own transaction, so the rollback of the test does not undo it. Not flagged: `propagation = NOT_SUPPORTED` or `NEVER` (also `TxType.NOT_SUPPORTED` and `TxType.NEVER`), a class with `@Commit` or `@Rollback(false)`, a class that holds a client or the port but never uses it, the `MOCK` environment (`MockMvc` runs on the test thread) and a class that starts a server but only calls its beans directly.

- **Labels:** tests, spring
- **Scope:** Test sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Remove @Transactional from this test and clean up with @Sql or a delete in @AfterEach, or call the application through MockMvc, which runs on the test thread, when a rollback is wanted. With RANDOM_PORT or DEFINED_PORT the request runs on a server thread in its own transaction, which commits, so the rollback of the test does not undo the rows it writes, and rows the test wrote before the request are not committed yet, so the server does not see them.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringTransactionalHttpTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springtransactionalreadonlywrite"></a>

### `pmd/SpringTransactionalReadOnlyWrite`

Put @Transactional without readOnly on this method, or map the loaded entity to a DTO if the change only shapes the response. A write inside a read-only transaction fails or is silently dropped, and so is a change to an entity loaded in it.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Put @Transactional without readOnly on this function, or map the loaded entity to a DTO if the change only shapes the response. A write inside a read-only transaction fails or is silently dropped, and so is a change to an entity loaded in it.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringTransactionalReadOnlyWrite","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springtypedconfiguration"></a>

### `pmd/SpringTypedConfiguration`

Read configuration through a @ConfigurationProperties record and pass the values in through constructors or parameters, not @Value, System.getenv, System.getProperty or Environment.getProperty. JVM properties such as java.\*, user.\*, javax.\*, jdk.\* and http.\* are fine.

- **Labels:** maintainability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Read configuration through a @ConfigurationProperties data class and pass the values in through constructors or parameters, not @Value, System.getProperty or Environment.getProperty. JVM properties such as java.\*, user.\*, javax.\*, jdk.\* and http.\* are fine.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringTypedConfiguration","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springtypedrequestbody"></a>

### `pmd/SpringTypedRequestBody`

Bind this @RequestBody to a record with validation annotations, not to Object, JsonNode, Map\<String, Object> or a list of those. Untyped payloads skip validation and allow mass assignment. A Map with typed values, such as Map\<String, String>, is fine.

- **Labels:** maintainability, security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Bind this @RequestBody to a data class with validation annotations, not to Any, JsonNode, Map\<String, Any> or a list of those. Untyped payloads skip validation and allow mass assignment. A Map with typed values, such as Map\<String, String>, is fine.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringTypedRequestBody","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springtypedresponse"></a>

### `pmd/SpringTypedResponse`

Return a record or a specific type from this handler, never Object, JsonNode, Map\<String, Object>, ResponseEntity\<?>, a list or Optional of those, or null. For no body return void or ResponseEntity\<Void>, and for an error throw an exception that a @RestControllerAdvice maps to a ProblemDetail.

- **Labels:** maintainability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Return a data class or a specific type from this handler, never Any, JsonNode, Map\<String, Any>, ResponseEntity\<\*>, a list or Mono of those, or null. For no body return Unit or ResponseEntity\<Void>, and for an error throw an exception that a @RestControllerAdvice maps to a ProblemDetail.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringTypedResponse","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springunreleasedresource"></a>

### `pmd/SpringUnreleasedResource`

Release this resource when the context closes: shut it down, close it or cancel it in a @PreDestroy method (shutdown, then shutdownNow when awaitTermination times out), DisposableBean.destroy, AutoCloseable.close or SmartLifecycle.stop, or declare it as its own @Bean or as a ThreadPoolTaskExecutor bean, which Spring closes. Spring closes only the beans it created, so this one keeps its threads or connections after the context closes, and non-daemon threads keep the JVM running.

- **Labels:** reliability, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Release this resource when the context closes: shut it down, close it or cancel it in a @PreDestroy function (shutdown, then shutdownNow when awaitTermination times out), DisposableBean.destroy, AutoCloseable.close or SmartLifecycle.stop, or declare it as its own @Bean or as a ThreadPoolTaskExecutor bean, which Spring closes. Spring closes only the beans it created, so this one keeps its threads, coroutines or connections after the context closes, and non-daemon threads keep the JVM running.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringUnreleasedResource","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springunusedcontext"></a>

### `pmd/SpringUnusedContext`

A `@SpringBootTest` class (no superclass, no `RANDOM_PORT` or `DEFINED_PORT`, also static-imported, no type-level `@MockBean`, `@MockitoBean`, `@SpyBean` or `@MockitoSpyBean`) with a non-empty test method that injects nothing: no `@Autowired`, `@Inject`, `@Resource`, `@Value`, `@MockBean`/`@MockitoBean`/`@SpyBean`/`@TestBean` or server port field, parameter or setter, no `MockMvc`, `WebTestClient`, `TestRestTemplate`, `ApplicationContext`, `CapturedOutput` or `ApplicationEvents`, no constructor parameters, Lombok's `@AllArgsConstructor` with an instance field or `@RequiredArgsConstructor` with a `final` or `@NonNull` field counted as one (JUnit can only call such a constructor when Spring autowires it, through `@TestConstructor(autowireMode = ALL)`, `spring.test.constructor.autowire.mode=all` or an `@Autowired` constructor, so the class needs no check of how).

- **Labels:** tests, performance, spring
- **Scope:** Test sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Make this @SpringBootTest a unit test that creates the class with new, or use a slice such as @WebMvcTest for one layer; @SpringBootTest is for integration and component tests. This one starts the whole application context but uses nothing from it: no injected or mock bean, no MockMvc, WebTestClient, TestRestTemplate, CapturedOutput or ApplicationEvents, and no web server port.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringUnusedContext","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springvalidrequestbody"></a>

### `pmd/SpringValidRequestBody`

Add @Valid to this @RequestBody; without it the constraints of its type are never checked.

- **Labels:** bug, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Add @Valid to this @RequestBody; without it the constraints of its type are never checked.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringValidRequestBody","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springvaluesecretdefault"></a>

### `pmd/SpringValueSecretDefault`

Read this secret without a default, so a missing value fails at startup; a secret with a built-in fallback ships to production unnoticed.

- **Labels:** security, spring
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Message in Kotlin:** Read this secret without a default, so a missing value fails at startup; a secret with a built-in fallback ships to production unnoticed.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringValueSecretDefault","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-springwriteaftercommitdropped"></a>

### `pmd/SpringWriteAfterCommitDropped`

Move this write into a new transaction, @Transactional(propagation = Propagation.REQUIRES_NEW) on the listener, or listen with phase = TransactionPhase.BEFORE_COMMIT: an after-commit @TransactionalEventListener still joins the finished transaction, so the write is never committed and no error is raised.

- **Labels:** bug, spring, persistence
- **Scope:** Main sources of a project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringWriteAfterCommitDropped","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-sqlconcatenation"></a>

### `pmd/SqlConcatenation`

Pass values to the database as ? parameters of a PreparedStatement; never build SQL with + or String.format. A table or column name checked against a fixed list can be intended.

- **Labels:** security, persistence
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/SqlConcatenation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-staticforwardingwrapper"></a>

### `pmd/StaticForwardingWrapper`

In main sources: a static method with parameters whose body only passes them, in order, to another static or same-class method (`return Prices.sum(a, b);`).

- **Labels:** simplification
- **Scope:** Main sources only.
- **Allowed form:** This static method only passes its parameters, in order, to another method. Call that method directly where this one is used and delete the wrapper. Factories named of or from and copies such as List.copyOf are allowed.
- **Fix:** With `nitpicker --fix --rule pmd/StaticForwardingWrapper`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"pmd/StaticForwardingWrapper","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-staticmockofprojecttype"></a>

### `pmd/StaticMockOfProjectType`

In tests: `mockStatic`, `mockConstruction` or `mockConstructionWithAnswer` of a class declared in the project's main sources (Java or Kotlin, any module). Library types (`UUID`, `LocalDate`) are not flagged.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** A static or constructor mock (mockStatic, mockConstruction) replaces a class of this project, for the whole thread, so the test runs a fake instead of the real code and depends on how that code is called. Pass the dependency in instead: an instance, a function or a Clock the test can replace. Keep static mocks for library types that cannot be passed in.
- **Exception:** If this is intended, add `{"rule":"pmd/StaticMockOfProjectType","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-internal-module-mocks`](typescript-nitpicker.md#eslint-nitpicker-no-internal-module-mocks), [Python counterpart `internal-module-patch`](python-nitpicker.md#python-rules-internal-module-patch)

<a id="pmd-statperlistedentry"></a>

### `pmd/StatPerListedEntry`

In main sources: a loop or stream over a directory listing (`Files.list`, `Files.walk`, `Files.newDirectoryStream`, `File.listFiles()`, or a local holding one) that asks the file system about each entry: `Files.isDirectory`, `isRegularFile`, `isSymbolicLink`, `size` or `getLastModifiedTime` on the entry (also as `Files::isRegularFile`), or `isDirectory()`, `isFile()`, `length()` or `lastModified()` on a `File` entry or on `entry.toFile()`. One system call per entry, often most of the time of the walk.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This asks the file system about every entry of a directory listing, one system call per entry, to learn something the listing could have handed over with it. Walk with Files.find(dir, depth, (path, attributes) -> attributes.isRegularFile()) or Files.walkFileTree, which pass the attributes of each entry along. Those attributes describe a symbolic link itself, while Files.isRegularFile follows it: pass FileVisitOption.FOLLOW_LINKS to either method when linked files count, which also enters linked folders.
- **Exception:** If this is intended, add `{"rule":"pmd/StatPerListedEntry","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-stat-per-listed-entry`](typescript-nitpicker.md#eslint-nitpicker-no-stat-per-listed-entry)

<a id="pmd-stderrasfailure"></a>

### `pmd/StderrAsFailure`

In main sources: an `if` whose condition (alone, or as one side of `||`) tests that the standard error of a `Process` is not empty (`!errors.isEmpty()`, `!errors.isBlank()`, `errors.length() > 0`, `lines.size() != 0`) and whose branch throws. The text is read from `getErrorStream()` or `errorReader()` in the condition or in a local of the same method. A condition joined with `&&` (`exitValue() != 0 && !errors.isEmpty()`), a check nested in an `if` on the exit value, and a search for a specific text are not flagged. Standard error carries warnings and notices too (the JVM's `Picked up JAVA_TOOL_OPTIONS`); decide by the exit value.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This treats any text on the standard error of a finished child process as a failure. Standard error also carries warnings, notices and progress: a JVM prints "Picked up JAVA_TOOL_OPTIONS" whenever that variable is set, and most tools print per-file warnings while they succeed, so the check passes on one machine and fails in a container or CI image. Decide by the exit value (process.waitFor(...) or exitValue() != 0) and keep the standard error for the message. A search for a specific text in the standard error is not reported.
- **Exception:** If this is intended, add `{"rule":"pmd/StderrAsFailure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-stderr-as-failure`](typescript-nitpicker.md#eslint-nitpicker-no-stderr-as-failure), [Python counterpart `stderr-as-failure`](python-nitpicker.md#python-rules-stderr-as-failure)

<a id="pmd-streamedrowscollected"></a>

### `pmd/StreamedRowsCollected`

In main sources: a `Stream` read from the database (a Spring Data repository method, `getResultStream()` on a JPA query, `queryForStream` on a `JdbcTemplate` or `NamedParameterJdbcTemplate`, or `stream()` on a Hibernate query), directly or through one local or try-with-resources variable that is never assigned again, after only `map`, `filter`, `sorted` and similar steps, and collected with `toList()`, `toArray()`, `collect` with `toList()`, `toSet()`, `toMap(...)`, `toCollection(...)` or a one-argument `groupingBy`/`partitioningBy`, or `forEach(list::add)` (or `forEach(x -> list.add(x))`). A `limit` keeps it bounded, and a variable assigned again is not followed, so both are left alone. Handle each row in `forEach`, or flush a fixed-size batch there. The Kotlin preset reports the same chain on a `Stream` returned by a repository function.

- **Labels:** performance, persistence
- **Scope:** Main sources only.
- **Allowed form:** This stream reads rows from the database one at a time, but the whole result is collected into one collection, so every row is held in memory at once, which is what streaming avoids and what runs out of memory on a large table. Handle each row inside forEach, or flush a fixed-size batch there (add, and at 500 rows save the batch and clear it), and the rest once after it. An exception fits only for a query that always returns a handful of rows.
- **Exception:** If this is intended, add `{"rule":"pmd/StreamedRowsCollected","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-streamresourcenotclosed"></a>

### `pmd/StreamResourceNotClosed`

Open Files.lines, list, walk and find in try-with-resources, or return the stream to a caller that does: the stream holds a file handle.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/StreamResourceNotClosed","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-subtractioncomparison"></a>

### `pmd/SubtractionComparison`

In main sources: a `compare(a, b)` or `compareTo(o)` method, or a two-parameter lambda passed as a `Comparator` (typed `Comparator`, or an argument of `sort`, `sorted`, `max`, `min`, `thenComparing`, `binarySearch` or a `TreeMap`, `TreeSet` or `PriorityQueue` constructor), that returns a subtraction, directly, in parentheses or in a branch of a `?:` (`return n > 0 ? n - o.n : 0;`): `(int) (a.modified() - b.modified())` on `long`, `float` or `double` operands (the cast truncates, so two different times can compare as equal), or `a.count() - b.count()` on two `int` operands (overflow flips the sign for large or negative values). Sorting then breaks the `Comparator` contract only on some data. Use `Long.compare`, `Double.compare` or `Integer.compare` with the same argument order, or `Comparator.comparingInt(Item::count)`. Allowed: `byte`, `short` and `char` operands (and their boxed types), a literal operand, operands that are bounded and non-negative (calls of `size`, `length`, `ordinal`, `identityHashCode`, `remaining`, `position`, `limit`, `capacity`, `readableBytes`, `readerIndex`, `writerIndex`, `indexOf`, `code`, `getCode`, `statusCode`, `getStatusCode`, `signum`, `getNumericValue`, `getMonthValue`, `getDayOfMonth`, `getDayOfWeek` and `getXxxCount`, any method, field or variable whose name ends in `len`, `length`, `size`, `depth` or `remaining`, and the `length` of an array), a local variable operand (usually a derived, bounded value), a subtraction that is not the returned value, and a `reduce` or other lambda that is not a comparator. Left to other checks: `(int) (long - long)` in a `compareTo` method (Error Prone `BadComparable`), and, in a `compare` or `compareTo` method (not a lambda), a plain subtraction of two `int` or `Integer` parameters (the `integer-slip` check, which reads only that shape).

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This comparator returns the difference of two numbers. A difference of two ints overflows for large or negative values, and (int) of a long, float or double difference truncates, so two values that differ can compare as equal or in the wrong order, and sorting then fails only on some data (Comparison method violates its general contract). Compare with Integer.compare(a.line, b.line), Long.compare(a.time, b.time) or Double.compare(a.x, b.x), or build the comparator with Comparator.comparingInt(Item::count). An exception fits operands that are bounded by construction, such as sizes, lengths, ordinals, buffer positions and limits, status codes, chars, bytes and shorts. Two int parameters compared by a plain subtraction are left to the integer-slip check.
- **Exception:** If this is intended, add `{"rule":"pmd/SubtractionComparison","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-subtreesearchperancestor"></a>

### `pmd/SubtreeSearchPerAncestor`

In main sources: a `while`, `do` or `for` loop that climbs a parent chain (`node = node.getParentNode()`, `getParent()`, `parent()`, `getParentElement()`, `getEnclosingElement()`) and searches the subtree of every level it passes (`getElementsByTagName`, `querySelector`, `select`, `findAll`, `findFirst`, `descendants` and similar) on the climbing variable or on a cast or pattern variable taken from it. One lookup costs depth times width.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This loop climbs from a node towards the root and searches the children or the whole subtree of every level, so one lookup costs depth times width, and near the root that is the whole document or tree. Check the kind of the level first and search only the levels that can answer (closest(selector) for a Jsoup element), or keep the answer per level.
- **Exception:** If this is intended, add `{"rule":"pmd/SubtreeSearchPerAncestor","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-subtree-search-per-ancestor`](typescript-nitpicker.md#eslint-nitpicker-no-subtree-search-per-ancestor), [Python counterpart `subtree-search-per-ancestor`](python-nitpicker.md#python-rules-subtree-search-per-ancestor)

<a id="pmd-surrogatesplittingcut"></a>

### `pmd/SurrogateSplittingCut`

In main sources: `text.substring(0, n)` or `text.subSequence(0, n)` on a `CharSequence` inside an `if` or conditional whose test is `text.length() > n` (or `>=`) with the same bound in the cut (`max - 3` counts). A cut between the halves of a surrogate pair leaves a lone surrogate. Names like `hash`, `hex`, `uuid`, `token`, a cut of 0 or 1 characters and methods that call `Character.isHighSurrogate`, `isSurrogatePair`, `codePointCount`, `offsetByCodePoints` or `BreakIterator` are skipped, and so are a value named like a normalised text (`normalized`, `sanitized`), a bound named like `nameLimit`, and methods that normalise with `replaceAll("[^...]", ...)` or are named `normalize`.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This cuts text at a length counted in UTF-16 chars after a check of the same length, so a cut between the two halves of a surrogate pair (an emoji, many CJK characters) leaves a lone surrogate that renders as a replacement character and fails strict UTF-8 encoding. Step back over a high surrogate before cutting (Character.isHighSurrogate(text.charAt(end - 1)) then end--), cut by code point with text.offsetByCodePoints(0, count), or use a BreakIterator for grapheme clusters. Text that is ASCII by construction (ids, hashes, base64) is fine.
- **Exception:** If this is intended, add `{"rule":"pmd/SurrogateSplittingCut","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-surrogate-splitting-cut`](typescript-nitpicker.md#eslint-nitpicker-no-surrogate-splitting-cut), [Go counterpart `go-rules/byte-cut-splits-rune`](go-nitpicker.md#go-rules-byte-cut-splits-rune)

<a id="pmd-swallowedinterrupt"></a>

### `pmd/SwallowedInterrupt`

A `catch` of `InterruptedException` (alone or in a multi-catch) in main or test sources whose handler can complete, `return`, `break` or `continue` on a path that neither throws, calls `Thread.currentThread().interrupt()`, nor passes the caught variable itself to a call or constructor that is not a logging call (`future.completeExceptionally(e)`, `new IllegalStateException("x", e)`). Not reported (#4069), where losing the interrupt costs nothing: a handler whose first statement after logging cancels the work the `try` waits on (`shutdownNow()` on that `ExecutorService`, `cancel(true)` on that `Future`, by the same name) and that then leaves every loop (none around it, a `return` or `throw`, or a `break` out of the one loop the `try` sits in); a `try` directly in a `while` or `do` loop whose whole condition is a `volatile boolean` field, its negation, or `get()` on an `AtomicBoolean` field (or its negation), when another method of the class writes the value that ends the loop (`flag = false` for `while (flag)`, `set(true)` for `while (!stop.get())`) and the handler stays in the loop; and the interrupt ending the `run()` loop of a `Thread` subclass (the loop inside the `try`, which is last or whose handler returns, or the `try` inside the loop with a handler that returns, or breaks out of a loop that ends `run()`). A `get()` in a completion callback stays reported: this rule cannot tell the settled future from another one, while the Error Prone check can. Flag loops differ the other way: `InterruptedExceptionSwallowed` reports them, ranked, as #4050 asks.

- **Labels:** reliability, async
- **Scope:** Main and test sources.
- **Allowed form:** This catch of InterruptedException can complete without rethrowing it or restoring the interrupt, so the interrupt status of the thread is lost and work that was asked to stop keeps running.
- **Exception:** If this is intended, add `{"rule":"pmd/SwallowedInterrupt","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-taskoutlivestryresource"></a>

### `pmd/TaskOutlivesTryResource`

In main and test sources: a task started inside a try-with-resources block that uses a resource of that try, with nothing waiting for it after it starts and unconditionally before the block ends: `submit`, `execute` or `schedule*` on an `Executor` or `CompletionService`, `Timer.schedule*`, `CompletableFuture.supplyAsync`/`runAsync`, `thenXxxAsync`, `Thread.startVirtualThread`, `new Thread(...).start()` or `Thread.ofVirtual().start(...)`, whose lambda, method reference, anonymous class or task constructor argument reads the resource, when the result is discarded, returned or kept in a variable nothing reads. The message names the call that started the task.

- **Labels:** bug, async
- **Scope:** Main and test sources.
- **Allowed form:** The task started by {0}() reads a resource of its try-with-resources, but nothing waits for it after it starts, unconditionally, before the block ends, so the resource is closed while the task can still run. Wait inside the block: get() or join() on the future, awaitTermination or close on the executor, take() or a timed poll() on its CompletionService, await() on a latch or barrier, or declare the executor as a later resource of the same try so it closes first and waits. Or open the resource inside the task.
- **Exception:** If this is intended, add `{"rule":"pmd/TaskOutlivesTryResource","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-tautologicalassertion"></a>

### `pmd/TautologicalAssertion`

This assertion cannot fail. Assert the value the code under test produces.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/TautologicalAssertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-testorderdependence"></a>

### `pmd/TestOrderDependence`

Tests must not depend on order: give each test its own state, remove @Order and @FixMethodOrder, and use @TestMethodOrder only with MethodOrderer.Random.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/TestOrderDependence","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-textcopiedperstep"></a>

### `pmd/TextCopiedPerStep`

In main sources: a text that is copied on every step: `text = text.concat(x)`, `text = x.concat(text)`, `String.format(..., text, ...)` or `"...".formatted(text, ...)` for a `String` declared outside the loop, `reduce("", ...)` on a stream whose function joins its two parameters with `+` or is `String::concat`, and `text[0] += x` or `text[0] = text[0].concat(x)` on a `String[]`. The loop is a loop statement or a step of a stream, `Iterable` or `Map`; other lambdas and class bodies are not looked through. Silent for a loop that runs a few times, a loop whose test reads the text or a value made from it (a search for a free name), a loop that ends after the copy or sets the value its test waits for, a text that starts again, is cut or is replaced in the loop, and a format with a precision. `+=` on a variable is `UseStringBufferForStringAppends`; `String.join` is not reported.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** The text is copied for every element, so building it takes quadratic time. Append to one StringBuilder made before the loop, or collect the stream with Collectors.joining().
- **Exception:** If this is intended, add `{"rule":"pmd/TextCopiedPerStep","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-threadlocalneverremoved"></a>

### `pmd/ThreadLocalNeverRemoved`

In main sources, read across every main file of the module in one run: a private or package-private `ThreadLocal`, `InheritableThreadLocal` or Netty `FastThreadLocal` field (those exact types) that main code sets with `set(value)` and never clears: no `remove()`, no `set(null)`, no `set(...)` inside a `finally` (restoring a saved value), no call with `null` (in a `finally` or anywhere) of a `static` or `private` setter of the field's class that only passes its one parameter to `set` (the parameter, `parameter != null ? ... : null`, or `parameter == null ? null : ...`; a request reset hook clearing `Order.setCurrent(null)`), not counting calls in a lambda or an anonymous or local class, and for a `FastThreadLocal` no `FastThreadLocal.removeAll()`. Reported at the field. Left out: public or protected fields and interface constants (another module or a library's users may clear them), a field with a `ThreadLocal.withInitial` or anonymous-subclass initializer, a field under a Lombok `@Getter`, `@Data` or `@Value`, a field used other than as the receiver of a method call (passed, returned or aliased), and a `set` inside a `static main` or a `Thread` subclass. Pooled threads are reused, so the value stays for the next request or task and pins its class loader. Remove it in a `finally` around the work, or in `afterCompletion` of the interceptor that set it. It runs in the engine's PMD stand-in call, so it does not run when the engine is off or fails.

- **Labels:** bug, reliability, security
- **Scope:** Main sources only, every main file of a module read together.
- **Allowed form:** Remove the value when the work that set it ends: call remove() in a finally block around that work, or in the afterCompletion callback of the interceptor that set it. The project sets this ThreadLocal and never removes it, so a pooled thread keeps the value for the next request or task, and the value's class loader cannot be unloaded. A per-thread cache belongs in ThreadLocal.withInitial with no set. An exception fits a value meant to live as long as a thread the project starts and ends itself.
- **Exception:** If this is intended, add `{"rule":"pmd/ThreadLocalNeverRemoved","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-timernotstoppedonclose"></a>

### `pmd/TimerNotStoppedOnClose`

In main sources: a non-static `ScheduledExecutorService` or `java.util.Timer` field that the class creates, in a class with a `close`, `shutdown`, `stop`, `disconnect`, `destroy`, `dispose`, `end` or `cleanup` method that (or a method it calls) never calls `shutdown`, `shutdownNow`, `close`, `cancel`, `purge` or `awaitTermination` on it. Scheduled tasks keep running and the thread keeps the JVM alive after close. Call `shutdown()` and `awaitTermination` in close, or `cancel()` on the Timer. Methods that a close reaches count, up to three calls deep, including a method of a superclass in the same file (matched by name) and the overridden hook it calls (`stop()` → `onShutdown()`). When a close calls `super.x()`, or a lifecycle-named method (`close`, `stop`, `shutdown` and the like) that the class and its same-file superclass do not declare, the `@Override` methods of its class count as reached. Classes annotated `@Component`, `@Service`, `@Repository`, `@Configuration`, `@Controller` or `@RestController` are left to `SpringUnreleasedResource`. Allowed: a scheduler shared and owned elsewhere. A field passed to any call in close (`MoreExecutors.shutdownAndAwaitTermination(s, ...)`, `shutdownQuietly(s)`), `Objects.requireNonNull(s).shutdown()`, an alias and try-with-resources on the field count as stopping it. A superclass method that releases the superclass's own field of the same name does not release this one.

- **Labels:** reliability, async
- **Scope:** Main sources only.
- **Allowed form:** This scheduler or timer is created by a class that has a close method, but close never shuts it down, so its scheduled tasks keep running and its thread keeps the JVM alive after close. Call shutdown() (then awaitTermination) on the executor, or cancel() on the Timer, in close (Spring beans are covered by SpringUnreleasedResource). An exception fits only when the scheduler is shared and owned elsewhere.
- **Exception:** If this is intended, add `{"rule":"pmd/TimerNotStoppedOnClose","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-tlsverificationoff"></a>

### `pmd/TlsVerificationOff`

Keep certificate and hostname verification on in every environment, also behind a flag or an environment variable. For a private or self-signed CA, trust that CA: a KeyStore holding it, given to a TrustManagerFactory (or a Spring SSL bundle). Trusting every certificate or host lets anyone on the network read and change the traffic.

- **Labels:** security
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/TlsVerificationOff","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-tomapduplicatekey"></a>

### `pmd/ToMapDuplicateKey`

In main sources: a two-argument `Collectors.toMap`, `toUnmodifiableMap` or `toConcurrentMap` (no merge function) whose keys come from parsed text or request data, where a key can appear twice and the second one throws `IllegalStateException: Duplicate key`: the stream is built from `split`, `lines`, `readAllLines`, `getCookies` or a Guava `splitToList`, the key function itself splits a string, or the key function reads `getName` or `getKey` of a cookie, `HttpCookie`, HTTP `Header` or `NameValuePair`. Pass a merge function that states the policy (`(first, second) -> first`, keep the last, or throw with both values), or use `groupingBy` when duplicates are expected. Allowed: keys that are unique by construction (ids, enum values, map entries), a three-argument `toMap`, and a chain with `distinct()`, `toSet()` or `toCollection(...)`, a source that is a `Set` or `IntStream.range`. Name-like keys over other types (`Label::getName`) are not reported.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This Collectors.toMap has no merge function, but its keys come from parsed text or request data (a split string, file lines, cookies, headers, name-value pairs), where the same key can appear twice. The second one throws IllegalStateException: Duplicate key, so the code works in tests and fails on the first real input with a duplicate. Decide what a duplicate means: `toMap(Cookie::getName, Cookie::getValue, (first, second) -> first)` keeps the first (use second to keep the last, or throw with both values), or use `groupingBy` when duplicates are expected. An exception fits only for keys that are unique by construction (a stream that is distinct(), comes from a Set or from IntStream.range).
- **Exception:** If this is intended, add `{"rule":"pmd/ToMapDuplicateKey","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-tristateboolean"></a>

### `pmd/TriStateBoolean`

In main sources: a boxed `Boolean` (not `Boolean` inside `Optional<...>`, `List<...>` or another type argument) as a method or constructor parameter, a method return type, a field or a record component. Methods with `@Override` are skipped, and so is data mapped from outside: a parameter, field or record component annotated `@RequestParam`, `@RequestBody`, `@RequestHeader`, `@PathVariable`, `@JsonProperty`, `@Column` or `@Field`, and a field of a class annotated `@Entity`, `@Embeddable`, `@MappedSuperclass` or `@Document`. Also skipped: a field or component of a `@Validated` `@ConfigurationProperties` type annotated with a validation `@NotNull` without `groups`; a bound property with a `true` or `false` initializer or a `@DefaultValue`; and a `@NotNull` field or record component of a type that the project reads only as a `@Valid` or `@Validated` (no groups) `@RequestBody`, apart from passing it on as a plain parameter outside controllers and listeners.

- **Labels:** maintainability
- **Scope:** Main sources only.
- **Allowed form:** A boxed Boolean can be true, false or null, so this has three states that the type does not name. Use an enum that names each state (Mode.ON, Mode.OFF, Mode.AUTO), or a primitive boolean when absence means nothing.
- **Exception:** If this is intended, add `{"rule":"pmd/TriStateBoolean","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-trycatchintest"></a>

### `pmd/TryCatchInTest`

Use assertThrows(Type.class, () -> call()) to expect an exception, and let unexpected ones fail the test.

- **Labels:** tests
- **Scope:** Test sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/TryCatchInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unawaitedasyncverificationintest"></a>

### `pmd/UnawaitedAsyncVerificationInTest`

In tests: in a `@Test` method of a `@SpringBootTest` class (no `classes=`), `verify(bean)` of a `@MockitoBean`, `@MockBean` or spy field, with no waiting mode, of a method that the module's main sources call only from work handed to another thread and not waited for: a JDK or Spring executor, `CompletableFuture.runAsync` or `supplyAsync`, a new thread, or a `void` `@Async` method of a bean, reached through a field, with `@EnableAsync` on a class no profile or condition guards. Not flagged: `timeout(..)` or `after(..)`, a test that may wait or whose file or base classes show a wait or a stubbed answer, a method the main sources also call directly, and a module with an executor of its own or one that may run at once. Only calls written directly in the handed-over code are seen, not those further down.

- **Labels:** bug, tests, async
- **Scope:** Test sources only: `@SpringBootTest` classes, read against the main sources of the module.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Wait for the work: verify(mock, timeout(..)), or after(..) for never(). The code under test calls the verified method only from work it hands to another thread, so a verify that does not wait can run before that work does: the test fails by timing, and never() passes without checking anything.
- **Exception:** If this is intended, add `{"rule":"pmd/UnawaitedAsyncVerificationInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unboundedcollectionfield"></a>

### `pmd/UnboundedCollectionField`

In main sources: a map, list, set or queue that only gains entries, where the code shows that the entries keep changing, so memory grows for the life of the process. It is a non-static `Map` or `Collection` field of a class annotated `@Component`, `@Service`, `@Repository`, `@Controller`, `@RestController` or `@Singleton` without a scope annotation, or a Caffeine or Guava cache in such a field or in a static field of any class whose builder sets no maximum size or weight, expiry, or weak or soft references. It is a hint and does not fail the build. The rule follows the added key or element back through local variables, loops, joined text and the methods of the same file, at most three steps, and reports it when it comes from a new id (`UUID.randomUUID()`, `incrementAndGet()`, a call such as `newOrderId()` or `tokenService.create()` on another object, `getId()` of an object made in the method) or from a time (`now()`, `nanoTime()`, a `Date` or `LocalDate`). A list or queue, also an unbounded one inside a map, is reported when a request or message handler or a `@Scheduled` method adds to it. It stays silent when it can't tell, such as for a plain `String userId` parameter, for a key read from a request or a message, which often has few values, and for answers with few values (`getStatus()`, `getMonthValue()`, a tenant, an enum, a `Class`). Additions don't count in a constructor, an initializer, `@PostConstruct`, an `@Autowired` method, a method named `init*`, `register*`, `setup*`, `configure*`, `load*`, `populate*` or `build*`, `start()`, `run(String...)`, a private method that only those call, or behind an `isEmpty()` or `size()` check. Values that are handlers, listeners, factories and other code are left out. Entries go away through `remove`, `clear`, `removeIf`, `poll`, `take`, `evict`, `invalidate` and the like (also on views, aliases, iterators and as a method reference), a reassignment, passing the field to other code or returning it as it is, and `compute`, `computeIfPresent` or `merge` with a function that can return `null`. A `size()` comparison with anything but `0`, a queue with a capacity, a `WeakHashMap` and a `removeEldestEntry` are bounds. Remove the entry when its request, session or run ends, or keep a bounded cache. A `final` plain collection (`HashMap`, `ArrayList`) of a Spring bean is left to `SpringBeanCollectionState`. Not seen: static maps and lists, a value that another file hands over, a map that another class fills or clears, and a remove method that nobody calls.

- **Labels:** reliability, performance
- **Scope:** Main sources only.
- **Allowed form:** This field lives as long as the process and only ever gains entries, from new ids, times or requests that add to a list, so memory grows. Remove the entry when its request, session or run ends (in a finally block or the close or destroy method), keep a bounded cache (Caffeine or Guava with a maximum size or expiry), or use a WeakHashMap keyed by the object.
- **Exception:** If this is intended, add `{"rule":"pmd/UnboundedCollectionField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unboundedfanout"></a>

### `pmd/UnboundedFanOut`

In main sources: a stream `map`/`forEach`/`flatMap` lambda (also a `this::helper` reference), an enhanced `for`, or an indexed `for` up to `size()`/`length` over a collection, whose element work starts a task that makes a remote or message call: `CompletableFuture.supplyAsync`/`runAsync` on the default pool or a cached, per-task or virtual-thread executor, `submit`/`execute`/`invokeAll`/`invokeAny` on such an executor, `Thread.startVirtualThread`, `Thread.ofVirtual().start`, `new Thread(...).start()`, or `HttpClient.sendAsync`.

- **Labels:** reliability, performance, async
- **Scope:** Main sources only.
- **Allowed form:** This loop or stream starts a remote or message call on a new task for every element of a collection at once, so a large collection exhausts the connections or rate limit of the remote service. Run the tasks on a fixed pool (Executors.newFixedThreadPool(8) passed to supplyAsync or used for submit), take a Semaphore permit around each call, or work through fixed-size batches (Lists.partition(items, 20)). An exception fits only when the collection is always small.
- **Exception:** If this is intended, add `{"rule":"pmd/UnboundedFanOut","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unboundedqueryarray"></a>

### `pmd/UnboundedQueryArray`

In main sources: a `java.util.Collection` passed to `setParameter`/`setParameterList`, a `MapSqlParameterSource` (constructor or `addValue`), a `JdbcClient` `param`, or a Spring Data repository method other than the save and row-by-row delete methods, in a method that never checks its `size()` or `isEmpty()`, unless it is a loop variable, a lambda parameter, a fixed or partitioned list or, for an `in` list whose query text is a literal written in the `createQuery` call with no `not` in it, a variable whose only declaration in scope is a `Set` of an enum type, or the result of a static method of a member type of the enclosing class whose methods of that name all return one; a size check in a caller, lists taken from a page, query text held in a variable, enums from other files and any text with `not` stay reported: an empty list renders `in ()` or, on Hibernate 5, `in (null)` (so `not in` matches nothing), and PostgreSQL, or MySQL with server-side prepared statements, takes at most 65,535 bound parameters.

- **Labels:** performance, persistence
- **Scope:** Main sources only.
- **Allowed form:** This collection is bound as one query parameter per element (an in list): PostgreSQL, and MySQL with server-side prepared statements (for example when cursor fetch is on), take at most 65,535 bound parameters in one statement, so the query works in tests and fails on a large account. An empty collection depends on the dialect: some databases reject in (), and Hibernate 5 renders in (null) where the dialect has no empty list, so in matches no rows and not in also matches no rows instead of all of them, a silent wrong result. Return early when it is empty (for not in, leave the condition out), and bound its size or split it into chunks first (for (List\<Long> chunk : Lists.partition(ids, 1000)), or the project's chunking helper), or send it as one array parameter (where id = any(:ids) with a SQL array). An exception fits only a collection that its callers bound, such as a request field with a maximum size.
- **Exception:** If this is intended, add `{"rule":"pmd/UnboundedQueryArray","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unboundedreactivefanout"></a>

### `pmd/UnboundedReactiveFanOut`

In main sources, when Reactor is on the classpath: `flatMap` or `flatMapSequential` without a concurrency argument over `Flux.fromIterable`, `fromStream` or `fromArray` of a collection, and `Mono.zip`, `Mono.zipDelayError`, `Mono.when`, `Mono.whenDelayError`, `Flux.zip`, or a one-argument `Flux.merge` or `Flux.mergeSequential`, over a list built per element of a collection, when the element work makes a remote or message call. See the notes below.

- **Labels:** reliability, performance, async
- **Scope:** Main sources only.
- **Allowed form:** This Reactor operator subscribes to a remote or message call for every element of a collection: Mono.zip, Mono.when and Flux.zip over a list built per element start every call at once, and flatMap or Flux.merge without a concurrency argument run up to 256 at once, so a large collection exhausts the connections or rate limit of the remote service. Pass a concurrency limit (flatMap(this::fetch, 8)), use concatMap for one call at a time, or buffer(20) and make one batch call per chunk; for a zip, use Flux.fromIterable(items).flatMap(this::fetch, 8).collectList(). An exception fits only when the collection is always small.
- **Exception:** If this is intended, add `{"rule":"pmd/UnboundedReactiveFanOut","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unboundedthreadpool"></a>

### `pmd/UnboundedThreadPool`

In main sources: `Executors.newCachedThreadPool()` (also static-imported) and a `new ThreadPoolExecutor(...)` whose maximum pool size is `Integer.MAX_VALUE`. Allowed: a bounded pool such as `Executors.newFixedThreadPool(n)`, a `ThreadPoolExecutor` with a bounded maximum and queue, or a Spring `ThreadPoolTaskExecutor` with a queue capacity.

- **Labels:** reliability, async
- **Scope:** Main sources only.
- **Allowed form:** Use a bounded pool, such as Executors.newFixedThreadPool(n) or a ThreadPoolExecutor with a bounded maximum size and queue (in Spring, a ThreadPoolTaskExecutor with a queue capacity). A cached pool starts a new thread for every task that finds no idle thread, with no upper limit, so a burst of tasks can exhaust memory and native threads.
- **Exception:** If this is intended, add `{"rule":"pmd/UnboundedThreadPool","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unboundedwait"></a>

### `pmd/UnboundedWait`

In main sources: `get()` or `join()` with no arguments on a `Future`, `CompletableFuture`, `FutureTask`, `ScheduledFuture` or `ForkJoinTask`, `Thread.join()` (also `join(0)`, which waits forever) and `CountDownLatch.await()`. Matched by resolved type, so a project's own `join()` or `get()` is not flagged. A `CompletableFuture` chain with `orTimeout(...)` or `completeOnTimeout(...)` anywhere in it, or a local assigned from one, passes; a `join()` in a lambda passed to `thenApply` and the like on an `allOf` or `anyOf` result passes (the futures are done); a method reference such as `CompletableFuture::join` is not followed, and a lambda in an operator of a `Mono` or `Flux` is left to the Reactor rules, and so does a `get()` on a future taken from the loop over `executor.invokeAll(...)`, which returns done futures. Also passed: a `timeout(...)`, `withTimeout(...)`, `requestTimeout(...)` or `setRequestTimeout(...)` call in the receiver chain whose argument is a positive decimal number, a string such as `"10s"` or `"PT10S"` written at the call site, that made the future, followed only by the stage that sends the request (`getAsync`, `execute`, `sendAsync` and the like), directly or in the initializer of a local assigned only there; a `get()` after `await(future)` of the same local variable or parameter (declared once in the method, never assigned, and no field of that name in the file) earlier in an enclosing block, when the call resolves to Play's `play.mvc.Controller.await`; and a `get()` on the unreassigned parameter of a lambda passed to `onRedeem` or `addListener` on a `Future`, which is the completed future itself. A send stage on Play's `WS` or on an `AsyncHttpClient` with no timeout call in the chain passes too, because both clients time a request out by default (a default switched off in the client's configuration is not seen). Still reported: a zero, negative or computed timeout, a timeout through any name (constant resolution needs the engine), a hex, binary or octal literal, a stage such as `thenCompose` after the timeout, and an `await` declared by the project. A latch or future that the submitted tasks always complete stays reported: the wait still lasts as long as the slowest task. `Mono.block()` and its siblings are `pmd/ReactorBlockWithoutTimeout`, in the Reactor ruleset. Also passed: `get()` or `join()` on an unreassigned variable guarded by its `isDone()`, `isCompletedExceptionally()` or `isCancelled()` (in an `if`, a conditional expression or the right side of `&&`), or after an `if (!future.isDone())` that always returns, throws, continues or breaks.

- **Labels:** reliability, async
- **Scope:** Main sources only.
- **Allowed form:** Wait with a deadline: future.get(30, TimeUnit.SECONDS), future.orTimeout(30, TimeUnit.SECONDS).join(), latch.await(30, TimeUnit.SECONDS) or thread.join(30_000), and handle the timeout by cancelling the work or failing. This call waits with no limit, so a task that never finishes hangs this thread for good. A wait inside a task for more work submitted to the same pool can deadlock: once every thread of the pool waits, nothing runs the work they wait for. An exception fits only code whose purpose is to wait for the work to finish, such as the main method of a command or a shutdown that joins a thread it just stopped.
- **Exception:** If this is intended, add `{"rule":"pmd/UnboundedWait","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unclosedinlineresource"></a>

### `pmd/UnclosedInlineResource`

In main sources: a closeable opened by a call or constructor and used in the same expression, with no variable: the receiver of a call (`resource.getInputStream().readAllBytes()`, `new JarFile(root).getManifest()`), an argument (`StreamUtils.copyToString(resource.getInputStream(), charset)`, `properties.load(...)`) or the source of an enhanced `for` (`Files.newDirectoryStream(dir)`). A closeable counts by its resolved type (`AutoCloseable`); a call opens one when it is a constructor, a method named `open*`, `new*`, `create*`, `prepare*`, `accept*`, `connect*` or `build*`, or `getInputStream`, `getOutputStream`, `getResourceAsStream` or `getConnection`. A wrapper (`new BufferedReader(new FileReader(file))`, `Objects.requireNonNull(in)`) opens one only when what it wraps does, and is reported once, on the outer call.

- **Labels:** reliability
- **Scope:** Main sources only.
- **Allowed form:** This closeable (a stream, reader, writer, channel, JAR or ZIP file, class loader or JDBC connection) is opened and used in the same expression, as the receiver of a call, an argument or a loop source, so nothing closes it: each call leaks a file handle or a connection, and on Windows the file stays locked. Open it in a try-with-resources header and use the variable (try (InputStream in = resource.getInputStream()) ... in.readAllBytes()). Returning it, storing it in a field of a closeable class, or passing it to a closeable wrapper (new BufferedReader(new InputStreamReader(in))) that is itself owned also matches. In-memory types (ByteArrayInputStream, StringReader, StringWriter, a closeable built from a byte or char array, with int offsets or lengths at most), streams owned elsewhere (System.in, a Socket, a Process, a servlet response), long-lived clients (the handedOffTypes property) passed to the constructor of an object that is returned or stored in a field, connections the framework binds to the transaction (the borrowedFactories property) and calls that close their argument (the closingSinks property) are not reported.
- **Exception:** If this is intended, add `{"rule":"pmd/UnclosedInlineResource","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unguardedcyclicrecursion"></a>

### `pmd/UnguardedCyclicRecursion`

In main sources: a method that calls itself, with the same number of arguments, with a value reached from its parameter through `getCause()`, `getCauses()`, `getSuppressed()`, `getParents()`, `getReferences()`, `getDependencies()`, `getDependents()`, `getDeps()`, `getImporters()`, `getImports()`, `getEdges()`, `getLinks()`, `getNeighbors()`, `getSupertypes()`, `getInterfaces()`, `getBases()`, `getBaseTypes()` or the matching fields (an element of the collection, taken through a `for` loop variable, a local or a lambda parameter; `getCause()` and `cause` also directly), with no visited set or depth: the method names nothing matching `depth`, `level`, `seen`, `visited`, `visiting`, `stack`, `memo`, `cache`, `limit`, `remaining`, `budget` or `ttl`, and uses no `Collection` or `Map` other than its own locals. A cycle overflows the stack, and a diamond is walked once per path. Parameters typed as parser or file trees (JavaParser, JDT, `com.sun.source` and `javax.lang.model` trees, DOM, Jackson `JsonNode`, Gson `JsonElement`, `File`, `Path`) and single-pointer walks (`getParent()`, `getSuperclass()`: a chain ends) are not reported. Allowed: pass a `Set` of visited values (`if (!visited.add(task)) return;`) or a depth limit. The TypeScript counterpart is `nitpicker/no-unguarded-cyclic-recursion`.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** This method calls itself with a value reached from its parameter through a reference that can lead back (dependencies, references, a cause chain, interfaces), and nothing remembers what it has visited. A cycle ends in a StackOverflowError, and a node shared by two paths (a diamond of interfaces, a shared dependency) is walked once per path, so the cost grows exponentially with depth. Pass a Set of visited values and return when the value is already in it (if (!visited.add(task)) return), or stop at a depth limit.
- **Exception:** If this is intended, add `{"rule":"pmd/UnguardedCyclicRecursion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-unguarded-cyclic-recursion`](typescript-nitpicker.md#eslint-nitpicker-no-unguarded-cyclic-recursion)

<a id="pmd-unguardedoptionlist"></a>

### `pmd/UnguardedOptionList`

In main sources: a flag literal (`-x`, `--name`) in the arguments of `new ProcessBuilder(...)`, `command(...)`, `Runtime.exec(...)`, `List.of(...)` or `Arrays.asList(...)` directly followed by `String.join(sep, list)` or `list.stream()...collect(Collectors.joining(...))`, when `list` is a local of the method built with `filter` or from `Files.list`, `walk`, `find`, `newDirectoryStream` or `File.listFiles`, the method starts a process (`new ProcessBuilder(...)` or `Runtime.exec(...)`), and the join is the only read of the list, so any size check or other use (`isEmpty()`, a stream, a loop) keeps it from being flagged. Lists from parameters are not flagged. An empty value makes most tools fall back to their default (every file) or reject the run.

- **Labels:** bug
- **Scope:** Main sources only.
- **Allowed form:** This option of a process the method starts takes its value from a list that a filter or a directory listing in this method can leave empty, and nothing checks its size. With an empty list the tool gets an empty value (--dir ""), and most tools then fall back to their default (the working directory, every file) or reject the run. Check the list first (if (dirs.isEmpty()) return) and skip the option, or the run, when it is empty.
- **Exception:** If this is intended, add `{"rule":"pmd/UnguardedOptionList","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-unguarded-option-list`](typescript-nitpicker.md#eslint-nitpicker-no-unguarded-option-list), [Python counterpart `unguarded-option-list`](python-nitpicker.md#python-rules-unguarded-option-list)

<a id="pmd-unguardedrecursionentry"></a>

### `pmd/UnguardedRecursionEntry`

In main sources: a method of a class that enters a recursion through a method it shares with a sibling (both call it, and it calls both back within two calls), while only the sibling uses a `Set` or `Map` field keyed by its own parameter (`add`, `contains`, `containsKey`, `put`, `putIfAbsent`, `get`, `getOrDefault`, `remove`, `merge`, `computeIfAbsent`). The reported method does not touch that field and does not call the sibling itself. A turn that comes in through it is never refused, so nested input redoes the whole recursion each time. Allowed: check the same guard in every entry point, or route the entry point through the guarded sibling.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This method enters the same recursion as a sibling method of the class (both call a method that calls them back), but only the sibling checks a re-entry guard (a visited set, an in-progress map, a turn counter or a memo) before going on. A turn that comes in through this method is never refused, so nested input makes each turn redo the whole recursion and the work grows exponentially. Check the same guard here, or route this entry point through the guarded sibling.
- **Exception:** If this is intended, add `{"rule":"pmd/UnguardedRecursionEntry","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-unguarded-recursion-entry`](typescript-nitpicker.md#eslint-nitpicker-no-unguarded-recursion-entry)

<a id="pmd-unorderedquery"></a>

### `pmd/UnorderedQuery`

In main sources: a page of rows taken with no ORDER BY: a string literal or a `+` concatenation that starts a `select` or `with` and has `limit`, `offset` or `fetch` with no `order by` anywhere in it, or an `array_agg`/`json_agg`/`jsonb_agg` with no `order by`; `setMaxResults`/`setFirstResult` on a query created in the same method from such a text (a literal, or a local or field that holds one) or from a criteria query that never calls `orderBy`; and a two-argument `PageRequest.of` or `PageRequest`/`Pageable.ofSize` passed to `findAll`, directly or through a local. `setMaxResults(1)` on a count or constant, a limit of 1 or 2 on a query that is read only through `getResultList()` and whose result is only tested with `isEmpty()`, `size()`, `stream().count()`, `findAny().isPresent()` or `findFirst().isPresent()` (also when `setMaxResults` is its own statement on a local query), an SQL `limit` in literal query text with a single `select` whose result is only counted, and `setFirstResult(0)` pass, as does `setMaxResults` on a query with a single entity or table whose whole `where` clause equates its `id` (a JPQL query selecting the entity itself), and `setMaxResults(2)` where the next statement is an `if (list.size() > 1)` that throws; offset paging stays reported.

- **Labels:** bug, persistence
- **Scope:** Main sources only.
- **Allowed form:** This query takes a page of rows (setMaxResults, setFirstResult, an unsorted PageRequest passed to findAll, or SQL LIMIT, OFFSET or FETCH) or builds an array_agg, json_agg or jsonb_agg list with no ORDER BY, so which rows come back, and in which order, is up to the database and can change between runs. Order on a unique key, or add a tie-breaker after a non-unique key: order by a.createdAt desc, a.id in the query text, criteria.orderBy(...), PageRequest.of(page, size, Sort.by("createdAt", "id")), or json_agg(t.name order by t.name). Offset paging without an order skips or repeats rows between pages. setMaxResults(1) or LIMIT 1 is fine when the query selects only a constant or a count; setMaxResults(1) or (2) is fine when the result is only tested with isEmpty(), size(), stream().count(), findAny().isPresent() or findFirst().isPresent(), setMaxResults is fine when the whole where clause matches the id of the one entity or table read and a JPQL query selects the entity itself, setMaxResults(2) is fine when the next statement throws on size() > 1, and an SQL limit is fine when its rows are only counted in literal query text with a single select (no subquery). An exception fits only a query whose rows come back in one order anyway, or a nested list that is a set whose callers never depend on its order.
- **Exception:** If this is intended, add `{"rule":"pmd/UnorderedQuery","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unquotedregexvalue"></a>

### `pmd/UnquotedRegexValue`

In main sources: a runtime `String` in the regex argument of `String.split`, `splitWithDelimiters`, `matches`, `replaceAll` or `replaceFirst`, or a runtime `String` joined with `+` into the pattern of `Pattern.compile` or `Pattern.matches`, not wrapped in `Pattern.quote`. A value is runtime when it reads a parameter, a local variable or a field that is not `static final` (an `UPPER_CASE` name counts as a constant); compile-time constants, numbers and calls that read no variable (`System.lineSeparator()`) pass. A whole pattern passed on its own to `Pattern.compile(pattern)` passes, and so does a value right after a literal that ends in a hand-written escape (`"\\" + separator`); that escape covers only the first character, so the form is meant for one-character values. A variable whose name ends in `regex`, `regexp`, `pattern` or `expression`, passed on its own, is meant as a whole pattern and passes; joined into a larger pattern it is still reported. A delimiter read from configuration and passed to `split` is reported as `pmd/ConfiguredRegexDelimiter` instead.

- **Labels:** bug, security
- **Scope:** Main sources only.
- **Allowed form:** Wrap the runtime value in Pattern.quote(value), also when you join it into a Pattern.compile pattern, and use replace(text, replacement) instead of replaceAll for a literal replacement; a value meant as a whole pattern goes to Pattern.compile(pattern) on its own. String.split, matches, replaceAll and replaceFirst compile their argument as a regex, so a dot, pipe, dollar sign or other metacharacter in the value changes what matches.
- **Exception:** If this is intended, add `{"rule":"pmd/UnquotedRegexValue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unsafestopflag"></a>

### `pmd/UnsafeStopFlag`

In main sources: a non-final, non-`volatile` `boolean` field of a class that extends `Thread` or implements `Runnable` or `Callable`, read in the condition of a `while`, `do` or `for` loop of its `run`, `call`, `doRun`, `runLoop` or `loop` method, or in an `if (flag) break;` or `if (flag) return;` that is a direct statement of the loop body and assigned in another method (`running = false;` in `disable()`). Without a happens-before edge the JIT may read the flag once and keep it in a register, so the loop never sees the write and the shutdown hangs or the worker spins forever. Declare the field `volatile`, use an `AtomicBoolean`, or take one lock around every read and write. Allowed: a `volatile` field, an `AtomicBoolean`, a flag whose every read and write is inside `synchronized` (a synchronized method or block), a flag written only by the loop's own method, a class that is not a `Thread`, `Runnable` or `Callable`, and a write to a parameter or local of the same name. Only classes that extend `Thread` or implement `Runnable` or `Callable` are read. A flag read through a getter in the loop condition, a flag tested deeper in the loop body, and classes started through a lambda or an anonymous `Runnable` are not read.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** This boolean flag is polled in the loop of run() or call() and set from another method, but it is neither volatile nor guarded by one lock. Without a happens-before edge the JIT may read it once and keep it in a register, so the loop never sees the write and the shutdown hangs or the worker spins forever; the class compiles and passes on a fast machine. Declare it volatile (private volatile boolean running = true), use an AtomicBoolean, or read and write it under the same lock. An exception fits a flag that is written only after the thread has stopped, or one that is confined to a single thread by design.
- **Exception:** If this is intended, add `{"rule":"pmd/UnsafeStopFlag","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-unsynchronizedsharedcollection"></a>

### `pmd/UnsynchronizedSharedCollection`

In main sources: a `HashMap`, `ArrayList`, `HashSet`, `LinkedList`, `TreeMap`, `WeakHashMap`, `ArrayDeque` or `PriorityQueue` field created by the class and changed (`add`, `put`, `remove`, `clear`, `addAll` and the like) outside a lock, outside constructors and initializers, when the class shows several threads use it: the change is in a lambda handed to an executor's `submit`/`execute`/`schedule*`, to `CompletableFuture.runAsync`/`supplyAsync`/a `*Async` stage or to `new Thread` while the field is also used outside that lambda, or it is in a public or protected method that takes no lock while another method of the class changes the same field under `synchronized` (a block or a method). Writers lose entries, readers throw `ConcurrentModificationException`. Use `ConcurrentHashMap`, `ConcurrentHashMap.newKeySet()` or `CopyOnWriteArrayList`, or take the same lock everywhere. Allowed: a field only one thread touches; a lambda or method under `synchronized` or a `Lock`. Executors held in a field the class does not create (injected) are not read, and other classes' fields are not tracked. Also allowed: tasks of a single-thread executor field (`newSingleThreadExecutor`, `newSingleThreadScheduledExecutor`, `newFixedThreadPool(1)`, `newScheduledThreadPool(1)`); a `new Thread` joined in the same method; methods named `init*`, `setup*`, `configure*`, `load*`, `populate*`, `build*` or annotated `@PostConstruct`, `@BeforeEach`, `@EventListener`; a lambda passed to a method whose name contains `lock` or `synchronized`.

- **Labels:** bug, async
- **Scope:** Main sources only.
- **Allowed form:** This plain collection field (HashMap, ArrayList, HashSet and the like) is changed here without a lock, while the same class shows other threads use it: the change runs in a task handed to an executor, scheduler, thread or CompletableFuture, or other methods read the field under synchronized. Concurrent writers lose entries, readers throw ConcurrentModificationException and a HashMap can loop forever. Use ConcurrentHashMap, ConcurrentHashMap.newKeySet() or CopyOnWriteArrayList (for rarely changed listener lists), or take the same lock around every read and write. An exception fits a field that only one thread ever touches.
- **Exception:** If this is intended, add `{"rule":"pmd/UnsynchronizedSharedCollection","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-uricreatedynamic"></a>

### `pmd/UriCreateDynamic`

In main sources: `URLDecoder.decode(text, charset)` (it throws `IllegalArgumentException` on a stray `%`) and `URI.create(text)` where `text` is not a compile-time constant (a literal, a text block, a `static final` constant or constants joined with `+`), and the method reference `URI::create`. A call in a `try` whose `catch` takes `IllegalArgumentException`, `RuntimeException`, `Exception` or `Throwable` is not flagged when the `try` is in the same method, constructor or initializer; lambdas inside the `try` count, an anonymous or local class does not.

- **Labels:** bug, security
- **Scope:** Main sources only.
- **Allowed form:** URI.create throws IllegalArgumentException on a space, a non-ASCII character or any other character that is not encoded, and URLDecoder.decode throws it on a percent sign that does not start a valid escape (100%.png), so one odd stored, user or header value turns this call into an error response. Build the URI with an encoding builder (UriComponentsBuilder.fromUriString(base).path(path).queryParam(name, value).encode().build().toUri(), or new URI(scheme, host, path, fragment)), or parse the text where the failure is handled: new URI(text) with URISyntaxException caught, or URI.create(text) or URLDecoder.decode(text, charset) in a try that catches IllegalArgumentException. A constant or a project helper that does one of these is fine. A value read from configuration at startup also matches, because a bad value fails only at runtime.
- **Exception:** If this is intended, add `{"rule":"pmd/UriCreateDynamic","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-urlpathusedasfile"></a>

### `pmd/UrlPathUsedAsFile`

In main sources: the result of `java.net.URL.getFile()` or `getPath()` (also of `getResource(...)`), maybe after `replace`, `substring` or another call on it, or through one local variable that is never assigned again, passed to a `File`, `FileInputStream`, `FileOutputStream`, `FileReader`, `FileWriter` or `RandomAccessFile` constructor, `Paths.get`, `Path.of` or `FileSystem.getPath`. Both return the percent-encoded path, so a directory with a space (`%20`) or another character that URLs encode gives a path that does not exist. Use `new File(url.toURI())` or `Path.of(url.toURI())`, or `URLDecoder.decode(...)` for a `file:` URL (a result inside the arguments of another call, such as `decode`, is not followed). Allowed: a path used only for logging or as a map key, a `jar:` URL opened as a stream or a `FileSystem`, and the fallback after a failed `toURI()` (inside a `catch` of `URISyntaxException`, `IllegalArgumentException` or `UnsupportedEncodingException`, or in a method that itself calls `toURI()` or `URLDecoder.decode`).

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Allowed form:** URL.getFile() and URL.getPath() return the percent-encoded form of the path, so a directory with a space (%20) or another character that URLs encode gives a path that does not exist on disk, and the file looks missing. Convert the URL instead: new File(url.toURI()) or Path.of(url.toURI()), or URLDecoder.decode(path, StandardCharsets.UTF_8) when the URL is known to be a file: URL. An exception fits for a jar: URL that is opened as a FileSystem or read as a stream.
- **Exception:** If this is intended, add `{"rule":"pmd/UrlPathUsedAsFile","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-validationprovidermissing"></a>

### `pmd/ValidationProviderMissing`

In main sources, read across the module: the `@SpringBootApplication` or `@EnableAutoConfiguration` class of an application that asks for validation (`@Valid` or `@Validated` on a controller, message or GraphQL parameter, or `@Valid` or a constraint on a method parameter of a `@Validated` class) and has constraints, when neither its compile nor its runtime class path holds a Bean Validation provider (`META-INF/services/jakarta.validation.spi.ValidationProvider`, or the `javax` one before Spring Boot 3). One finding per module. Not reported: a module with no application class, where the application supplies the provider; a class path that could not be resolved; a module whose main sources name `SpringBootServletInitializer` (the server may bring the provider), a validator of their own (`LocalValidatorFactoryBean`, `SmartValidator`, `ValidationProvider`, Spring's `Validator`, or a call to `setValidator`, `addValidators` or `replaceValidators`) or `io.avaje.validation`.

- **Labels:** bug, reliability
- **Scope:** Main sources only.
- **Why it is on:** One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath.
- **Allowed form:** Add spring-boot-starter-validation. If a provider is there but for the other namespace (javax or jakarta), drop its pinned version. The annotations alone check nothing: Spring looks for a Bean Validation provider such as Hibernate Validator when it starts, and without one it goes on and ignores every @Valid and @Validated.
- **Exception:** If this is intended, add `{"rule":"pmd/ValidationProviderMissing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-wallclockboundintest"></a>

### `pmd/WallClockBoundInTest`

In tests: an upper limit under one second on measured wall-clock time: `assertTrue(elapsed < n)` (also `<=`, and `n > elapsed`) or AssertJ `assertThat(elapsed).isLessThan(n)` or `isLessThanOrEqualTo(n)`, where `elapsed` is `System.currentTimeMillis() - start` (`n` under 1,000) or `System.nanoTime() - start` (`n` under 1,000,000,000), inline or in a local variable, and `start` holds an earlier read of the same clock; `assertTimeout` and `assertTimeoutPreemptively` with `Duration.ofMillis(n)` under 1,000; `@Timeout(value = n, unit = MILLISECONDS)` under 1,000 and JUnit 4 `@Test(timeout = n)` under 1,000. Not flagged: a limit of a second or more (a hang guard), a comparison with a deadline, an `assertTimeout` inside `assertThrows` (the test expects the limit to be hit), and `@Disabled` or `@Ignore` tests.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This test fails when the machine is slow: it puts a limit of under one second on measured wall-clock time, and a busy CI runner, a garbage collection pause or a cold cache can take longer than that. Assert the behaviour instead (the calls made, a counter of the work done) and keep speed checks in a benchmark. A limit of a second or more that only guards against a hang is allowed.
- **Exception:** If this is intended, add `{"rule":"pmd/WallClockBoundInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-weakassertionintest"></a>

### `pmd/WeakAssertionInTest`

In tests: a check that passes for almost any value. Presence: `assertNotNull` (JUnit 4, JUnit 5, TestNG), AssertJ `isNotNull()`, Hamcrest `notNullValue()`, `not(nullValue())`. Non-empty: `assertTrue(c.size() > 0)` (also `>= 1`, `0 < c.size()`, `length()`, an array `length`), `assertFalse(c.isEmpty())`, `assertNotEquals(0, c.size())`, AssertJ `isNotEmpty()`, `isNotBlank()`, `hasSizeGreaterThan(0)`, `hasSizeGreaterThanOrEqualTo(1)` and `assertThat(c.size()).isPositive()`, `isNotZero()`, `isGreaterThan(0)`, Hamcrest `not(empty())`, `not(emptyString())`. Called only: Mockito `verify(m).f(...)`, `verify(m, times(n)).f(...)`, `verify(m, atLeastOnce()).f(...)` and `then(m).should().f(...)` whose arguments are all `any()`, `any(Foo.class)`, `anyString()` or another `any*` matcher. AssertJ chains are judged as a whole: one exact link (`hasSize(n)`, `containsExactly(...)`, `isEqualTo(literal)` against a pinned or checked value) makes the chain exact in any order, while a chain whose only equality link compares against a computed, unchecked value stays reported. A weak value check that guards a later exact assertion on the same local, parameter, field or a local derived from it is not reported, provided the exact check runs after the guard without a condition the guard is not under: not in a loop, switch, lambda (except an `assertAll` argument), other branch, local or anonymous class, or a `try` with a `catch`, unless the guard is inside it too. A field counts the same with and without `this.` unless a local or parameter takes its name. In an `&&`, the exact operand itself has to read the guarded value, and a value compared with itself (`r.count() == r.count()`, `assertThat(r).isEqualTo(r)`) confirms nothing. A guard on a call that reads (`get`, `getX`, `find`, `load`, `fetch`, `peek`, `lookup`, an accessor named by a noun such as `nextOffsets()`) is also confirmed by an exact check of the same call, with the same receiver and arguments (`assertNull` included), wherever that check runs after the guard without depending on another way through an `if`, `switch` or `catch`. A value handed to a check is confirmed too: a method of the same class whose body pins that parameter (also through another helper), or a method out of sight named `assert...`, `verify...`, `check...`, `expect...` or `require...` (a not-null or presence check does not count, nor does a Mockito verification whose arguments are all `any*` matchers). A guard on a call that acts or takes, such as `assertNotNull(service.run())` or `queue.poll()` followed by a second call, a guard on a call result before a loop over it, a guard whose value is reassigned (local, field or member such as `this.fr` or `h.value`) before the exact check, and a guard followed only by another weak check stay reported. Also not reported: `never()`, `times(0)`, `atMost`, and a mock call with no arguments or with a real argument. `assertTrue(x != null)`, `assertTrue(c.size() != 0)` and `assertTrue(!c.isEmpty())` stay with PMD `SimplifiableTestAssertion`, whose hint points to the exact value as well.

- **Labels:** tests
- **Scope:** Test sources only.
- **Allowed form:** This check passes for almost any value: a not-null, non-empty or size-above-0 check, or a verify with only any() arguments. Assert the exact value, contents or length, such as assertEquals(List.of("a", "b"), items), and the call arguments. An exception fits only when the value cannot be pinned.
- **Exception:** If this is intended, add `{"rule":"pmd/WeakAssertionInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-weakhash"></a>

### `pmd/WeakHash`

Use SHA-256 or stronger; for passwords use a password encoder such as bcrypt or Argon2. MD5 and SHA-1 can be intended for a checksum or ETag that protects nothing.

- **Labels:** security
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/WeakHash","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-weakhmac"></a>

### `pmd/WeakHmac`

Sign with HMAC-SHA256: Mac.getInstance("HmacSHA256") (or Hashing.hmacSha256, HmacAlgorithms.HMAC_SHA_256). HMAC-SHA1 stays allowed where a protocol fixes it; HMAC-MD5 is not.

- **Labels:** security
- **Scope:** Main sources only.
- **Exception:** If this is intended, add `{"rule":"pmd/WeakHmac","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-wholelistjsontext"></a>

### `pmd/WholeListJsonText`

In main sources: `Files.writeString` or `Files.write` of `ObjectMapper.writeValueAsString(list)`, `String.join(separator, list)` or `list.stream().collect(Collectors.joining(...))` (directly or through a local), where the list grows with the input (a local filled with `add` or `addAll` in a loop, or a collection named `results`, `findings`, `files`, `rows` or `records`, alone or as the end of a camel-case name such as `reportFiles`), and `ObjectMapper.readValue(Files.readString(...))` or `readValue(Files.readAllBytes(...))` into a collection.

- **Labels:** performance, reliability
- **Scope:** Main sources only.
- **Allowed form:** This list grows with the input and is turned into one string (or read back from one) before it is written. A Java string holds at most about 2 billion characters, and below that the text still doubles the memory of the data. Write and read one element at a time: a JsonGenerator or SequenceWriter (one element per line) to write, a MappingIterator or a line reader to read.
- **Exception:** If this is intended, add `{"rule":"pmd/WholeListJsonText","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-whole-list-json-text`](typescript-nitpicker.md#eslint-nitpicker-no-whole-list-json-text)

<a id="pmd-workbeforeearlyexit"></a>

### `pmd/WorkBeforeEarlyExit`

In main sources: a local followed right away by an `if` without `else` whose branch ends in `return`, `break`, `continue` or `throw`, where neither the condition nor the branch reads the local, and the condition makes no calls. The local holds in-memory work: a stream pass (`stream()...toList()`, `collect`, `count`, `anyMatch` and similar) or a copy of a collection or map. Inside a loop body, an iterating lambda or a `visit*` method, a local set from a lookup or computation (`resolve`, `find`, `lookup`, `compute` and similar, with arguments that make no calls) is reported too, and the condition may make calls that do not change state (`if (!project.contains(call.owner())) continue;` after `var signature = resolveOverload(call);`). Every pass that takes the exit pays for the work and throws it away. PMD `PrematureDeclaration` skips this case because it treats every call as impure.

- **Labels:** performance
- **Scope:** Main sources only.
- **Allowed form:** This local is worked out before the early exit on the next line, which leaves without reading it, so every pass that takes the exit pays for the call and throws the result away. Move the declaration below the exit; keep it here only if its exception must be raised on that path too.
- **Exception:** If this is intended, add `{"rule":"pmd/WorkBeforeEarlyExit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-work-before-early-exit`](typescript-nitpicker.md#eslint-nitpicker-no-work-before-early-exit), [Python counterpart `work-before-early-exit`](python-nitpicker.md#python-rules-work-before-early-exit), [Rust counterpart `no-work-before-early-exit`](rust-nitpicker.md#rust-rules-no-work-before-early-exit)
