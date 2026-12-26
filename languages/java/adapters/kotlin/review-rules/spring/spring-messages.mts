import * as springRules from '../../../../catalog/kotlin/rules/spring-review-names.mts';
const ALLOWED: Record<string, string> = {
  [springRules.SPRING_CONSTRUCTOR_INJECTION]:
    'Inject through the primary constructor into private val properties. Do not put @Autowired, @Inject, @Resource or @Value on properties, lateinit vars or setter functions, and drop @Autowired from the only constructor. In a companion object Spring skips them and only logs it, so the value never arrives.',
  [springRules.SPRING_IMMUTABLE_BEANS]:
    'Make this property of a bean a val. Beans are shared singletons, so keep per-call state in locals.',
  [springRules.SPRING_NO_SERVICE_LOCATOR]:
    'Inject the bean you need through the constructor instead of looking it up in the ApplicationContext or BeanFactory. Use ObjectProvider for optional or prototype beans.',
  [springRules.SPRING_NO_LAZY_INJECTION]:
    'Remove @Lazy from this injection point. It hides a dependency cycle; break the cycle with a new component or an event instead.',
  [springRules.SPRING_STATIC_POST_PROCESSOR_BEAN]:
    'Move this @Bean function into a companion object, mark it @JvmStatic and give it only Environment or ObjectProvider parameters. A post-processor or @ConfigurationPropertiesBinding bean is created before post-processing is ready, so an instance function creates its configuration class, and each parameter its bean, too early; those beans then miss proxies such as @Transactional and @Async.',
  [springRules.SPRING_ORDERED_PROVIDER]:
    'Use orderedStream() on the ObjectProvider, so the beans come in @Order and Ordered order. Iterating the provider itself (a for loop, forEach, map, toList, stream() or iterator()) gives them in registration order.',
  [springRules.SPRING_UNRELEASED_RESOURCE]:
    'Release this resource when the context closes: shut it down, close it or cancel it in a @PreDestroy function (shutdown, then shutdownNow when awaitTermination times out), DisposableBean.destroy, AutoCloseable.close or SmartLifecycle.stop, or declare it as its own @Bean or as a ThreadPoolTaskExecutor bean, which Spring closes. Spring closes only the beans it created, so this one keeps its threads, coroutines or connections after the context closes, and non-daemon threads keep the JVM running.',
  [springRules.SPRING_STARTUP_CLEANUP]:
    'Release what this startup function already started when this call fails: put the call in a try and shut the event loops, executors or servers down in its catch before rethrowing, or in a finally. Spring does not call @PreDestroy on a bean whose startup failed, so the started threads keep the JVM running and the application hangs instead of exiting.',
  [springRules.SPRING_LITE_CONFIGURATION]:
    'Write @Configuration(proxyBeanMethods = false) and take dependencies as @Bean function parameters instead of calling other @Bean functions.',
  [springRules.SPRING_NO_COMPONENT_SCAN]:
    'Put the @SpringBootApplication class in the top package and let it scan its own packages; do not add @ComponentScan or scanBasePackages.',
  [springRules.SPRING_BEAN_COLLECTION_STATE]:
    'Fill a plain collection of a shared singleton bean only at startup (the constructor, an init block, @PostConstruct or afterPropertiesSet) and keep it read-only (toMap(), toList()), or use a ConcurrentHashMap or a cache (@Cacheable). Changed after startup, request threads would write to it at once.',
  [springRules.SPRING_HTTP_CLIENT_PER_CALL]:
    'Build the HTTP client once, from the injected RestClient.Builder or RestTemplateBuilder, and keep it in a private val or a @Bean. A client built in each call throws away its connection pool.',
  [springRules.SPRING_HTTP_CLIENT_TIMEOUTS]:
    'Build this HTTP client with connect and read timeouts, from the injected RestClient.Builder or RestTemplateBuilder (spring.http.client.* properties), with a request factory or connector that sets them, or with connectTimeout and readTimeout on the builder; give a Reactor Netty HttpClient a responseTimeout. A client without timeouts waits forever for a slow server.',
  [springRules.SPRING_NO_POST_CONSTRUCT_IO]:
    'Move startup work that calls a database or a remote service out of @PostConstruct, afterPropertiesSet or a @Bean initMethod (and the private helpers only they call) into an ApplicationRunner or an @EventListener(ApplicationReadyEvent::class). These run before the context is ready: there is no transaction around this call, other beans may not be proxied yet, and a failure stops the application from starting.',
  [springRules.SPRING_TYPED_CONFIGURATION]:
    'Read configuration through a @ConfigurationProperties data class and pass the values in through constructors or parameters, not @Value, System.getProperty or Environment.getProperty. JVM properties such as java.*, user.*, javax.*, jdk.* and http.* are fine.',
  [springRules.SPRING_VALUE_SECRET_DEFAULT]:
    'Read this secret without a default, so a missing value fails at startup; a secret with a built-in fallback ships to production unnoticed.',
  [springRules.SPRING_NULL_ONLY_CONFIG_CHECK]:
    'Use isNullOrBlank() (or isNullOrEmpty()) to test this configuration string, not only a null check: if (props.issuerUri.isNullOrBlank()), props.issuerUri?.ifBlank { null } ?: fallback. A property set to an empty value binds as an empty string, which passes != null, ?.let and ?:, so the feature turns on with nothing to use. An exception fits only when an empty value is a real setting here.',
  [springRules.SPRING_PROFILE_ON_CONFIGURATION]:
    'Put @Profile only on a @Configuration class or a @Bean function, so profiles choose beans and never branch business code.',
  [springRules.SPRING_PROXY_METHOD_VISIBILITY]:
    'Make this proxied function public, and let Spring subclass it: apply the Kotlin spring compiler plugin (kotlin("plugin.spring") on Gradle, <compilerPlugins><plugin>spring</plugin> with the kotlin-maven-allopen dependency on Maven) or write open class and open fun, and keep it out of objects and companion objects. Spring never proxies private, final or static functions, and nitpicker keeps proxied functions public.',
  [springRules.SPRING_PROXY_SELF_CALL]:
    "Move the annotated function to another bean and call it there. This call stays inside the class, so it skips the proxy and the called function's annotation does nothing.",
  [springRules.SPRING_TRANSACTIONAL_ANNOTATION]:
    'Use org.springframework.transaction.annotation.Transactional. The jakarta and javax annotations have no readOnly or timeout and roll back on different exceptions.',
  [springRules.SPRING_NO_TRANSACTIONAL_CONTROLLER]:
    'Put @Transactional on a service function, not on a controller; a controller transaction spans the whole request and response serialization.',
  [springRules.SPRING_NO_REQUIRES_NEW]:
    'Keep the default REQUIRED propagation and drop Propagation.REQUIRES_NEW: each nested transaction holds a second connection and can exhaust the pool under load. It is right for a write that must survive the rollback of the caller, such as recording a failure status: keep that one with an exception, after checking that the caller holds no lock on the same row.',
  [springRules.SPRING_NO_SWALLOWED_TRANSACTION_EXCEPTION]:
    'Rethrow a broad or persistence exception caught inside a @Transactional function (throw, error(), getOrThrow(), or a getOrElse, onFailure or fold that throws), or catch it in the caller. Swallowed there, by a catch without throw or a runCatching that never rethrows, it leaves the transaction rollback-only, so the commit fails anyway.',
  [springRules.SPRING_TRANSACTIONAL_CHECKED_ROLLBACK]:
    'Add rollbackFor = [Exception::class] to this @Transactional, or throw an unchecked exception. Kotlin lets any function throw a checked exception, and a checked exception commits the work done so far instead of rolling it back.',
  [springRules.SPRING_TRANSACTIONAL_READ_ONLY_WRITE]:
    'Put @Transactional without readOnly on this function, or map the loaded entity to a DTO if the change only shapes the response. A write inside a read-only transaction fails or is silently dropped, and so is a change to an entity loaded in it.',
  [springRules.SPRING_MULTI_WRITE_WITHOUT_TRANSACTION]:
    'Put @Transactional on this function, or run its writes inside transactionTemplate.execute { }. It writes to the database more than once outside a transaction, so when a later write fails the earlier ones stay committed.',
  [springRules.SPRING_CACHE_WRITE_IN_TRANSACTION]:
    'Write the cache after the commit (in a TransactionSynchronization afterCommit callback, a @TransactionalEventListener, or the caller once the transactional call returns), or make the cache manager transaction-aware (TransactionAwareCacheManagerProxy, or transactionAware() on its builder). Written inside the transaction, the cache keeps a value that a rollback undoes, and an early evict lets a concurrent reader put the old value back.',
  [springRules.SPRING_LOCAL_CACHE_WRITE_IN_TRANSACTION]:
    'Write this in-memory cache or memo map after the commit (in a TransactionSynchronization afterCommit callback, a @TransactionalEventListener, or the caller once the transactional call returns). Written inside the transaction, it keeps a value or a generated id that a rollback undoes, and other threads read it until it expires.',
  [springRules.SPRING_ASYNC_EXECUTOR]:
    'Name a bounded executor bean, @Async("executorName"), and return CompletableFuture when the caller needs the outcome. A function that returns Unit never hands its failure to the caller: it goes to the AsyncUncaughtExceptionHandler, which logs it by default.',
  [springRules.SPRING_SCHEDULED_FIXED_DELAY]:
    'Use fixedDelay and drop @Async, so the next run waits for the last one. Runs of this fixedRate task can overlap, and an @Async method returns before its work ends.',
  [springRules.SPRING_COMPOSED_MAPPING]:
    'Use @GetMapping, @PostMapping, @PutMapping, @PatchMapping or @DeleteMapping on functions, one per HTTP verb. A function-level @RequestMapping without a single method accepts every verb it lists, or all of them, so a state-changing handler also answers GET. @RequestMapping belongs only on the class, for the path prefix.',
  [springRules.SPRING_REST_CONTROLLER]:
    'Use @RestController for a JSON controller and drop @ResponseBody.',
  [springRules.SPRING_VALID_REQUEST_BODY]:
    'Add @Valid to this @RequestBody; without it the constraints of its type are never checked.',
  [springRules.SPRING_TYPED_RESPONSE]:
    'Return a data class or a specific type from this handler, never Any, JsonNode, Map<String, Any>, ResponseEntity<*>, a list or Mono of those, or null. For no body return Unit or ResponseEntity<Void>, and for an error throw an exception that a @RestControllerAdvice maps to a ProblemDetail.',
  [springRules.SPRING_TYPED_REQUEST_BODY]:
    'Bind this @RequestBody to a data class with validation annotations, not to Any, JsonNode, Map<String, Any> or a list of those. Untyped payloads skip validation and allow mass assignment. A Map with typed values, such as Map<String, String>, is fine.',
  [springRules.SPRING_NO_ERROR_LEAK]:
    'Log the exception and return a ProblemDetail with a fixed detail from this @ExceptionHandler. The message or stack trace of a generic, JDK or persistence exception exposes internals; messages of your own exception types are fine.',
  [springRules.SPRING_NO_CROSS_ORIGIN]:
    'Configure CORS once, in a CorsConfigurationSource bean with origins from configuration, instead of @CrossOrigin on controllers.',
  [springRules.SPRING_CORS_WILDCARD]:
    'List the allowed origins from configuration instead of "*" when credentials are allowed; any site could then call this API as the signed-in user.',
  [springRules.SPRING_PASSWORD_ENCODER]:
    'Hash passwords with PasswordEncoderFactories.createDelegatingPasswordEncoder(). NoOpPasswordEncoder stores them in plain text, and the MD4, message-digest, LDAP SHA and standard SHA-256 encoders and User.withDefaultPasswordEncoder() are not safe for passwords.',
  [springRules.SPRING_PERMIT_ALL_ANY_REQUEST]:
    'Name the public paths in requestMatchers(...).permitAll() (authorize("/public/**", permitAll) in the Kotlin DSL), or pathMatchers(...).permitAll() on WebFlux, and end with anyRequest().authenticated() (authorize(anyRequest, authenticated)), or anyExchange().authenticated(), so a new endpoint is protected by default.',
  [springRules.SPRING_CSRF_DISABLED]:
    'Keep CSRF protection on for session-based security. Turn it off only for a stateless API, in the same filter chain: SessionCreationPolicy.STATELESS or a NullSecurityContextRepository on servlet security, NoOpServerSecurityContextRepository on WebFlux, or oauth2ResourceServer with jwt, opaqueToken or authenticationManagerResolver and every login form disabled.',
  [springRules.SPRING_OUTBOUND_URL]:
    'Keep the host of an outgoing request fixed: a base URL from a @ConfigurationProperties class, with the changing parts as URI template variables, such as client.get().uri("/rates/{currency}", currency). A URL built from a function parameter, also through a string template such as "https://$host/rates", can reach any host.',
  [springRules.SPRING_OPEN_REDIRECT]:
    'Redirect to a fixed route, or check the target against an allow-list of paths; a fixed path with a changing last segment, such as "redirect:/orders/$id", is fine. A "redirect:$next" or RedirectView(next) built from a request value can send users to any site.',
  [springRules.SPRING_HARDCODED_USER]:
    'Load users from a UserDetailsService backed by the database, with passwords hashed by the delegating encoder. Do not put a user password in source code.',
  [springRules.JPA_LAZY_FETCHING]:
    'Write fetch = FetchType.LAZY on every @ManyToOne and @OneToOne (they are eager by default) and never use EAGER; load what a query needs with join fetch.',
  [springRules.JPA_ENTITY_CLASS]:
    'Make the entity an open class that is not a data class: apply the all-open plugin for @Entity, @MappedSuperclass and @Embeddable (allOpen { annotation("jakarta.persistence.Entity") ... } next to kotlin("plugin.jpa")), or write open class. Hibernate cannot proxy a final class, so lazy loading stops working, and a data class compares and hashes every property; use data classes for DTOs.',
  [springRules.JPA_MANY_TO_MANY_CASCADE]:
    'Cascade only PERSIST and MERGE on @ManyToMany, never ALL or REMOVE: removing one parent deletes rows that other parents still share.',
  [springRules.JPA_MULTIPLE_COLLECTION_FETCH]:
    'Load at most one collection per query with join fetch or an entity graph, and the others in their own query or with @BatchSize or @Fetch(FetchMode.SUBSELECT): two fetched collections return one row for every pair of their elements, and Hibernate throws MultipleBagFetchException for two lists.',
  [springRules.JPA_MANY_TO_MANY_SET]:
    'Map @ManyToMany as a MutableSet (or a MutableList with @OrderColumn). A plain list makes Hibernate delete and re-insert every join row when one element is removed.',
  [springRules.JPA_VERSION]:
    'Add a @Version property next to the @Id, so concurrent updates fail instead of overwriting each other. Mark entities that are never updated with @Immutable.',
  [springRules.JPA_SEQUENCE_IDS]:
    'Generate ids with GenerationType.SEQUENCE (or UUID). IDENTITY and TABLE ids disable JDBC insert batching.',
  [springRules.JPA_ENUM_STRING]:
    'Write @Enumerated(EnumType.STRING) on this enum property or element collection, and @MapKeyEnumerated(EnumType.STRING) on a map with enum keys. The default stores the ordinal, so adding or reordering constants silently corrupts stored rows.',
  [springRules.JPA_UNINDEXED_FOREIGN_KEY]:
    'Add Index(columnList = "<join column>") to the entity\'s @Table(indexes = [...]) for the join column of this @ManyToOne. Only MySQL indexes a foreign key by itself; on PostgreSQL, SQL Server and SQLite every join and delete through it scans the table.',
  [springRules.JPA_IDENTITY_HASH_CODE]:
    'Return javaClass.hashCode() from the hashCode of an entity, or hash an immutable business key, and do not make an entity with a generated id a data class. A hash of the generated id or of every property changes when the entity is saved, and a hash set then loses it.',
  [springRules.SPRING_DATA_DERIVED_QUERY]:
    'Write this repository function with @Query (JPQL in a raw string for JPA), naming the entity and every condition, instead of a query derived from the function name.',
  [springRules.SPRING_DATA_NATIVE_QUERY]:
    'Write the query in JPQL; native SQL is not checked at startup. If this one needs SQL, mark this function with @Suppress("PMD.SpringDataNativeQuery"), the only inline suppression nitpicker accepts.',
  [springRules.SPRING_DATA_WRITE_WITHOUT_TRANSACTION]:
    'Put @Transactional on this repository function, or on the repository interface. Spring Data opens a transaction only for the CRUD functions a repository inherits, so a declared @Modifying query or derived delete fails with TransactionRequiredException whenever its caller has no transaction.',
  [springRules.SPRING_DATA_MODIFYING_QUERY]:
    'Write @Modifying(clearAutomatically = true, flushAutomatically = true), so pending changes are flushed first and no stale entities stay in the persistence context.',
  [springRules.SPRING_DATA_NO_SAVE_IN_LOOP]:
    'Collect the entities and call saveAll or deleteAll once, instead of saving or deleting one entity per loop iteration.',
  [springRules.SPRING_DATA_NO_FLUSH]:
    'Let the transaction write changes at commit and remove this flush; in a batch loop, flush and then call entityManager.clear() every N entities. Any other early flush defeats JDBC batching and hides ordering bugs.',
  [springRules.SPRING_DATA_NAMED_PARAMETERS]:
    'Bind query parameters by name (:email), not by position (?1); positions break silently when parameters are reordered.',
  [springRules.SPRING_DATA_QUERY_TEXT_BLOCK]:
    'Write a multi-part query as one raw string (""") instead of joining strings with +, plus() or string templates.',
  [springRules.SPRING_DATA_BATCH_OF_ONE]:
    'Collect the entities of the whole loop and call saveAll or deleteAll once. Calling it with a one-element list on each iteration is still one write per entity.',
  [springRules.SPRING_DATA_ROW_WRITE_IN_LOOP]:
    'Write one set-based @Query that takes the whole list, for example where id in :ids, and call it once after the loop instead of one repository update or delete per iteration.',
  [springRules.SPRING_DATA_SAVE_IN_LOOP_HELPER]:
    'Collect the entities and call saveAll or deleteAll once after the loop; when rows must fail one by one, call saveAll per batch and handle the error per batch. This loop calls a function of this class that saves or deletes one entity, so it still writes once per iteration.',
  [springRules.SPRING_DATA_FILTER_IN_QUERY]:
    'Move the filter, count, sort or total into the query instead of doing it on the loaded rows: a where clause or an exists query for a filter, a count or exists query for a size or emptiness check, order by or a Sort argument for a sort, and an aggregate @Query (sum, max, group by) for a total.',
};

export function springMessage(rule: string): string | undefined {
  return ALLOWED[rule];
}
