# Threads, I/O and remote calls

Part of the [nitpicker-java](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- Threads: no `synchronized`, `wait` or `notify`. Lock with a private final `ReentrantLock`
  (`lock()` right before `try`, `unlock()` in `finally`) and wait on a `Condition` from it
  (`await()` in a loop, `signalAll()`).
- Release a lock in `finally` with `unlock()` on the same receiver that `lock()` took
  (`finally { lock.unlock(); }`, `rwLock.readLock().unlock()`); a `lock()` there takes it a second
  time and nothing releases it (`pmd/LockInFinally`).
- Output: no `System.out`/`System.err` and no `printStackTrace()`. Log with
  `System.getLogger(Foo.class.getName())`, or the project's logger. A command-line program takes a
  `PrintStream`, `Writer` or `Appendable` parameter and writes to it; only `static void main`
  passes `System.out`/`System.err` (`new Cli(System.out).run(args)`, `System.out::print`), and
  that hop is not a finding and needs no test; branches in `main` still count.
- A logger field names the class that declares it: `LoggerFactory.getLogger(Orders.class)` in `Orders`, not the
  class it was copied from (`pmd/LoggerForOtherClass`); `MethodHandles.lookup().lookupClass()` and `getClass()`
  are fine too.
- Give a logged exception no `{}` of its own: `log.warn("Failed for {}", id, e)` keeps the stack trace,
  `log.warn("Failed for {} due to {}", id, e)` prints only `e.toString()`. In an SLF4J or Log4j 2 message
  write `{}`, not `%s`, `%d` or `{0}` (`pmd/LogPlaceholderSlip`).
- Fan-out: bound concurrent remote or message calls. Run the tasks on a fixed pool
  (`Executors.newFixedThreadPool(8)`), take a `Semaphore` permit around each call, or work through
  fixed-size batches; never `supplyAsync` per element on the default pool or a cached or
  virtual-thread executor. Reactor: `flatMap(this::fetch, 8)` or `concatMap`, never
  `Flux.fromIterable(items).flatMap(this::fetch)` or `Mono.zip` over a list built per element.
- Data access: never call a repository, JDBC connection, `EntityManager` or HTTP client once per loop item
  (`ids.forEach(id -> repository.findById(id))`): fetch or write all items at once (`findAllById`, `saveAll`,
  `where id in (...)`, one batched request), `pmd/IoCallInLoop`. Paging, polling and retry loops are fine.
- Helpers count: a helper that reads or writes through a repository or client is a data access too, so
  `ids.forEach(id -> loader.load(id))` is reported (`effects/IoCallInLoop`, with the path of calls), also when the helper
  lives in another module of the build; give the helper the whole list. Writes flushed in steps
  (`if (++n % 50 == 0) { em.flush(); em.clear(); }`) and a batch filled in the loop and queried when full are fine.
- Accumulators: never rebuild a collection from itself on each step (`all = Stream.concat(all.stream(), ...).toList()`,
  `byId = new HashMap<>(byId)` in a loop); collect once, or fill one mutable collection (`effects/AccumulatorCopyInLoop`).
- Lazy relationships: read the relationship of each element of a query result only after the query fetched it
  (`@EntityGraph`, `JOIN FETCH`, `@BatchSize`, or a projection), never `invoice.getCustomer().getName()` per invoice
  of `findAll()` (`effects/LazyRelationInLoop`).
- Remote calls: make an HTTP or RPC call before a `@Transactional` method or `TransactionTemplate` starts or after it
  commits, and never while holding a lock (`synchronized`, `ReentrantLock`): copy what you need out of the lock first
  (`effects/RemoteCallInTransaction`, `effects/RemoteCallUnderLock`).
- Retries: a call that retries (`@Retryable`, `RetryTemplate`, Failsafe, a retry loop) writes idempotently: a Stripe
  idempotency key, an upsert, a message deduplication id, or retry only the read (`effects/RetryWithoutIdempotency`).
- Database and broker: never write a row and publish a message in one method; write the message to an outbox table in
  the same transaction and let a relay publish it (`effects/DualWriteWithoutOutbox`).
- Check, then write: when a read decides a write (`if (users.existsByEmail(e)) throw ...; users.save(...)`, a count
  against a limit, `findByEmail(e).orElseGet(() -> users.save(...))`), make it atomic: read with `@Lock` inside a
  transaction, a `@Version` column, an upsert or a unique constraint (`effects/CheckThenWriteWithoutLock`). Two or more
  repository writes in one public method need `@Transactional` (`pmd/SpringMultiWriteWithoutTransaction`).
- GraphQL fields: a `@SchemaMapping` or `@DgsData` resolver of a non-root type runs once per parent, so it never calls
  a repository or client itself; use `@BatchMapping` or a `DataLoader` (`effects/GraphqlFieldPerParent`).
- Reactive pipelines: never look up each element of a list inside `Flux.fromIterable(items).flatMap(...)`; fetch all
  elements with one call and join in memory (`effects/ReactiveLookupPerElement`).
- Bulk changes: never load rows only to set the same value on each and save them, or to delete them; use one
  `@Modifying @Query` update or delete, or `deleteAllInBatch` (`effects/RowsChangedInMemory`).
- Reads: never load whole entities to read one column (`findByTeam(id).stream().map(User::getEmail)`; select a
  projection) or to test existence (`countByEmail(e) > 0`, `findByEmail(e).isPresent()`; use `existsByEmail`)
  (`effects/EntityLoadedForOneColumn`, `effects/EntityLoadedForExistence`).
- Optimistic-lock retries: read the row by id and apply the change inside the retried scope (`Mono.defer`, the loop
  body, or a `@Retryable` method that takes the id); never resend the object that conflicted (`effects/RetryWithStaleObject`).
- Async methods: do not return `immediateFuture`/`completedFuture` of a database or HTTP call made on the calling thread
  (submit it to an executor or make the method synchronous), and do not wait with `.get()`/`.join()` on `fooAsync()` when
  `foo()` exists (`effects/AsyncMethodDoesBlockingWork`, `effects/WaitOnAsyncTwin`).
- Work after a save: inside a transaction, never hand a new row's id or entity to an `@Async` method, an `@Async`
  `@EventListener` or an executor that looks the row up: it can run before the commit and find nothing. Publish an event
  for a `@TransactionalEventListener`, or start the work in `TransactionSynchronization.afterCommit`
  (`effects/AsyncReadBeforeCommit`).
- Jobs: in a `@Scheduled` method, a batch `@KafkaListener`, a `@SqsListener` or a Quartz `execute`, catch the failure of
  each item inside the loop and record it (or enqueue one job per item), so one failing item does not skip the rest
  (`effects/JobLoopWithoutItemIsolation`).
- Soft delete: a read of an entity with a `deletedAt`, `deleted` or `archived` flag repeats the condition the project's
  other reads use, or the entity carries `@SQLRestriction` (or `@Where`, `@FilterDef`)
  (`effects/SoftDeleteFilterMissing`).
- Soft delete in memory: a loop or stream over an entity's collection (`basket.getItems()`) skips the deleted items the
  way the project's other loops do, or the collection carries `@SQLRestriction`, `@Where` or `@Filter`
  (`effects/DeletedItemInMemory`).
- Auth: a route handler carries the authorization annotation the project's other handlers carry, on the method or the
  controller (`effects/HandlerWithoutAuth`).
- An override that hands the work to another object keeps the base class's state right: it also calls `super`, or
  overrides the methods that read that state (`effects/OverrideDropsBaseState`).
- After a `@Modifying` query changes the row of an entity the transaction already loaded, loading it again gives the
  old values. Put `clearAutomatically = true, flushAutomatically = true` on the query or call
  `entityManager.refresh(entity)` (`effects/EntityReloadedAfterBulkUpdate`).
- A stored balance, stock or counter: change it in one statement (`set a.balance = a.balance + :amount`), or read the
  row with `@Lock(LockModeType.PESSIMISTIC_WRITE)` in the same transaction, or give the entity a `@Version`. Reading it,
  adding in the code and saving loses one of two changes made at once, also inside `@Transactional`
  (`effects/LostUpdate`, report-only).
- Inject what does I/O into a component through its constructor, rather than reaching it through a static method,
  a `getInstance()` singleton or a static instance (`effects/StaticIoAccess`).
- A `CompletableFuture` that a listener completes is completed exceptionally on the failure path too
  (`client.onFailure(reply::completeExceptionally)`), or comes from an API that returns one itself, such as
  `CompletableFuture.supplyAsync(task, executor)` (`pmd/FutureWithoutException`).
- A result future, `AsyncResponse` or `DeferredResult` that a callback completes gets the failure too: return the
  composed stage, chain `.exceptionally(error -> ...)` that fails the result, or read the throwable in
  `handle`/`whenComplete` and call `completeExceptionally(error)`; a dropped `thenAccept(value -> result.complete(value))`
  or a `handle((value, ex) -> ...)` that never reads `ex` leaves the caller waiting (`pmd/CompletionWithoutFailurePath`).
- A `thenAccept`, `thenApply`, `whenComplete` or other stage without the `Async` suffix never waits inside its lambda
  (`join()`, `get()`, `await()`, `take()`, `Thread.sleep`): it runs on the thread that completed the source, often an
  I/O thread. Use `thenAcceptAsync(fn, executor)`, `getNow`, or return the next stage from `thenCompose`
  (`pmd/BlockingInCompletionStage`).
- A `close()`, `@AfterEach` or `@PreDestroy` method that releases several resources uses one try-with-resources or
  `try`/`finally` per release, never `a.close(); b.close();` in sequence (`pmd/CleanupSkippedOnFailure`).
- A `close()` or `stop()` that releases a collection of delegates in a loop closes each one in its own `try`/`catch`,
  collects the failures and rethrows the first with the rest suppressed, never `for (d : delegates) d.close();`
  (`pmd/CleanupLoopStopsOnFailure`).
- A constructor that creates a thread pool, `Timer` or opens a file or connection does it as its last step, or wraps the rest
  of the constructor in `try`/`catch (RuntimeException | Error e)` that shuts the resource down and rethrows
  (`pmd/ConstructorLeaksResourceOnFailure`).
- A cleanup call in a `catch` that rethrows (`rollback()`) sits in its own `try`
  that adds its failure to the original with `addSuppressed`, or logs it, so the real cause is the one that propagates
  (`pmd/CleanupThrowReplacesFailure`).
- A `close()` or `stop()` that calls a field only `open()` or `start()` assigns checks it for null first and resets it
  (`if (cursor != null) { cursor.close(); cursor = null; }`), or the class creates the resource in its constructor
  (`pmd/CloseDereferencesUnopenedField`).
- A `close()` that clears a map of pending futures completes every entry first
  (`pending.values().forEach(f -> f.completeExceptionally(...))`), so no caller waits forever
  (`pmd/PendingFuturesNotFailedOnClose`).
- A class that creates a `ScheduledExecutorService` or `Timer` shuts it down in `close()` (`shutdown()` then
  `awaitTermination`, or `cancel()`), `pmd/TimerNotStoppedOnClose`.
- A concurrent map whose values are collections stores concurrent values
  (`map.computeIfAbsent(key, k -> ConcurrentHashMap.newKeySet()).add(item)`) or changes them inside `compute`
  or `merge`, never a plain `HashSet` or `ArrayList` changed after `computeIfAbsent` returns it
  (`pmd/PlainCollectionInConcurrentMap`).
- A plain `HashMap`, `ArrayList` or `HashSet` field that a class changes from an executor, scheduler or
  `CompletableFuture` task, or in one method while another changes it under `synchronized`, is a concurrent
  collection (`ConcurrentHashMap`, `CopyOnWriteArrayList`) or is locked on every read and write
  (`pmd/UnsynchronizedSharedCollection`).
- A stop or running flag that a `Thread` or `Runnable` polls in `while (running)` and another method clears is
  `volatile` (or an `AtomicBoolean`, or read and written under one lock); a plain `boolean` may never be seen
  as changed (`pmd/UnsafeStopFlag`).
- A concurrent map is not checked and then used again for the same key (`containsKey` then `put` or `get`,
  `get(k) == null` then `put`): use `computeIfAbsent`, `putIfAbsent`, `getOrDefault`, or read once into a local
  (`pmd/ConcurrentMapCheckThenAct`).
- An atomic field is updated with one atomic call (`incrementAndGet`, `updateAndGet`, `accumulateAndGet`), and a
  check then act on an atomic flag is `if (flag.compareAndSet(false, true))`, never `x.set(f(x.get()))` or
  `if (!flag.get()) { flag.set(true); ... }` (`pmd/AtomicGetThenSet`).
- Parallel streams: a `parallelStream()` lambda never adds to or puts into a plain `ArrayList`, `HashMap`,
  `HashSet` or `StringBuilder` created outside it: it races and loses elements. Build the result with
  `collect(Collectors.toList())`, `toList()` or `Collectors.toMap`, or use a concurrent collection
  (`pmd/ParallelStreamSharedMutation`).
- Parallel streams in a transaction: a `parallelStream()` lambda inside a `@Transactional` method runs on other
  threads, outside the transaction, so a repository, `EntityManager` or JDBC call in it opens its own transaction
  and lazy associations fail. Use `stream()`, or read first and compute in the parallel stage
  (`pmd/ParallelStreamInTransaction`).
- Parallel streams and the network: a `parallelStream()` lambda never sends an HTTP request or runs a JDBC
  statement, repository or `EntityManager` call: it runs on the common fork-join pool that every parallel stream and
  `CompletableFuture` shares, and the waits stall all of them. Use an executor sized for waiting
  (`supplyAsync(..., ioExecutor)`, then join), one batched call, or `stream()` (`pmd/ParallelStreamBlockingIo`).
- Thread pools: never create a fixed pool (`Executors.newFixedThreadPool`) in a local variable and drop it: its
  threads outlive the method and leak on every call. Share one pool (a field or an injected bean), or shut the local one down with
  try-with-resources or `shutdown()` in `finally` (`pmd/LocalExecutorNeverShutDown`).
- Futures: never start and wait in the same step: `map(id -> supplyAsync(...)).map(CompletableFuture::join)`
  and `supplyAsync(...).join()` run one task at a time. Collect the futures with `toList()` first, then join
  them in a second pipeline (`pmd/FutureJoinedWhereStarted`).
- Clear every `ThreadLocal` value and `MDC` key a servlet filter, interceptor, message listener, `@Scheduled` or
  `@Async` method, or `Runnable`/`Callable` sets: call `remove()` or `MDC.remove(key)` in a `finally` around the
  work (`chain.doFilter`, the task body), or use `MDC.putCloseable`, because pooled threads carry the value into
  the next request or task (`pmd/RequestThreadLocalNotCleared`).
- A private or package-private `ThreadLocal`, `InheritableThreadLocal` or Netty `FastThreadLocal` field that main
  code sets is also removed somewhere in main code: `remove()` in a `finally` around the work, or in
  `afterCompletion` of the interceptor that set it. A per-thread cache is `ThreadLocal.withInitial` with no `set`
  (`pmd/ThreadLocalNeverRemoved`).
- Never build a Spring component with `new` when it has injected fields, lifecycle callbacks or proxy annotations:
  inject the bean (`pmd/HandBuiltBean`).
- A service, repository, controller or component takes its outbound client as a constructor parameter and does not
  build one (`pmd/SelfBuiltClient`).
- In a Spring Security chain, write the narrower `requestMatchers` rule before the broader one: the first match wins,
  so `"/api/**"` before `"/api/admin/**"` leaves the admin rule unused (`pmd/SpringSecurityShadowedMatcher`).
- In a Spring Boot application with Actuator or tracing, build an HTTP client with its own timeouts from the injected
  `RestClient.Builder`, `WebClient.Builder` or `RestTemplateBuilder`, so its calls are still measured and traced
  (`pmd/HttpClientWithoutBootBuilder`).
- A class that is given a clock, random source, executor, HTTP client or JSON mapper uses that one in every instance
  method, not `System.currentTimeMillis()`, `new Date()`, `Math.random()`, the common pool or a new client, so a fake
  or a configured one passed in applies everywhere (`pmd/BypassedCollaborator`).
- Wrap the body of a task given to `scheduleAtFixedRate` or `scheduleWithFixedDelay` in a try that catches and logs
  `RuntimeException`, because one failed database or remote call otherwise cancels every later run without a log
  line (`pmd/ScheduledTaskStopsOnFailure`).
- A constant regex used in a loop or a stream lambda is compiled once, in a `private static final Pattern`, not
  by `matches`, `replaceAll` or `replaceFirst` on each element (`pmd/RegexCompiledInLoop`).
- A `static` field or a singleton bean's field does not hold a `SimpleDateFormat`, `DecimalFormat`, `Calendar`,
  `Matcher`, `Cipher`, `Mac`, `BeanWrapper` or retry back-off: use `DateTimeFormatter`, a `Pattern` constant with
  `pattern.matcher(text)` per call, a per-call instance or a `ThreadLocal` (`pmd/SharedStatefulHelperField`).
- A singleton bean, servlet or filter does not store a value built from a call's argument in an instance field
  (`this.currency = requestedCurrency` in a service method): keep it in a local, key it by caller in a concurrent
  map, or use a prototype-scoped bean (`pmd/CallValueStoredInSharedField`).
- A Netty `ByteBuf` that a method allocates, retains or encodes is released in a `finally` (`buf.release()`) or handed
  on (returned, stored, `ctx.write(buf)`, `out.add(buf)`), never only read and dropped (`pmd/BufferNeverReleased`).
- A pooled object (a class that recycles itself through a `Recycler` or `ObjectPool` handle) resets every field it
  assigns after creation before `handle.recycle(this)` (`position = null;`), or assigns it in every factory method
  (`pmd/PooledFieldNotReset`).
- A handle that a `thenCompose` or `thenApply` lambda receives (a ledger, a pooled connection, a channel) is released
  in `whenComplete` or `handle` so it also runs when a later stage fails, never only in a nested `thenApply`
  (`pmd/HandleReleasedOnlyOnSuccess`).
- A value held in a field of a second-level cached entity that is mapped with `@Type`, `@JdbcTypeCode` or
  `@Convert` is of a type that implements `Serializable` (the abstract base class or interface included), or the field is
  `transient` (`pmd/CachedEntityFieldNotSerializable`).
- A callback that removes its own entry from a shared `ConcurrentMap` removes only that value
  (`requests.remove(unit, future)`, `peersByAddress.remove(address, this)`), never `remove(key)`, which deletes a newer
  value stored under the same key (`pmd/RemoveByKeyDropsNewerValue`).
- A `CompletableFuture` field returned on later calls is reset when the attempt fails
  (`whenComplete`, or `AtomicReference.compareAndSet(future, null)`), `pmd/CachedFutureKeepsFailure`.
- A `Map`, `Set` or `List` field of a singleton bean that a method adds to per request is removed from when the
  request ends, or is a bounded cache. A Caffeine or Guava cache always gets a maximum size or an expiry
  (`pmd/UnboundedCollectionField`, a hint).
- Child processes: wait with a deadline and destroy the child when it runs over,
  `if (!process.waitFor(30, TimeUnit.SECONDS)) process.destroyForcibly()`, reading the output on
  another thread first; never `waitFor()` or `getInputStream().readAllBytes()` alone
  (`pmd/ProcessWaitWithoutTimeout`; a build wrapper that only runs a child to completion takes an exception).
- Check a filtered or listed list before passing it as an option value to a child process
  (`if (sources.isEmpty()) return`); an empty `--dir ""` makes most tools scan everything
  (`pmd/UnguardedOptionList`).
- Pass a class path to a child JVM through an argument file (`@args.txt`) or the `CLASSPATH` environment variable,
  not joined with `File.pathSeparator` into one argument, which stops the process from starting on a large build
  (`pmd/GrowingProcessArguments`).
- When a child process runs over its deadline and was started through a shell or launcher (`sh`, `cmd`, `npm`,
  `gradlew.bat`), destroy its descendants first: `process.descendants().forEach(ProcessHandle::destroyForcibly)`,
  then the process (`pmd/DestroyLeavesDescendants`).
- When an exception message has to shorten a tool's output or a stack trace, keep the end
  (`output.substring(Math.max(0, output.length() - 4000))`), not the start: the cause is printed last
  (`pmd/HeadCutErrorOutput`).
- Do not match a language keyword (`\\bcase\\b`) with a regex over raw source text: comments and strings match too.
  Use a parser or a tokenizer, or blank out comments and strings first (`pmd/KeywordRegexOverSource`).
- Decide whether a child process failed by its exit value, not by text on its standard error, which also carries
  warnings and notices such as the JVM's `Picked up JAVA_TOOL_OPTIONS` (`pmd/StderrAsFailure`).
- Waits for other work have a deadline: `future.get(30, TimeUnit.SECONDS)`, `latch.await(30, TimeUnit.SECONDS)`,
  `thread.join(30_000)`, `future.orTimeout(30, TimeUnit.SECONDS).join()`, and `mono.block(Duration.ofSeconds(30))`
  (also `blockOptional`, `blockFirst`, `blockLast`) or `mono.timeout(...).block()`; never without a limit
  (`pmd/UnboundedWait`, `pmd/ReactorBlockWithoutTimeout`; a command's `main` that waits for its work takes an exception).
- Wait for a future started earlier where its result is first used, not before independent work: start the task,
  do the other work, then `future.get(30, TimeUnit.SECONDS)`; the same for `thread.join()`
  (`pmd/EarlyWaitOnStartedWork`).
- HTTP calls: every request has a deadline. `HttpRequest.newBuilder(uri).timeout(...)` (or, for `sendAsync`,
  `orTimeout(...)` on the answer),
  `setReadTimeout` on an `HttpURLConnection`, `setDefaultRequestConfig(...)` on an Apache client
  builder, `readTimeout` on a JAX-RS `ClientBuilder`; not `URL.openStream()` or
  `HttpClients.createDefault()` (`pmd/HttpWithoutTimeout`).
- Pages of rows: a query that takes a page (`setMaxResults`, `setFirstResult`, `limit`, `offset`, an
  unsorted `PageRequest` passed to `findAll`) or builds an `array_agg`/`json_agg` list orders on a unique key:
  `order by a.createdAt desc, a.id`, `criteria.orderBy(...)`, `PageRequest.of(page, size, Sort.by("createdAt", "id"))`
  (`pmd/UnorderedQuery`).
- A list bound into a query (`setParameter("ids", ids)`, `findAllById(ids)`, `MapSqlParameterSource`) has an
  empty check first and goes in chunks (`Lists.partition(ids, 1000)`), or goes as one array parameter
  (`id = any(:ids)`): an empty list renders `in ()` and PostgreSQL takes at most 65,535 bound parameters
  (`pmd/UnboundedQueryArray`).
- Build shareable objects once: an `ObjectMapper`, `Gson`, `JAXBContext`, `ValidatorFactory` or
  `DateTimeFormatter.ofPattern("...")` goes in a `static final` constant, a final field or a `@Bean`,
  not inside a method that runs per call (`pmd/ReusableObjectPerCall`).
- Database queries have a deadline: with a database server in `spring.datasource.url`, set
  `spring.jpa.properties.jakarta.persistence.query.timeout`, `spring.transaction.default-timeout`,
  `spring.jdbc.template.query-timeout` or a driver `socketTimeout` (`spring/datasource-without-timeout`).
- Resources: try-with-resources for anything `Closeable`, also one used once: not
  `resource.getInputStream().readAllBytes()` or `load(new JarFile(root))`
  (`pmd/UnclosedInlineResource`). No `finally` that returns or throws.
- A `URL` becomes a file through `new File(url.toURI())` or `Path.of(url.toURI())`, never `new File(url.getFile())`
  or `Paths.get(url.getPath())`: both getters keep the percent-encoding, so a directory with a space is not
  found (`pmd/UrlPathUsedAsFile`).
- Directories are created with `Files.createDirectories(dir.toPath())`, which does not fail when the directory
  exists; a `false` from `File.mkdirs()` is not a failure by itself (another thread may have created it), so
  check `!dir.mkdirs() && !dir.isDirectory()` (`pmd/MkdirsResultAsFailure`).
- In main code, nothing with an outside effect runs while a class loads (`ClassLoadEffect`): no
  connection, request, file access, thread, pool, sleep or JVM-wide setting in a `static` field or
  block, an enum constant, or the constructor or initializer of a `static final INSTANCE = new X()`
  singleton, nor in a method of the class they call. Do the work in a method `main` or the
  framework calls after startup (a `@Bean` method, an `ApplicationRunner`) and pass the result in,
  or create it on first use in a lazy holder
  (`private static final class Holder { static final Db INSTANCE = new Db(); }`). Constants,
  loggers, `Pattern.compile` and collections stay static.
- Memory that grows with the input: keep a value worked out for one element of a loop in a local of
  the loop body, not in a map field that is never emptied (`pmd/PerItemCacheGrowth`); give a `java`
  command started per element or task a heap goal (`-XX:GCTimeRatio=4`) next to its `-Xmx`
  (`pmd/JvmHeapWithoutGoal`); and write or read a list that grows with the input one element at a
  time with `JsonGenerator`, `SequenceWriter` or `MappingIterator`, not as one string
  (`pmd/WholeListJsonText`).
