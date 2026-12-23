# Effects rules

Part of the [Java preset guide](../java-preset.md).

The `effects` tool reads the compiled main classes of every module, with the module's compile
classpath for supertypes, and reports what source patterns cannot see: I/O reached through the
project's own helpers (#435). It runs on
Gradle (`nitpickerEffects`) and Maven alike, and in the Kotlin preset on the Kotlin classes too ([Kotlin effects rules](../kotlin-preset/effects-rules.md)).
The rules run on the nitpicker engine (`engine/src/java/effects/`), once for the whole build after
the build tool has compiled it. The engine reads the class files itself and looks up JDK classes in a
JDK 17 or newer: the JVM that runs Gradle when it is new enough, else a JDK 17 toolchain (the same
lookup as the Checkstyle launcher); on Maven the project's JDK (`JAVA_HOME` or the `java` on the
`PATH`) when it is new enough, else a JDK 17 or newer found in the versioned `JAVA_HOME_<N>_X64`
variables, `~/.m2/toolchains.xml`, SDKMAN or the system JDK directories. When there is no such JDK,
no engine (no binary for the platform, or `NITPICKER_ENGINE=off`), or the engine fails, the run does
not fail and nothing falls back: each module's report says `{ "unavailable": ... }` and nitpicker
prints an `effects/effects-unavailable` notice saying the rules did not run and why. Class files the engine cannot read (newer than it supports) are counted
in `effects.json` (`skipped` for the module's classes, `unreadableLibraries` for the classpath) and
named in an `effects/effects-skipped-classes` notice; a module whose classes it could read none of
fails the run. A method with more than 30,000 instructions or 64 loops is not analyzed (its loops
would make the data-flow analysis cubic), and the engine stops analyzing after a time budget (240
seconds, the `timeBudgetSeconds` effects option): the report counts both under `degraded` and an
`effects/effects-degraded` notice names them, so a large module is checked in part rather than
failing. When 3 or more, and at least a tenth, of the parent types of the module's classes are on
no classpath entry (`unresolved` in the report), an `effects/effects-classpath-incomplete` notice
says the engine may miss clients and entities behind them. Each module is analyzed on its own, but
a helper in another module of the same build is followed: the class directories and jars of the
build's other modules on the module's compile classpath (Gradle project dependencies, Maven reactor
modules) are read as code for the helper kinds, never reported on, so
`loader.load(id)` per item reports whether `load` is in this module or the next one. A library
outside the build is seen through its classpath only, so its kind comes from the clients it
declares (a library interface annotated as a Feign, Spring HTTP interface or Retrofit client is
`remote`), not from its body. A call has a kind when its receiver's type, through its supertypes, is a known
client:

- `database`: Spring Data repositories (and their Kotlin extensions such as `findByIdOrNull`),
  `EntityManager` and JPA queries, JDBC `Statement`, `JdbcOperations`, `NamedParameterJdbcOperations`,
  `JdbcClient`, jOOQ `DSLContext` and records, Hibernate sessions and queries, `MongoOperations` and
  `MongoCollection`, Spring Data Redis operations, R2DBC `DatabaseClient`, Exposed, DynamoDB,
  MyBatis `SqlSession` and `@Mapper` interfaces, QueryDSL `fetch*`, the Neo4j driver `run`, the
  Cassandra `CqlSession` `execute`, Elasticsearch clients and Spring Data Elasticsearch operations;
- `remote`: `RestOperations`, `RestClient`, `WebClient`, `java.net.http.HttpClient`, OkHttp,
  Apache HttpClient 4 and 5, Feign, Spring HTTP interface and Retrofit interfaces of the project,
  Retrofit `Call.execute`/`enqueue`, JAX-RS `Invocation` and `SyncInvoker`, the Elasticsearch low-level `RestClient`,
  gRPC stubs, Ktor's `HttpClient`, every other AWS SDK v2 client;
- `message`: `KafkaOperations`, Kafka `Producer`, `AmqpTemplate`, RabbitMQ `Channel.basicPublish`,
  `JmsOperations`, JMS producers, `StreamBridge`, SQS and SNS clients and templates, Pub/Sub
  publishers, NATS publishes.

A project method has the kinds of the calls in its body, its lambdas and its anonymous classes,
plus those of the project methods it calls (a fixed point, so `loadOrder()` that calls
`orderRepository.findById()` is a `database` helper, and so is its caller); an interface or
abstract method has a kind when every project implementation has it
(#426). File system calls have no kind. Each
message names the path, as in "calls `OrderLoader.load()`, which calls `OrderRepository.findById()`",
leads with the allowed form, and ends with the exception route
`{ "rule": "effects/<Rule>", "paths": [...], "reason": "..." }`, where `<Rule>` is one of
`IoCallInLoop`, `AccumulatorCopyInLoop`, `LazyRelationInLoop`, `RemoteCallInTransaction`,
`RemoteCallUnderLock`, `RetryWithoutIdempotency`, `DualWriteWithoutOutbox`, `GraphqlFieldPerParent`,
`ReactiveLookupPerElement`, `RowsChangedInMemory`, `EntityLoadedForOneColumn`, `EntityLoadedForExistence`,
`RetryWithStaleObject`, `AsyncMethodDoesBlockingWork`, `WaitOnAsyncTwin`,
`CheckThenWriteWithoutLock`, `JobLoopWithoutItemIsolation`,
`SoftDeleteFilterMissing`, `DeletedItemInMemory` and `HandlerWithoutAuth`. A finding's
identity is its rule, file, method and call path; a method is named as the source names it
(`Outer.Inner.method`, a lambda by its enclosing method).

| Rule                          | Reports                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | Allowed form                                                                                                                                                                                                                                                                                                                                                                                                                |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `IoCallInLoop`                | a call whose kind is `database` or `remote`, on a client or through a project helper, once per loop item: in a `for`, `while` or `do` body, in an iterating callback (`forEach`, `map`, `filter`, `flatMap`, `peek`, `reduce`, `sorted`, `min`, `max`, `collect` and the other `Stream` steps, `Iterable.forEach`, `Iterator.forEachRemaining`, `Map.forEach`, `removeIf`, `replaceAll`, `Collectors.toMap`/`groupingBy` and the other collectors that take a function, `Comparator.comparing`, `Arrays.setAll`/`sort`, Kotlin sequence steps and `compareBy`), also as a method reference (`ids.forEach(loader::load)`); a `database` call also inside a concurrent per-item form (`parallelStream()`, `parallel()`, `CompletableFuture.supplyAsync`/`runAsync` joined in the method, an executor `submit`/`execute`/`invokeAll`/`invokeAny`, `StructuredTaskScope.fork`, Kotlin `async`/`launch`, `Flow.flatMapMerge`); not the batched and fixed-count loops listed below                                                                                                                                                           | a batch call for all items (`findAllById`, `WHERE id IN (...)`, a helper that takes the list); for row writes, one statement when the rows get the same value, otherwise a JDBC batch (`batchUpdate`, `hibernate.jdbc.batch_size`): `saveAll` alone still sends one statement per row; for remote calls without a batch endpoint, a bounded executor or a `Semaphore`                                                                                                                                                                                                                                    |
| `AccumulatorCopyInLoop`       | a loop that reassigns a local from a copy of itself (`all = Stream.concat(all.stream(), Stream.of(x)).toList()`, `byId = new HashMap<>(byId)`, `List.copyOf`, `Arrays.copyOf`, Guava `copyOf`, `newArrayList`, `ImmutableList.builder().addAll(acc)`), on every iteration (a copy behind an `if` in the loop, such as amortized growth `if (size == values.length) values = Arrays.copyOf(values, size * 2)`, is not reported), and a `Stream.reduce` accumulator that returns such a copy of its accumulator ([#440](https://github.com/jhonDoe15/nitpicker/issues/440))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `collect(Collectors.toList())`, `toMap`, `groupingBy`, `flatMap`, or one mutable collection filled in the loop                                                                                                                                                                                                                                                                                                              |
| `LazyRelationInLoop`          | a lazy JPA relationship read on each element of a query result, in a loop or an iterating callback, and then used (`invoice.getCustomer().getName()`, `invoice.getLines().size()`): `@OneToMany` and `@ManyToMany` unless `fetch = EAGER`, `@ManyToOne` and `@OneToOne` with `fetch = LAZY`, on a field or getter of an `@Entity` or `@MappedSuperclass`; the list comes from a Spring Data repository query method (`findAll`, `findAllById`, derived and `@Query` methods) or `EntityManager.createQuery(...)`/`createNamedQuery`/`createNativeQuery(...).getResultList()` in the same method, directly or through `stream()`, `filter`, `sorted` and similar steps ([#314](https://github.com/jhonDoe15/nitpicker/issues/314))                                                                                                                                                                                                                                                                                                                                                                                                      | fetch it with the query: `@EntityGraph(attributePaths = "customer")` (or a named entity graph that names it) on the repository method, `JOIN FETCH i.customer` in the `@Query` or JPQL text; batch the loads with `@BatchSize` on the relationship or the target entity, `@Fetch(FetchMode.SUBSELECT)`, or `hibernate.default_batch_fetch_size`; or select a projection                                                     |
| `RemoteCallInTransaction`     | a `remote` call, direct or through project helpers, inside a transaction that also uses the database (a `database` call in the same scope proves a connection is held; a bare annotation is not enough): a `@Transactional` method (Spring or Jakarta, on the method or, for public methods, on the class, unless `propagation` is `NOT_SUPPORTED` or `NEVER`), a `TransactionTemplate`/`TransactionOperations` `execute` or `executeWithoutResult` callback, an Exposed `transaction {}`, or the code between `Connection.setAutoCommit(false)` and `commit()`/`rollback()` ([#317](https://github.com/jhonDoe15/nitpicker/issues/317))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | the remote call before the transaction starts or after it commits; when its side effect must match the transaction's outcome, an outbox row written in the transaction and sent by a worker                                                                                                                                                                                                                                 |
| `RemoteCallUnderLock`         | a `remote` call, direct or through project helpers, while a lock is held: a `synchronized` method or block, from `Lock.lock()`/`lockInterruptibly()`/`tryLock()` to the last `unlock()` of the same lock (`ReentrantLock`, read/write locks, Redisson `RLock`, Kotlin `withLock`), a kotlinx `Mutex`, or a `Semaphore` created with one permit; an early `return` inside the block does not end the scope, and a `Semaphore` with more permits is a concurrency bound, not a lock ([#317](https://github.com/jhonDoe15/nitpicker/issues/317))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | read what the call needs under the lock, release it, make the call, and take the lock again to apply the result; a fill-once block (the call under an `if` that tests the state the block then sets, as in `if (cached == null) cached = load()`, or the lambda of `computeIfAbsent`/`compute`/`merge` on a field map) is allowed; a bare `tryLock()` that skips the work when taken is a single-run guard, not a held lock; a private `synchronized` loader that only a Guava `Suppliers.memoize`/`memoizeWithExpiration` runs (through a method reference or a lambda handed straight to it) is not reported when its class has no other `synchronized` method of the same kind (static or instance) and no `synchronized` block |
| `RetryWithoutIdempotency`     | a write that is not idempotent, direct or through project helpers, inside a retry scope: a Stripe `create` without `RequestOptions` carrying `setIdempotencyKey`, a `message` publish without a deduplication id (SQS and SNS FIFO `messageDeduplicationId` pass; Kafka, AMQP, JMS, Pub/Sub and NATS do not), or constant SQL text starting with `INSERT` without `ON CONFLICT`, `ON DUPLICATE KEY`, `INSERT IGNORE` or `INSERT OR IGNORE/REPLACE` sent through a database call; retry scopes are `@Retryable` (Spring Retry, Spring Framework 7) and resilience4j `@Retry` methods, lambdas passed to resilience4j `Retry.decorate*`/`execute*`, `RetryTemplate.execute` and Failsafe executors whose policies include a `RetryPolicy` (a circuit breaker alone does not retry), and the attempts of a hand-written retry loop ([#318](https://github.com/jhonDoe15/nitpicker/issues/318))                                                                                                                                                                                                                                            | a stable idempotency key derived from the request, a provider deduplication id, an upsert, or retrying only the read                                                                                                                                                                                                                                                                                                        |
| `DualWriteWithoutOutbox`      | a method with a database write (`save`, `persist`, `merge`, `delete`, `insert`, `update`, `executeUpdate` and similar on a `database` client) and a different `message` call site, each direct or through helpers; `ApplicationEventPublisher.publishEvent` counts as a call to the project's `@EventListener` and `@TransactionalEventListener` methods for that event type, and a publish from a `@TransactionalEventListener` (after commit by default) or from `TransactionSynchronization.afterCommit` is reported with an after-commit message ([#322](https://github.com/jhonDoe15/nitpicker/issues/322))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | an outbox row written in the same transaction and published by a relay, change data capture, or a database-backed queue                                                                                                                                                                                                                                                                                                     |
| `GraphqlFieldPerParent`       | a Spring for GraphQL `@SchemaMapping` method or a Netflix DGS `@DgsData` method whose parent type is not a root type (`Query`, `Mutation`, `Subscription`) and that calls a `database` or `remote` client, directly or through project helpers: the resolver runs once per parent object, so a list of N parents costs N queries. The schema is read from the module's resources (`.graphqls`, `.graphql` or `.gqls`): only parent types the schema returns as a list (`[Book]`, or the `node` of a connection edge), and the types reachable from them through fields, are reported, and a project without a schema file (code-first) is not reported; the parent is the first parameter that is not an `@Argument`, `@Arguments`, `@ContextValue` or `@LocalContextValue` parameter or a framework type (`Authentication`, `Principal`, `DataFetchingEnvironment`, `GraphQLContext`, `Locale`) ([#799](https://github.com/jhonDoe15/nitpicker/issues/799))                                                                                                                                                                           | `@BatchMapping` (Spring for GraphQL), a `DataLoader` registered for the type (a `@DgsDataLoader` for DGS) called through `load`, or the value already on the parent object                                                                                                                                                                                                                                                  |
| `ReactiveLookupPerElement`    | a `database` or `remote` call, direct or through project helpers, made for each element of an in-memory collection in a Reactor pipeline: `Flux.fromIterable`, `fromStream` or `fromArray` (through `filter` and other `Flux` steps) followed by `map`, `flatMap`, `flatMapSequential` or `concatMap` (not after `buffer` or `window`, which batch the elements; with an explicit concurrency argument only `database` lookups are reported, since the limit bounds the fan-out but still sends one query per element) whose lambda, method reference or helper reaches a repository (also a `ReactiveCrudRepository`), a `WebClient` or another client, or a project service that does ([#1071](https://github.com/jhonDoe15/nitpicker/issues/1071))                                                                                                                                                                                                                                                                                                                                                                                  | one call for all elements (`findAllById`, `where id in (:ids)`, a batch endpoint) and a join in memory                                                                                                                                                                                                                                                                                                                      |
| `RowsChangedInMemory`         | rows loaded by a Spring Data finder (`findBy...`, `findAll`) of an `@Entity` that are used only to be changed or deleted, in Java and Kotlin: a loop or `forEach` whose body only calls setters with values that do not depend on the element (constants, parameters, locals), followed by `saveAll(rows)` or by the end of a `@Transactional` method (dirty checking), or `deleteAll(rows)`/`deleteAllInBatch(rows)`, or a loop of `repository.delete(element)`. Not reported: values from the element, bodies that call anything else, rows used elsewhere, and entities a bulk statement would skip (`@Version`, `@PreUpdate`, `@PostUpdate`, `@PreRemove`, `@PostRemove`, `@EntityListeners`, `@LastModifiedDate`, `@LastModifiedBy`, `@DomainEvents`, `AbstractAggregateRoot`, Envers `@Audited`, any `cascade`, and for deletes Hibernate `@SQLDelete`/`@SoftDelete` and collection tables: `@ElementCollection`, `@ManyToMany`, `@JoinTable`, `@CollectionTable`), and values that change inside the loop (a counter, `position++`, any local assigned in the loop) ([#836](https://github.com/jhonDoe15/nitpicker/issues/836)) | one `@Modifying @Query("update ... where ...")` statement, or `deleteAllInBatch`/a `@Modifying` delete query, without loading the rows                                                                                                                                                                                                                                                                                      |
| `EntityLoadedForOneColumn`    | a repository finder result of an `@Entity` whose only use is to read one persistent property of each row: `repository.findByTeam(id).stream().map(User::getEmail)` or `.map(u -> u.getEmail())`, a loop that adds one getter to a list (a loop that also adds the element itself is not reported), and in Kotlin `map { it.email }`; the property must be a stored column (a field of the entity or its superclasses that is not `@Transient`, `transient`, `static` or a relationship), so computed getters are not reported ([#838](https://github.com/jhonDoe15/nitpicker/issues/838))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | a projection query (`@Query("select u.email from User u where ...")`, an interface or record projection)                                                                                                                                                                                                                                                                                                                    |
| `EntityLoadedForExistence`    | a `count`/`countBy...` repository call whose only use is an existence test (`> 0`, `>= 1`, `!= 0`, `== 0`, `< 1`, `<= 0`; `> 1` and `== 1` are not), and a finder returning one `@Entity` or an `Optional` of one (a projection or scalar result is not reported) whose only use is `isPresent()`, `isEmpty()`, `== null` or `!= null`; a result used anywhere else, and the list form (`findAllBy(...).isEmpty()`, reported by `SpringDataFilterInQuery`), are not reported ([#838](https://github.com/jhonDoe15/nitpicker/issues/838))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `existsBy...` or an `exists` query                                                                                                                                                                                                                                                                                                                                                                                          |
| `RetryWithStaleObject`        | an optimistic-lock retry that resends an object read or built outside the retried scope, in Java and Kotlin: a Reactor `retry`/`retryWhen` (whose `Retry` specification or its filter names `OptimisticLockingFailureException`, `OptimisticLockException` or a Hibernate stale-state exception; the rest of the method is not read) on a chain whose `save`, `update`, `create`, `insert` or other repository write takes a method parameter, a local assigned before the chain or a variable captured by a `Mono.defer` lambda; a `for`/`while` loop with a `catch` of the conflict whose body saves an object loaded before the loop and does not `refresh` it (`entityManager.refresh(object)` counts as a re-read); and a `@Retryable` method that lists the conflict and saves its own entity parameter ([#739](https://github.com/jhonDoe15/nitpicker/issues/739))                                                                                                                                                                                                                                                              | read the row by id inside the retried scope and apply the change there: `Mono.defer(() -> repo.findById(id).map(change).flatMap(repo::save))`, a loop that loads the row on each attempt, or a `@Retryable` method that takes the id                                                                                                                                                                                        |
| `CheckThenWriteWithoutLock`   | in a public method of a Spring bean, a Spring Data repository read (`find*`, `get*`, `exists*`, `count*`) whose result decides, through a branch, a later write (`save*`, `delete*`, `insert*`, `update*`) on the same repository, or the lambda of `orElseGet` on the read: `if (users.existsByEmail(e)) throw ...; users.save(...)`, a count against a limit, `findByEmail(e).orElseGet(() -> users.save(...))`, a status check on the found entity before it is saved; the method may or may not be `@Transactional`, because a default isolation level does not stop two callers from passing the same check ([#791](https://github.com/jhonDoe15/nitpicker/issues/791))                                                                                                                                                                                                                                                                                                                                                                                                                                                           | a read with `@Lock` (or `FOR UPDATE` in its `@Query`), a `@Version` column on the entity when the found entity is the one saved, a unique constraint, an upsert, or `@Transactional(isolation = SERIALIZABLE)`; a check that only tests whether the found row exists before the same row is saved, a read of another repository, a `synchronized` method and a method that opens a `TransactionTemplate` are not reported   |
| `AsyncMethodDoesBlockingWork` | a method that returns a `Future`, `ListenableFuture`, `CompletableFuture`, `CompletionStage` or Kotlin `Deferred` and returns `Futures.immediateFuture(x)`, `CompletableFuture.completedFuture(x)`, `completedStage(x)` or `CompletableDeferred(x)` where `x` (or the local it was assigned from) comes from a `database` or `remote` call made on the calling thread, directly or through project helpers; methods annotated `@Async` (on the method, the class, the interface method, or through a meta-annotation), and values that are constants, parameters or fields, are not reported ([#796](https://github.com/jhonDoe15/nitpicker/issues/796))                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | submit the work to an executor (`executor.submit`, `supplyAsync(..., executor)`), the client's real async API, or a synchronous method                                                                                                                                                                                                                                                                                      |
| `WaitOnAsyncTwin`             | `.get()`, `.get(timeout, unit)`, `.join()`, `Futures.getUnchecked`, `Futures.getDone` or `Uninterruptibles.getUninterruptibly` applied directly to the result of a call to `fooAsync(args)` when the same type declares `foo` with the same parameter types (timed waits, `get(timeout, unit)` and `orTimeout` chains, are not reported: the synchronous twin cannot time out; nor is a wait inside `foo` itself, or on a `fooAsync` that cannot be overridden and fans out, see below) ([#796](https://github.com/jhonDoe15/nitpicker/issues/796))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | the synchronous `foo(args)`                                                                                                                                                                                                                                                                                                                                                                                                 |
| `JobLoopWithoutItemIsolation` | in a job entry point, a loop or iterating callback whose body makes a `database` or `remote` call, direct or through project helpers, with no `try`/`catch` around the call inside the loop, so the first item that throws skips every later item until the next run: a `@Scheduled` method, a `@KafkaListener` method with a batch parameter (`List`, `Collection`, `ConsumerRecords`), a `@SqsListener` method, Quartz `Job.execute`, and the non-public methods of the same class that they call; a catch that rethrows, or a `try` around the whole loop, does not isolate an item ([#804](https://github.com/jhonDoe15/nitpicker/issues/804))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | a `try`/`catch` per item that records the failure (also `runCatching`), one queued job per item (a loop that only publishes messages, or submits one executor or `CompletableFuture` task per item, is not reported), or a helper that catches the failure itself; a job that fails on purpose so that the whole run is retried, goes in `exceptions`                                                                       |
| `SoftDeleteFilterMissing`     | a read of an entity that has a soft-delete or visibility flag (`deleted`, `deletedAt`, `isDeleted`, `archived`, `hidden`, `visible`, `visibility` and similar boolean, timestamp or enum properties) that leaves the flag out, where at least 5 reads of that entity exist and at least 80% of them filter on it: a Spring Data repository method, derived (`findByOwner`) or `@Query`, reported at each call site, and a `createQuery`, `createNativeQuery` or `JdbcTemplate` read with constant SQL or JPQL text, reported at the call; an entity with `@SQLRestriction`, `@Where`, `@FilterDef` or `@SoftDelete` is left alone, as are built-in `findById` and `findAll` ([#754](https://github.com/jhonDoe15/nitpicker/issues/754))                                                                                                                                                                                                                                                                                                                                                                                                | add the condition (`...AndDeletedAtIsNull`, `where p.deletedAt is null`) or `@SQLRestriction` on the entity; a trash, restore or purge read that wants the deleted rows goes in `exceptions`, as does an entity whose flag the project deliberately reads without a filter                                                                                                                                                  |
| `DeletedItemInMemory`         | a loop, `forEach` or `Stream` step over the items of an entity with a soft-delete or visibility flag (`deletedAt`, `deleted`, `archived`, `hidden`, `visibility` and similar) that never reads the flag, taken from a to-many relationship getter of an `@Entity` (`basket.getItems()`) or from a repository method that does not mention the flag (`findAll`, `findByBasketId`), when at least 5 places iterate that entity and at least 80% of them check the flag (a `getDeletedAt()` or `isDeleted()` call, a field read, a method reference, or a repository method that filters); a repository method whose name says it includes deleted items (`findAllIncludingDeleted`, `findByBasketWithDeleted`) is neither judged nor counted ([#1220](https://github.com/jhonDoe15/nitpicker/issues/1220))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | skip the deleted items in the loop (`if (item.getDeletedAt() != null) continue;`, `.filter(i -> i.getDeletedAt() == null)`), load the collection already filtered, or put `@SQLRestriction` on the entity; a screen that shows the deleted items on purpose goes in `exceptions`                                                                                                                                            |
| `HandlerWithoutAuth`          | a Spring route handler (a `@GetMapping`, `@PostMapping`, `@PutMapping`, `@DeleteMapping`, `@PatchMapping` or `@RequestMapping` method of a `@RestController` or `@Controller`) with no authorization requirement, when the project has at least 10 handlers and at least 90% of them declare one: `@PreAuthorize`, `@PostAuthorize`, `@Secured`, `@RolesAllowed`, `@PermitAll` or `@DenyAll` on the method or on the controller class, an annotation of your own that carries one of those (`@AdminOnly`), or a public mark by name (`@Public`, `@Anonymous`, `@AllowAnonymous`, `@Unauthenticated`, `@NoAuth`) ([#758](https://github.com/jhonDoe15/nitpicker/issues/758))                                                                                                                                                                                                                                                                                                                                                                                                                                                            | the same annotation as the other handlers, on the method or the class; a public route is marked the way the project marks the others, and one that is open on purpose goes in `exceptions`                                                                                                                                                                                                                                  |

`IoCallInLoop` here is the type-resolved half of the PMD rule of the same name
(#328): it also reports direct calls on
clients whose method names PMD's name list does not match (a Feign interface, OkHttp
`newCall(request).execute()`, a gRPC stub). A finding on a line that PMD's `IoCallInLoop` or a
Spring Data loop rule (`SpringDataNoSaveInLoop`, `SpringDataRowWriteInLoop`,
`SpringDataSaveInLoopHelper`, `SpringDataNoFlush`) already reports is dropped
(`withoutCoveredLines` in `languages/java/adapters/effects/effects-findings.mts`); the engine
reports a call with the lines of its receiver chain, so a chain that PMD reports at its first line
counts once. The drop happens before exceptions apply, so an exception for the covering rule on
that path (`pmd/IoCallInLoop`, `pmd/SpringDataNoSaveInLoop`) covers the line for both tools. The
engine also records each direct call it classifies (`covered` in `effects.json`): a `message`
call, a non-database call in a concurrent per-item form, a batch method or a call in a callback
that runs later is exempt, and PMD's `IoCallInLoop` finding on a line with only exempt calls is
dropped, so a Kafka `send` per item or a `parallelStream()` of HTTP calls is not reported by
either tool. A line the engine records nothing for keeps its PMD finding.

The same exemptions as PMD's rule apply: paging and polling loops (a loop exit whose condition
reads what an I/O call in the loop returned, as in
`do { page = loader.page(n++); } while (page.hasNext())`; a loop that takes the next element of a
collection or iterator each round is never a paging loop, so
`for (Long id : ids) { if (repo.findById(id).isEmpty()) break; }` is reported), retry attempts (a
`try` in the loop that leaves it on success while its `catch` stays in the loop), batch methods
(`saveAll`, `findAllById`, `deleteAllById`, `batchUpdate`, `multiGet`, `executePipelined` and
similar), chunk calls (the argument is the loop element and itself a collection, or a `subList`,
`partition`, `chunked` or `windowed` slice of it, or a copy of one, as in
`for (List<Long> chunk : chunks) loader.forget(chunk)`), batches accumulated and flushed in steps
(a call whose collection argument is a list or array declared before the loop and filled with
`add`/`addAll`/`put` in it, as in
`batch.add(id); if (batch.size() == 100) { repo.findByIdIn(batch); batch = new ArrayList<>(); }`; a
list created inside each iteration does not count), writes flushed in steps (`persist`, `merge`,
`save`, `remove`, `flush` and `clear` in a loop that calls `flush()` or `clear()` on the
`EntityManager`, a Hibernate session or a repository under a modulo test such as
`if (++count % 50 == 0)`), `Optional` callbacks and file calls. `EntityManager.persist` and `remove` are
exempt in any loop, flushed in steps or not: they only queue a write for the next flush and have no batch
form (the maintainers decided this in #3900, a known difference from PMD's `IoCallInLoop`, which still
reports them where the effects pass does not run). I/O that a callee reaches only inside
once-per-class initialisation is not per item: a static field tested for `null` or a flag and
assigned in the same branch (plain, double-checked or `synchronized`), a lambda given to
`computeIfAbsent` on a static map with a literal or constant key (`Model.class`), and static
initialisers, including the holder-class idiom. A lookup kept in a map by key runs once per distinct key, not per
item: a function given to `computeIfAbsent` on any map (`cache.computeIfAbsent(item.id(), this::load)`), and a
branch that runs only when `map.containsKey(key)` is false and puts the same key into the same map
(`if (!seen.containsKey(id)) seen.put(id, repo.find(id))`), when the map is a field, a parameter, or made before
the loop; a lookup put under another key, through a map made again for each item (also in a helper the loop
calls), or I/O after the memoised branch, is still reported. Known difference: many distinct keys still mean one
query per key, which this rule no longer reports.
In Kotlin, `by lazy` on a companion or top-level property is such an initialiser. Also not per item: a branch that
a literal `null`, `true` or `false` passed by the caller rules out, in a `static`, `private` or `final` method or a
`final` class of the same module, followed through overloads that pass the parameter on (`pinNote(m)` calling
`pinNote(m, null)` that tests `author != null`; a value through a local, a method a subclass may override, a
parameter set again before the test, or a method of another module does not count); a loop or stream over a
`static final` field, read as the field itself, that every store of the class initializer sets to `List.of`,
`Set.of`, `Map.of`, `Arrays.asList`, Kotlin `listOf`/`setOf`/`mapOf` or an array initializer of at most 16
constants, when every exit of the loop tests that collection's bound (an array argument from elsewhere, as in
`List.of(pickColumns())`, a larger array or one not set to constants, or a property read through its getter does
not count; a `Map.of` field counts through `forEach`, `keySet()`, `values()` and a `for` loop over its
`entrySet()`; this rule only: `JobLoopWithoutItemIsolation`
still wants each item kept apart); a query that a `setParameter` of its own gives a slice in the one loop that
repeats it, when that loop steps through slices: a `subList` from the loop's own counter that it moves by more than
one each time round, once, by a constant or by the slice's width (whole, or element by element in a loop of its
own), or the element the loop takes itself from what `partition`, `chunked` or `windowed` returns, when no other
item is taken and the method is not itself run per item (a `forEach` lambda over the parts still counts); a call
given the element of the one loop that repeats it, or of the lambda run per element with no loop of its own around
the call, such as the group of a map (`map.forEach((key, group) -> ...)`, `entry.getValue()`, also through
`stream().map(...).toList()`, and `entry.getKey()`/`entry.getValue()` of the entry a stream over `entrySet()` passes
to `map`, `flatMap` or `forEach`; an element of an outer loop or a split string, copied inside an inner loop over
other items, still counts); and a loop that leaves on what its I/O call returned when that call takes no item of
the loop but the cursor it took from its own result (the last id of the page). I/O that only a `catch` reaches, in
the loop or in a helper it calls, is the failure path and is not reported (the maintainers decided this in #4045);
I/O in the `try`, in a `finally`, or in a loop or `forEach` inside the `catch` still counts, and
`RemoteCallUnderLock` still reports a remote call in a `catch`.
The body of a function object that the method keeps for later is not run where it is made: a lambda, method
reference or anonymous class stored in a field, handed to a one-argument `set...` method, or given to a cache as
its loader (Guava `CacheBuilder.build` and `Cache.get(key, loader)`, Caffeine `build`/`buildAsync`/`get`, Spring
`Cache.get(key, loader)`), so a cache read per item is not a query per item; a function object run where it is
made, returned to the caller, run through the field it was stored in, or handed to a setter that also runs it or
to an object the method then calls again, still counts. A call in the loop to a project class named like a client
(`...Repository`, `...Dao`, `...Client`, `...Gateway`, `...Api`, `...Template` and the like) whose body, with the
project methods it calls three deep, calls only the JDK's in-memory packages (not files, sockets, JDBC,
reflection or threads) and that no project subclass overrides is recorded as doing no I/O, so PMD's `IoCallInLoop`
finding on that line is dropped. A loop the rule misjudges (a
count-then-page loop, a cursor held in an object or an array, an exit through a flag set from the page) is not
understood: put it in `exceptions` for `effects/IoCallInLoop` with the reason. The advice for a per-row write
(`save`, `delete`, `executeUpdate`) asks for one statement only when the rows get the same value: `saveAll` still
sends one statement per row under JPA.
A call that leaves its loop whenever it succeeds runs at most once per run of the loop: a fallback loop that returns
or breaks inside a `try` whose handler goes on to the next item is not reported. A `private`, `static` or `final`
method of a project class is I/O only when its body is, also in a class that implements a client interface. A jOOQ
builder step (`insertInto`, `values`, `selectFrom`, `batch(queries)`) runs nothing; `execute*`, `fetch*` and the
calls that iterate a result query do.

Spring Data getters are not reads, but derived queries are (`getFirstByStatus`,
`getOrderByStatus`, `getAllBy...`). A Redis read or write per item (`opsForValue().get(key)`,
Jedis and Lettuce commands) is reported with `MGET` or a pipeline as the allowed form. `message`
calls are never reported: one publish per item is the protocol, and the client batches. A remote
call inside a concurrent per-item form is left to the fan-out rules. A callback that runs later is
not part of the loop or of the caller's scope: a `Thread` (`new Thread(...)`,
`Thread.startVirtualThread`, `Thread.ofVirtual().start`), a `Timer` or scheduler task, a listener
or callback registration, an `@Async` method, and `CompletableFuture.supplyAsync`/`runAsync` or an
executor `submit` whose future the method never joins and never lets escape. A future that
escapes (returned, stored in a field, put in a collection) is concurrent per-item work, so
`ids.stream().map(id -> supplyAsync(() -> repo.findById(id)))` and
`futures.add(executor.submit(() -> repo.findById(id)))` per item are reported for `database` calls.

A worker's polling loop is the worker's life, not a loop over items: a loop in `run()` whose every
exit tests a stop signal (a boolean field, `AtomicBoolean.get()`, `isShutdown()`,
`isInterrupted()`, `isCancelled()` and similar) or that has no exit, as in
`while (!executor.isShutdown()) { handle(queue.take()); }`. A loop inside it over the batch the
worker took is still per item. PMD's rule leaves the same loops alone through
`nitpicker:polling()`, in `run()` and in a lambda handed to an executor or thread (#4113).

`LazyRelationInLoop` reports only what it can prove, and only per element: reading the first
element's relationship (`findAll().get(0).getCustomer()`) is one load. A list whose origin it cannot
see (a parameter, a field, a list built in the method) is not reported, nor is a relationship whose
identifier getter (`getCustomer().getId()`) is the only use: Hibernate answers that from the proxy.
A relationship read in a project helper that takes the element (`nameOf(invoice)`, also as a
method reference `invoices.stream().map(this::nameOf)`) counts as read in the loop. A query with `setHint(...)` or a criteria query counts as unknown. When
`hibernate.default_batch_fetch_size` or `spring.jpa.properties.hibernate.default_batch_fetch_size`
is above one in an `application*.properties` or `application*.yml` under any `src/main/resources`
of the project, every lazy load is batched and the rule reports nothing: nitpicker reads the
setting with the Spring configuration parser and hands it to the engine on Gradle and Maven alike.

`RemoteCallInTransaction` and `RemoteCallUnderLock` look at the calls in the scope and in the
lambdas and anonymous classes it creates, unless those run elsewhere (`CompletableFuture.runAsync`,
an executor `submit` that is not joined, a `TransactionSynchronization` (`afterCommit`, `afterCompletion`; an anonymous class or Kotlin `object :`
passed to `registerSynchronization`), a coroutine `launch`, a `Thread`, a stored lambda that the
scope never calls, a scheduled task or a listener). A call to an `@Async` method, or to a
`@Transactional(propagation = NOT_SUPPORTED)` or `NEVER` method, leaves the transaction too. A
`@Transactional` private method opens no transaction (Spring's proxy cannot see it). A remote
helper called from a transaction scope that never touches the database is not reported: without a
query the transaction may never take a connection. The `Connection.setAutoCommit(false)` scope
runs to the last `commit()` or `rollback()` on the same connection, so an early `rollback()` branch
does not end it.

`RetryWithoutIdempotency` reports only the write contracts above; an HTTP `POST` alone, a
repository `save` and other unknown contracts are not reported. A key counts when the
`RequestOptions` (or SQS/SNS request) comes from a parameter, a field, or a project helper that
builds it with the key.

`DualWriteWithoutOutbox` reports
the lowest method that does both: a caller of a helper that writes and publishes is not reported

`CheckThenWriteWithoutLock` is the check-then-write half of the related-writes rule (#791): a method
with two or more repository writes and no transaction is `pmd/SpringMultiWriteWithoutTransaction`
(see the [Spring rules](spring-rules.md)). The read and the write must go through the same
repository, so a count on one repository followed by a write to another is not reported, and the
entity of a repository is read from its `Repository<Entity, Id>` supertype. An emptiness or size guard on the read
result (`if (old.isEmpty()) return; repo.delete(old.get(0))`) with a write that uses that same result is cleanup of
the rows just read, not a race, and is not reported. Nor is a delete of what the read returned when the method writes
nothing else after the read: two callers that race delete the same rows.
again. A relay that publishes what a database read returned, per row in a loop or callback or for a
single polled row, directly or through a helper, and only then updates or deletes those rows (the
outbox pattern's second half) is not reported; a write that comes before the publish, or that does
not touch the rows read, still is, so a batch job that reads, saves and publishes is reported. Listener dispatch follows the event's static
type (`new OrderPlaced(...)`, a method's return type or a parameter); `ApplicationListener`
implementations and Spring Modulith's `@ApplicationModuleListener` are not followed.

`GraphqlFieldPerParent` leaves `@BatchMapping` methods, root fields (`@SchemaMapping(typeName = "Query")`,
`@DgsData(parentType = "Query")`) and resolvers that only read the parent or call a `DataLoader`. The
parent of a `@SchemaMapping` without `typeName` is the class of its source parameter. The engine reads the
schema files from the module's class directory (Maven `target/classes`) and, on Gradle, the resources
directory; a schema declared elsewhere (a Spring `spring.graphql.schema.locations` outside the module) is
not read, and the rule then reports every non-root parent. A parent list that is always tiny goes in
`exceptions`.

`ReactiveLookupPerElement` counts the lookup whatever the concurrency: a `flatMap` limited to 8 still sends
one query per element. A line the PMD rule `UnboundedReactiveFanOut` reports is not reported again. The call
must be recognized as `database` or `remote` (a known client or a project helper that reaches one); a project
interface with no implementation on the classpath has no kind and is not reported. In Kotlin, `map { async { } }`
over a collection is covered by `IoCallInLoop` for `database` calls and by the Kotlin fan-out rule for `remote`
ones, so this rule reports only the Reactor forms.

`EntityLoadedForOneColumn` and `EntityLoadedForExistence` report only a result with exactly one use, so a row
read twice, mapped to a DTO or to two properties is not reported (a projection may still help, but that is a
judgment call). A `ifPresent { }` with an empty or constant body is not reported either: the engine cannot
tell the body from real work.

`RetryWithStaleObject` covers the first wrong shape of the issue (the same object sent again); the second one, a row
re-read but written back without the change, cannot be told from a plain read-modify-write in bytecode and is not
reported. Coroutine retry helpers are covered only when they loop with a `catch` of the conflict.

`WaitOnAsyncTwin` reports only a wait written on the call itself (`dao.findAsync(id).get()`); a future first stored in a
variable and waited on later is the overlap pattern and is not reported. Nor is a wait inside the blocking twin itself
on its own async method (`String find(id) { return findAsync(id).get(); }`, on `this`; a wait on another instance's
`findAsync`, or on `super.findAsync(id)` from an override, is reported), or on a `static`, `private` or `final` project method (or one of a `final` class)
that fans out: what it returns comes from `allOf`, `anyOf`, `allAsList` or a similar join over a stream it maps to
futures, which no blocking twin does in parallel. A fan-out a subclass may override, futures collected in a loop,
async calls started on the side, and a retry loop are still reported. Outside the JVM presets: TypeScript has no
blocking wait, so the second shape does not exist there, and its
`Promise.resolve(readFileSync(...))` form is covered by the sync-API list of the async-handler rule; in Python,
blocking calls in `async def` are covered by Ruff `ASYNC`, and the `submit(...).result()` analogue of the second shape
has no rule.

`JobLoopWithoutItemIsolation` reports a job's first unprotected call per entry point, so a method with
several loops yields one finding. A single-record `@KafkaListener` is not reported, because the broker
redelivers that one record; a listener with a batch parameter, a `@Scheduled` method and Quartz
`execute` have no redelivery of the items after the one that threw. Spring `@Async` methods, Spring Batch
steps (`ItemProcessor`, `ItemWriter`) and Quartz jobs that are not `org.quartz.Job` classes are not entry points,
and a `catch` that ends the loop with `break` does not isolate the item.

`SoftDeleteFilterMissing` takes the project's own convention as the reference: an entity is checked only
when at least 5 of its reads exist and at least 80% of them filter on its flag, and the unfiltered ones are
reported. The share is measured on the compiled classes at the checked revision, not on the merge base.
Built-in `findById`, `findAll` and `getReferenceById` are not counted, a Specification or Criteria API
query and a helper that appends the condition are not seen, and a read inside a `@Query` on a native table
name is matched to the entity by its table name. A repository method has no line, so the finding is at
the call site of the method, or at the `createQuery` call.

`DeletedItemInMemory` counts one unit per method and entity and reports the unguarded ones at the call
that loads the collection. The compiled classes show a loop over `Item` elements; a collection whose relationship
field or getter carries `@SQLRestriction`, `@Where` or `@Filter` is already filtered and is skipped, and a collection
that passes through a project method whose body reads the flag (`activeItems(basket.getItems())`) counts as guarded.
A list that arrives as a parameter, a DTO or projection list, and a Criteria or Specification result are not
followed. A repository source that `SoftDeleteFilterMissing` already reports at the same call is left to that rule.
The share is measured on the checked revision, not on the merge base.

`HandlerWithoutAuth` reads the declared requirement only: an annotation on the handler, on its class, on a
superclass or interface of that class, or on the same-signature method of a superclass or interface counts, and an
annotation of your own that carries `@RequestMapping` makes a method a handler. A project that guards its routes in a
`SecurityFilterChain` (`requestMatchers(...).authenticated()`) declares none on its handlers, so there is no handler-level
majority and the rule stays silent; when most handlers carry an annotation and a few are opened on purpose in the filter
chain (login, health), put those in `exceptions` for `effects/HandlerWithoutAuth`. WebFlux `RouterFunction` routes
are not covered. The finding is at the first line of the handler. The share is measured on the checked revision, not on
the merge base.
