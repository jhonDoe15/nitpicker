# Spring rules

Part of the [Java preset guide](../java-preset.md).

A project whose compile classpath has `spring-context` or `spring-boot`, or whose build files
(`build.gradle(.kts)`, `*.versions.toml`, `pom.xml`, comments removed) name `org.springframework`,
gets nitpicker's
Spring ruleset, [`languages/java/gradle/spring-ruleset.xml`](../../languages/java/gradle/spring-ruleset.xml),
added to its PMD run, next to nitpicker's rule set `pmd-ruleset.xml` (and the project's own `config/pmd/ruleset.xml` when
`tools.pmd.precedence` lists `"project"` too). Every
project's PMD run now gets the main and test compile classpaths and the main and test classes as
its auxiliary classpath (`pmd-aux-classpath.txt` in the report directory), so the rules match annotation and
supertype names exactly; `nitpickerPmd` therefore compiles the main and test classes first, and a
test compile error stops it. The manifest records `spring` and the
main `resourceRoots`. Whether the build files name Spring is read once from the head checkout and
handed to the base run through the head policy (`spring`, `-Pnitpicker.spring=true` for Gradle, the
Maven module analysis), so a change that adds Spring does not turn legacy violations into new
findings; a project that has Spring on the classpath only through a plugin keeps the per-snapshot
classpath detection. `SpringDataRowWriteInLoop`, `SpringDataNoFlush`, `SpringDataNoSaveInLoop`,
`SpringDataSaveInLoopHelper` and `SpringDataNativeQuery` run only when `spring-data-commons` or
`spring-data-jpa` is on the compile classpath (for Kotlin: or a Kotlin file imports
`org.springframework.data`); plain `EntityManager` code is left to `IoCallInLoop`.

Each rule allows one form and its message names it. A finding prints as `pmd/<rule>`, which is also
the `rule` of a config exception.

| Area          | Rules                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Beans         | `SpringConstructorInjection`, `SpringImmutableBeans` (also static non-final fields), `SpringBeanCollectionState` (a `final` `HashMap`/`ArrayList`/`HashSet`/... field of a singleton bean written to after startup), `SpringNoServiceLocator` (not in an `ApplicationContextInitializer` or `EnvironmentPostProcessor`), `SpringNoLazyInjection`, `SpringStaticPostProcessorBean` (a `@Bean` method that returns a `BeanPostProcessor` or `BeanFactoryPostProcessor`, subtypes included, or carries `@ConfigurationPropertiesBinding`, and is not `static` or takes a parameter other than `Environment` or `ObjectProvider`; `ApplicationContext` and `BeanFactory` parameters pass too, and `@Lazy` and `@Value` parameters are left to `SpringNoLazyInjection` and `SpringTypedConfiguration`), `SpringOrderedProvider` (`stream()`, `forEach`, `iterator()` or `spliterator()` on an `ObjectProvider`, or a for-each loop over one), `SpringLiteConfiguration` (a `@Configuration` class that declares `@Bean` methods, its own or inherited from a class or interface of the project's sources, without `proxyBeanMethods = false`), `SpringNoComponentScan` (not a library `@AutoConfiguration` that scans only its own package or below), `SpringHttpClientPerCall` (a `RestTemplate`, `RestTemplateBuilder`, `RestClient`, `WebClient` or `HttpClient` built inside a method that is not a `@Bean`, a `static` factory or a private helper only they call), `SpringHttpClientTimeouts` (a client, request factory, `new RestTemplateBuilder()` or Reactor Netty `HttpClient` built without timeouts in a field, constructor, `@Bean`, `static` factory or such a helper), `SpringNoPostConstructIo` (repository, JDBC, `EntityManager` or HTTP calls in `@PostConstruct`, `InitializingBean.afterPropertiesSet()`, a `@Bean(initMethod = ...)` method, or a private helper only they call)                                                                        |
| Lifecycle     | `SpringUnreleasedResource` (a non-static field of a stereotype, `@Configuration`, `@SpringBootApplication` or `@AutoConfiguration` class that the class assigns an executor, `Timer`, started `Thread`, Netty event loop group, Kafka client, Spring `ThreadPoolTaskExecutor` or any other `AutoCloseable` it builds itself, with no `@PreDestroy`, `DisposableBean.destroy`, `AutoCloseable.close`, `Lifecycle.stop`, `ContextClosedEvent` listener or `@Bean(destroyMethod = ...)` method that releases it), `SpringStartupCleanup` (a `bind`, `connect` or `start` call in a constructor, `@PostConstruct`, `afterPropertiesSet`, an `ApplicationRunner`, `Lifecycle.start` or a `@Bean` `initMethod` after the bean started event loops, a `Timer`, a thread or work on its own executor, outside a `try` whose `catch` or `finally` releases them)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Configuration | `SpringTypedConfiguration` (no `@Value` outside `@Configuration`, no `System.getenv`/`getProperty` of application keys in a stereotype bean (`@Component`, `@Service`, `@Repository`, `@Controller`, `@RestController`, `@ControllerAdvice`) other than `@Configuration`, `@SpringBootApplication`, `EnvironmentPostProcessor`, `ApplicationContextInitializer` and `main`, no `Environment.getProperty` in beans), `SpringValueSecretDefault` (a non-empty default for a secret-named key in `@Value("${...secret:default}")`, `@DefaultValue`, a `@ConfigurationProperties` field initializer or `getProperty(key, default)`; a boolean or numeric declaration and a `true` or `false` default hold no secret), `SpringProfileOnConfiguration`, `SpringNullOnlyConfigCheck` (a configuration string tested only for `null`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Proxies       | `SpringProxyMethodVisibility`, `SpringProxySelfCall` (both for the annotations in the table below), `SpringTransactionalAnnotation`, `SpringNoTransactionalController`, `SpringNoRequiresNew` (a write that must survive the caller's rollback, such as a failure status, is kept with an exception), `SpringNoSwallowedTransactionException` (also private helpers of a `@Transactional` class), `SpringTransactionalCheckedRollback` (a checked `throws` without `rollbackFor`), `SpringTransactionalReadOnlyWrite` (a database write or a change to a loaded entity under `readOnly = true`), `SpringAsyncExecutor` (a void method's failure goes to the `AsyncUncaughtExceptionHandler`, which logs it by default, so return `CompletableFuture` when the caller needs the outcome), `SpringScheduledFixedDelay` (a `fixedRate` task that is `@Async`, on the method, the class, a supertype or through a composed annotation, or any `fixedRate` task of a project that sets `spring.threads.virtual.enabled=true` or uses `SimpleAsyncTaskScheduler`; a pooled scheduler never runs one task twice at once), `SpringAnnotationBeforeProxy` (`@Transactional`, `@Async`, a cache annotation, `@Retryable` or `@PreAuthorize` on `@PostConstruct`, `afterPropertiesSet` or a `@Bean(initMethod = ...)` method), `SpringLockReleasedBeforeCommit`, `SpringWriteAfterCommitDropped`, `SpringCacheKeyOmitsParameter`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Web           | `SpringComposedMapping`, `SpringRestController`, `SpringValidRequestBody` (a `@RequestBody` without `@Valid` whose type declares a Bean Validation constraint, directly, inherited or through a `@Valid` field, or whose source is not in the project; a type without constraints has nothing to check), `SpringTypedResponse` (a handler returns `Object`, `JsonNode`, `Map<String, Object>`, `ResponseEntity<?>`, raw `ResponseEntity`, a list or `Optional` of those, or `null`), `SpringTypedRequestBody` (a `@RequestBody` that is an `Object`, `JsonNode`, `Map<String, Object>` or a list or `Optional` of those), `SpringNoErrorLeak` (the stack trace, or the message of a generic, JDK or persistence exception, reaching the response of an `@ExceptionHandler`), `SpringNoCrossOrigin`, `SpringCorsWildcard`, `SpringPasswordEncoder` (also the MD4, message-digest, LDAP SHA and SHA-256 encoders and `User.withDefaultPasswordEncoder()`), `SpringPermitAllAnyRequest`, `SpringCsrfDisabled`, `SpringHardcodedUser`, `SpringOutboundUrl` (no `RestTemplate`, `RestClient`, `WebClient` or JDK `HttpRequest` request or client whose URL comes from a request value, directly, through locals (several hops, reassignment) or by concatenation, or a `host(...)` in a `uri` lambda; a fixed or configured base URL plus `{variables}` is the allowed form; request values are listed below), `SpringOpenRedirect` (`"redirect:"` or `"forward:"` followed by a request value, `new RedirectView(value)`, `sendRedirect(value)` on `HttpServletResponse`, `location(value)` on a `ResponseEntity` builder, `ResponseEntity.created(value)`, `HttpHeaders.setLocation(value)`, and a `Location` header set with `header`, `set`, `add`, `setHeader` or `addHeader`; a fixed path with a changing last segment passes; a `"redirect:"` text that is only an argument of a `trace`, `debug`, `info`, `warn`, `error` or `log` call is a message, not a redirect) |
| JPA           | `JpaLazyFetching`, `JpaEntityClass`, `JpaManyToManyCascade`, `JpaManyToManySet`, `JpaVersion`, `JpaSequenceIds`, `JpaEnumString` (an enum field or `@ElementCollection` of enums without `@Enumerated(EnumType.STRING)`, or enum map keys without `@MapKeyEnumerated(EnumType.STRING)`), `JpaIdentityHashCode` (`hashCode` reading the `@GeneratedValue` id, or Lombok `@Data`/`@EqualsAndHashCode` without arguments on an entity), `JpaMultipleCollectionFetch` (two collections fetched into one query: `join fetch` in `@Query`, `@NamedQuery` or `createQuery`, Criteria `fetch`, or an entity graph), `JpaUnindexedForeignKey` (a `@ManyToOne` of an `@Entity` whose join column no `@Table` index or unique constraint leads with, and that is not the first `@Id`; quiet when migrations declare foreign keys, which the `foreign-key-index` hygiene check reads, and in a MySQL-only project)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Spring Data   | `SpringDataDerivedQuery` (every declared repository method has `@Query`; inherited methods such as `findById` and `save` stay legal), `SpringDataNativeQuery` (also `EntityManager.createNativeQuery`), `SpringDataModifyingQuery`, `SpringDataWriteWithoutTransaction` (a declared `@Modifying` query or derived delete without `@Transactional`), `SpringDataNoSaveInLoop`, `SpringDataBatchOfOne`, `SpringDataRowWriteInLoop`, `SpringDataSaveInLoopHelper`, `SpringDataFilterInQuery`, `SpringQueryConcatenation`, `SpringDataNoFlush`, `SpringDataNamedParameters`, `SpringDataQueryTextBlock`, `SpringPagedCollectionFetch`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| Tests         | `SpringUnusedContext`, `SpringTransactionalHttpTest` (test sources only, from `spring-test-ruleset.xml`; see [Review rules](review-rules.md))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

**Request values.** `SpringOutboundUrl` and `SpringOpenRedirect` share one set of sources. A value comes from
the request when it is read from a parameter of a method or constructor that is judged, as one of:

- a `String`, `CharSequence`, `URI` or `URL` parameter;
- a no-argument getter or record accessor on any other parameter object (`form.getNext()`, `form.next()`) whose
  result is a `CharSequence`, `URI` or `URL`, or whose name contains `url`, `uri`, `href`, `host`, `endpoint`,
  `address`, `target`, `location`, `link`, `callback` or `origin`;
- `getParameter`, `getParameterValues`, `getHeader`, `getHeaders` or `getQueryString` on a Jakarta or javax
  `ServletRequest` / `HttpServletRequest` parameter, and the same reads on Spring `WebRequest` / `NativeWebRequest`;
- `get`, `getFirst` or `getOrDefault` on a `Map` or `MultiValueMap` parameter (`@RequestParam Map<String, String>`).

The value is followed through locals and reassignments (several hops) and concatenation. Not judged: `@Bean`
methods, `@Configuration` classes, constructors of `@Component`, `@Service`, `@Repository` and controller classes
(they receive configuration, not requests), `@Value` parameters, and a private helper that only constants reach
(literals, constant names, or locals set only from them). `SpringOutboundUrl` also ignores `buildAndExpand`, `expand`,
`path`, `pathSegment`, `queryParam`, `queryParams`, `replaceQueryParam` and `fragment` arguments.

A variable does not carry the value, so a target chosen from constants passes, where it appears in: the condition of
a `?:`, the subject or a label of a `switch`, a comparison or logical operator (`==`, `!=`, `<`, `>`, `<=`, `>=`,
`&&`, `||`), `!`, `instanceof`, or the key (first argument) of `get`, `getOrDefault` or `containsKey` on a map.
`ALLOWED.getOrDefault(next, "/home")` reads only `ALLOWED`, and `ok ? "/a" : "/b"` reads nothing, while
`ok ? next : "/"` and the fallback of `getOrDefault` still read `next`.

**When PMD runs without the engine.** PMD recognizes injection and checks assignments and
increments in the field's class. For calls in a private helper, PMD follows one level of
unqualified calls, `this` calls and `this::method` references in that class. Every use must
run during the relevant lifecycle phase, wherever in the declaring top-level class they sit, so a call from an
inner or anonymous class counts and lifts the exemption. Calls on another instance (`other.helper()`) are not
counted. A field-write exemption applies only to a private field with a single declarator, and counts only writes
inside the same top-level class. PMD matches a literal `@Bean(initMethod = "...")`
in the same file by method name and the factory's declared return type. A deeper chain of
helpers, setup in another class or a listener registered elsewhere can still produce an
extra client or collection warning. PMD can miss startup I/O when the factory is in another
file or returns an interface instead of the implementing class.

**Kotlin.** PMD reads Java sources only, so every rule in this table checks the Java files of a
project, on Gradle and Maven alike. In a kotlin-preset project every rule of the table except
`SpringQueryConcatenation` (covered there by `kotlin-source/SqlStringBuilding`) also runs on the main
Kotlin sources, under the same ids and exception route, from the Kotlin syntax facts (see
[Kotlin preset: Spring rules](../kotlin-preset/review-rules.md#spring-rules)). Kotlin classes of a Java-preset project (a mixed module)
get none of these rules. The Spring configuration file checks
([below](spring-configuration-files.md)) do not depend on the language and apply to Kotlin projects
too, and `missing-enable` and `untrimmed-request-text` scan the Kotlin sources (`untrimmed-request-text` needs a Spring controller, so a plain Java project has nothing to trim).

**Type laundering (decision).** The Java counterpart of the TypeScript `as` and `any` bans is the unchecked
conversion, not the checked cast: a cast to a concrete type is checked at run time and is what Java offers
after an `instanceof` check, and `Object` as a parameter or field type is the counterpart of `unknown`, so
neither is a finding (no PMD, Checkstyle or Error Prone rule against them has a general recommendation behind
it). What launders a type is the compiler's `rawtypes` and `unchecked` lint categories: a raw `List`, an
unchecked generic cast. Narrow with `instanceof` (a pattern match), give the type its arguments, or parse
untrusted input once at the boundary. `@SuppressWarnings("unchecked")` and `"rawtypes"` hide those warnings
from the compiler only; this preset's [inline suppression](#spring-rules) scan covers the PMD, SpotBugs and
Error Prone names.

**Inline suppressions.** PMD would let a change silence any rule without review. nitpicker runs PMD
with `--suppress-marker` set to a string no code uses, so `// NOPMD` comments do nothing. PMD still
honors `@SuppressWarnings` with `"PMD..."`, `"all"`, `"unused"`, `"serial"` or `"fallthrough"`, and
evaluates constant expressions there, so nitpicker reports each such annotation, and any whose
arguments are not plain string literals, as `pmd/InlineSuppression` (the engine's `java-suppressions`, for every
Java project; unicode escapes are decoded and strings and comments skipped first; with the engine off or failing
the run says that the check did not run). The one accepted marker is
`@SuppressWarnings("PMD.SpringDataNativeQuery")` on a method: native SQL is sometimes needed, and
the decision belongs on that one method rather than in a config exception that covers paths.
Compiler-only warnings such as `"unchecked"`, `"rawtypes"` and `"cast"` are not reported by this
scan, and they hide nothing either: the javac lint blanks every `@SuppressWarnings(...)` out of the
copy it compiles, in main and in test sources, so a bare `@SuppressWarnings("unchecked")` over an
unchecked operation leaves its `javac/unchecked` finding in place.

SpotBugs has no switch to ignore its annotations, so the same scan reports every annotation
SpotBugs honors as `spotbugs/InlineSuppression`: any name ending in `SuppressFBWarnings`, any
prefixed name ending in `SuppressWarnings` (such as a project's own `@AcmeSuppressWarnings`), and
`edu.umd.cs.findbugs.annotations.SuppressWarnings`; a SpotBugs exception names the bug pattern, for example
`spotbugs/EI_EXPOSE_REP`. Checkstyle's bundled `google_checks.xml` honors
`@SuppressWarnings("checkstyle:...")` and `CHECKSTYLE.OFF`, `CHECKSTYLE.SUPPRESS` comments;
nitpicker writes a copy without those filters (and without the optional xpath suppression file
the bundled config would read from the working directory), so they suppress nothing.

**Project configs are an explicit opt-in.** A project's `config/pmd/ruleset.xml` or
`config/checkstyle/checkstyle.xml` used to replace nitpicker's rules silently. Now they are read only
when `nitpicker.config.json` names them in `tools`, for example
`{ "tools": { "pmd": { "precedence": ["project", "nitpicker"] }, "checkstyle": { "precedence": ["project"] } } }`;
see [Your project's tool configs](../usage.md#your-projects-tool-configs). A project config chosen
this way is used as written, including its own suppression filters, and every file under
`config/pmd/` or `config/checkstyle/` goes into the cache key, since a config can reference its
neighbors. The init script reads its `nitpicker.*` Gradle properties from the command line only,
so a `gradle.properties` entry cannot opt in on the project's behalf (`nitpicker.archunit.includes`
is the exception: it only picks which test classes run). It sets the Checkstyle config on the
Checkstyle tasks after the build script runs, so a `checkstyle { configFile = ... }` block in the
project's build does not replace it either. The same holds for the SpotBugs settings a build
declares (an exclude filter, effort, threshold): nitpicker runs its own SpotBugs task and SpotBugs
jar, so a `spotbugs { }` block or `spotbugs-maven-plugin` configuration changes nothing until
`tools.spotbugs` opts in, and the run says it ignored them. Error Prone flags in
`options.errorprone`, a `nullaway { }` block or `maven-compiler-plugin`'s `compilerArgs` are ignored
the same way until `tools.errorprone` opts in: nitpicker's runner compiles with its own flags only.

**Test sources are linted too.** PMD, Checkstyle (`checkstyleTest`, reported in
`checkstyle-test.xml`), Error Prone, google-java-format and the inline suppression scan cover
`src/test/java` and every other test source set (`integrationTest`, `testFixtures`; on Maven the
test roots, `build-helper-maven-plugin` `add-test-source` ones included) as well as the main
sources, with the test rules, the way the TypeScript preset lints its tests; the
file and folder limits already counted test files. A `jmh` or `benchmark` source set is neither main nor test code: nitpicker
neither compiles nor lints it on Gradle, as Maven ignores a source folder build-helper does not add. PMD runs nitpicker's own rule set,
[`languages/java/gradle/pmd-ruleset.xml`](../../languages/java/gradle/pmd-ruleset.xml): the
errorprone, bestpractices, performance and multithreading categories (security runs on main sources
only; the rules each category leaves out are listed under "Additional PMD categories" in [Slice 2](slice-2-cli-and-reporter-integration.md)) without
`UnitTestAssertionsShouldIncludeMessage` and `UnitTestContainsTooManyAsserts`, which set an
assertion style the TypeScript preset does not have,
plus design's `AvoidCatchingGenericException` (no `catch (Exception e)`, `RuntimeException` or
`NullPointerException`; errorprone already covers `Throwable`), as the TypeScript and Python presets
forbid broad catches (the message says that a test uses `assertThrows`, as Checkstyle's `EmptyCatchBlock` message does),
and the rules for boolean logic with an exact simpler form, whose messages print that form: design's
`SimplifyBooleanReturns`, `SimplifyBooleanExpressions`, `SimplifiedTernary`, `SimplifyConditional`,
`CollapsibleIfStatements` and `LogicInversion`, codestyle's `ConfusingTernary` for a negated condition
with an else, and nitpicker's `NegatedOperands` (see "PMD rules tuned by nitpicker" in
[Slice 1](slice-1-tools-reports-and-identities.md)), as the Python preset's ruff `SIM` rules do. A test with no assertion still fails (`UnitTestShouldIncludeAssert`, which
also counts MockMvc's `andExpect` and `andExpectAll`, BDDMockito's `then(...).should()`,
`WebTestClient`'s `expectStatus`/`expectBody`/`expectHeader` and `StepVerifier`'s `expectNext`,
`verifyComplete` and friends), and a class in test sources named like a test but without test
methods fails (`TestClassWithoutTestCases`), except `*ArchTest` and `*ArchitectureTest` classes,
which hold ArchUnit rules. The rules that only make sense in tests live in
[`pmd-test-ruleset.xml`](../../languages/java/gradle/pmd-test-ruleset.xml) (and, for a Spring project,
[`spring-test-ruleset.xml`](../../languages/java/gradle/spring-test-ruleset.xml)); the init script and
the Maven side wrap them in `pmd-tests.xml` in the report directory, which excludes the main source
directories, so a main class such as `TestDataGenerator` is not a test (see
[Review rules](review-rules.md)). The Spring rule set reads main sources only: the init script and the Maven side wrap it, with
`pmd-main-ruleset.xml`, in `pmd-main.xml` in the report directory with an exclude pattern per test
source directory, since field injection and package-private test methods are the norm in tests. A PMD rule that flags
legitimate test code, such as `SystemPrintln` in a test of console output, or `CloseResource` on a
`PrintStream` handed to `System.setOut`, takes an exception like any other: `{ "rule": "pmd/<rule>", "paths": [...],
"reason": "..." }`. PMD messages that name a line ("first occurrence is on line 12") lose the number
in the finding's identity, so moving code does not re-report them. SpotBugs, the structure limits
and CRAP stay on main code, as in the TypeScript preset.

**Exceptions.** Every Spring message except `SpringDataNativeQuery` ends with the exception to add
when the code is right, for example `{ "rule": "pmd/SpringDataNoSaveInLoop", "paths": [...],
"reason": "..." }`.

**How the web, security, data and transaction rules decide.**

- `SpringTypedResponse` and `SpringTypedRequestBody` look at methods annotated with a mapping
  annotation (`@GetMapping`, ..., `@RequestMapping`) or `@ExceptionHandler`. A `return null;` in the
  handler itself counts; a lambda inside it does not. Untyped means `Object`, `JsonNode` (and
  `ObjectNode`), a raw `Map` or one whose value type is `Object` or `?`, a raw `ResponseEntity`,
  and any of those inside a `List`, `Optional`, `ResponseEntity`, `Map` value, `CompletionStage` or
  reactive `Publisher`, two levels deep (`List<Map<String, Object>>`, `Mono<ResponseEntity<?>>`).
  `Map<String, String>`, `Map<String, ? extends Number>`, `MultiValueMap<String, String>` form
  posts, `Optional<T>`, `List<T>`, `ResponseEntity<Void>` and `ResponseEntity<T>` are fine. An
  untyped field inside the bound record or class (`record CreateOrder(Map<String, Object> attributes)`)
  and `@JsonAnySetter` are `archunit/spring-typed-request-field` (see Spring architecture rules).
- `SpringCorsWildcard` fires on a `"*"` origin (`setAllowedOrigins`, `addAllowedOrigin`, the
  pattern forms and the registry's `allowedOrigins`) only when the same method also allows
  credentials (`true` or `Boolean.TRUE`), and on a `@CrossOrigin` with origin `"*"` and
  `allowCredentials = "true"`. A filter chain is identified by the variable at the start of its call chain (`http`).
  `SpringCsrfDisabled` (`csrf(...disable())`, `csrf(AbstractHttpConfigurer::disable)`,
  `csrf().disable()`, `csrf(ServerHttpSecurity.CsrfSpec::disable)`) accepts a chain that also sets
  `SessionCreationPolicy.STATELESS` or a `NullSecurityContextRepository` (servlet), or
  `securityContextRepository(NoOpServerSecurityContextRepository.getInstance())` (WebFlux), and an
  OAuth2 resource server chain (`oauth2ResourceServer(o -> o.jwt(...))`, `opaqueToken` or
  `authenticationManagerResolver`) whose
  `formLogin`, `httpBasic`, `rememberMe` and login flows are absent or disabled
  (`formLogin(AbstractHttpConfigurer::disable)`, `httpBasic(b -> b.disable())`,
  `formLogin().disable()`). `SpringPermitAllAnyRequest` fires on `anyRequest().permitAll()`,
  `anyExchange().permitAll()` and `requestMatchers("/**").permitAll()` or
  `pathMatchers("/**").permitAll()` unless the chain is scoped by `securityMatcher(...)` or the
  matcher names an `HttpMethod` (the `OPTIONS` preflight case), and on
  `web.ignoring().requestMatchers("/**")`. `SpringHardcodedUser` fires on
  `.password("literal")`, `.password(encoder.encode("literal"))` or a local variable or field
  initialized with a literal, on a `User` builder or an `inMemoryAuthentication()` user.
- `SpringQueryConcatenation` checks the first argument of `EntityManager.createQuery` and
  `createNativeQuery`, of the `JdbcTemplate` and `NamedParameterJdbcTemplate` query and update
  methods, and of `JdbcClient.sql`. It fires on `+` with a non-constant operand (a variable, a
  call; `UPPER_CASE` names count as constants), `String.format`, `formatted`, `concat`, `replace`,
  `String.join` and `MessageFormat.format` with a non-constant argument, a `StringBuilder` (inline
  or in a variable) that has a non-constant `append`, and a local variable initialized, reassigned
  (`sql = sql + name`) or extended with one of those. Constant pieces pass: literals, `UPPER_CASE`
  constants, a ternary between two literals (`desc ? "desc" : "asc"`), `String.format` with only
  literal arguments, the placeholder list `String.join(",", Collections.nCopies(n, "?"))`, and a
  local variable that holds only such pieces and is never reassigned. A text block, a constant,
  and values passed as bind parameters are the allowed form; for a list of values,
  `NamedParameterJdbcTemplate` or `JdbcClient` with `in (:ids)`. `EntityManager.createNativeQuery` also falls under `SpringDataNativeQuery`:
  the method needs the same `@SuppressWarnings("PMD.SpringDataNativeQuery")` marker.
- Per-row writes. A write in a branch that always returns, throws or breaks out of every loop runs
  once and none of these rules reports it. `SpringDataNoSaveInLoop` (direct `save`, `delete`, `persist`, ... in a loop)
  also covers `forEachRemaining(repository::save)` and a `Consumer` variable holding
  `repository::save` that a loop calls or a `forEach` receives. `SpringDataBatchOfOne` fires on
  `saveAll`/`deleteAll`/`deleteAllById` called in a loop with a one-element `List.of`, `Set.of`,
  `Collections.singletonList` or `singleton`, inline or through a variable declared in the loop, also
  through `stream()`, `filter`, `map`, `toList()`, `collect(...)` and the like or a cast
  (`List.of(o).stream().filter(...).toList()`), or a fresh `new ArrayList<>()` (any empty `Collection`
  constructor) given exactly one `add` of a single element in the loop body and no other change;
  `List.of(array)` with one `Object[]` argument holds the array's elements and is not reported,
  inline or in a variable.
  `SpringDataRowWriteInLoop` fires, in a loop, on any other repository call whose result is
  discarded (a `@Modifying` update, a `deleteBy...`; also the body of an `ifPresent`,
  `ifPresentOrElse` or `executeWithoutResult` lambda, while the value of a `map` lambda is kept), on a call whose name starts with a write verb
  (`update`, `delete`, `remove`, `mark`, `set`, `rename`, `insert`, `upsert`, `increment`,
  `decrement`, `reset`, `clear`, `purge`, `archive`, `touch`) even when its result is used
  (`count += repository.markSold(id)`), on `Query.executeUpdate()` (not when the query binds an
  `Iterable` with `setParameter` to the name of an `in :ids` or `= any(:ids)` clause and binds no loop
  variable besides, which updates a chunk at once; the query may be held in a local and bound in
  separate statements, its text may be a constant, and a one-element `List.of(id)` is not a chunk) and on
  `forEach(repository::method)`. A method reference is reported even over chunks
  (`chunks.forEach(repository::retireAll)`): PMD does not see the referenced method's parameters, so
  write that loop as a lambda (`chunks.forEach(chunk -> repository.retireAll(chunk))`). It never fires on read names (`find`, `get`, `read`, `count`,
  `exists`, `query`, `stream`, `search`, `load`, `fetch`, `list`, `is`, `has`) or on a call that
  receives a collection as its first argument, or one and no loop variable (a chunk of ids is already
  set-based; `retain(id, kept)` still writes one row per `id`); the `saveAll`/`deleteAll` family
  and `flush` are left to the other rules. `SpringDataSaveInLoopHelper` follows one level: a loop
  (or a `forEach`, `map` or `peek` callback on a stream, `Iterable`, `Iterator` or `Map`) that calls
  `store(x)` or `this::store` of the same class, where `store` saves or deletes through a
  repository or `EntityManager`; a call that passes an `Iterable` to an overload whose parameter is
  one too is a batch and is skipped, while a parameter typed `Object`, `Serializable` or a type
  parameter takes the element and the list alike and is followed. A per-row `try`/`catch` around the call still counts: per-row
  error handling is done with `saveAll` per batch and error handling per batch, or an exception
  for the import. All of them skip a loop, or a `forEach` lambda, that also calls
  `EntityManager.clear()`. Whether `clear()` runs every so many items or on every item is not
  checked.
- `SpringUnreleasedResource` counts a field as owned when the class assigns it, in its
  initializer or any method or constructor, a value it builds itself: a constructor call, a static
  factory named `new*`, `create*`, `open*`, `connect*` or `build*` (not `newDirectExecutorService`,
  which starts no threads), or `build()`/`create()` at the
  end of a builder chain that starts at a type or a constructor, whose type is `ExecutorService`,
  `Timer`, a Netty `EventExecutorGroup`, `DisposableBean` or `AutoCloseable` (not the in-memory
  streams and writers, `java.util.stream` streams or the JDK `HttpClient`, whose threads stop when
  it is no longer used); a wrapper such as `Executors.unconfigurableExecutorService(...)` around one
  of those; or a `Thread` the class starts. Injected values, static fields (which `ClassLoadEffect`
  covers) and a field returned from a `@Bean` method of the class are left alone. A release is a
  `shutdown`, `shutdownNow`, `close`, `shutdownGracefully`, `cancel`, `interrupt`, `stop`,
  `destroy`, `dispose`, `terminate`, `disconnect` or `release` call on the field, or the field
  passed to a method whose name contains `shutdown`, `close`, `stop`, `terminate`, `dispose`,
  `destroy`, `release` or `cancel`, anywhere in the class, as long as the class has a method Spring
  calls at shutdown; inside that method, any call on the field or with the field as an argument
  (`ExecutorUtils.gracefully(pool)`) counts as its release. A public `shutdown()` on a scanned
  component does not count by itself, since Spring infers `close` and `shutdown` only for `@Bean`
  definitions. A field handed to another owner that closes it is reported; lift it with an
  exception for `pmd/SpringUnreleasedResource` on that path.
- `SpringStartupCleanup` looks at the startup method itself, not at the helpers it calls, and needs threads that are already running when the call fails: a Netty event
  loop group or a `Timer` field or local of the class, or, earlier in the same startup method, a
  started `Thread` or a task given to the class's own executor (executors start their threads on
  the first task). A `try` around the call whose `catch` or `finally` calls a method named like a
  release (`shutdown`, `close`, `stop`, `cancel`, `cleanup`, `abort`, ...) or whose `catch` does not rethrow
  passes. `start()` on a `Thread`, a `Matcher` or a `StopWatch` is not a failing call.
- `SpringDataFilterInQuery` fires when the result of a repository query is filtered, counted,
  sorted or totalled in memory. A result is what a repository method returns as an `Iterable`,
  a `Stream` or a `Flux`: `findAll()`, `findAllById`, `findAll(spec)`, a declared `@Query` or
  derived method, and the `getContent()` of a `Page` or `Slice`. Save, delete, count and exists
  methods are not results. The rule fires on:
  - a count or emptiness check: `size()`, `isEmpty()`, `stream().count()`, and `count()` or
    `hasElements()` of a `Flux`;
  - a total: `mapToInt`, `mapToLong` or `mapToDouble` followed by `sum`, `max`, `min`, `average`
    or `summaryStatistics`, `map(...).reduce(..., Long::sum)` (or `add`, `max`, `min`),
    `stream().max(comparator)` or `min(comparator)`, and `collect` with `counting()`,
    `summingX`, `averagingX` or `groupingBy(key, counting())`;
  - a sort: `stream().sorted(comparator)` or the `sort(comparator)` of a `Flux`;
  - a filter: `stream().filter`, `anyMatch`, `allMatch` or `noneMatch`, and the `filter`, `any`
    or `all` of a `Flux`.

  `parallelStream()` counts as `stream()`, and a returned `Stream` is used directly.

  For a total, a sort or a filter, the lambda or method reference must read only getters of the
  row (`row.getStatus()`, `Row::getTotal`, also `row.getCustomer().getName()`), compared with
  constants, parameters or locals through `==`, `equals`, `compareTo`, `isBefore`, `isAfter`,
  `contains`, `startsWith`, `endsWith` or the `Comparator` factories. A call to anything else
  (a service, a helper, `this`) leaves the line alone. Nitpicker then reads the `@Entity`,
  `@Embeddable` and `@MappedSuperclass` sources of the project and keeps the finding only when
  every getter maps to a field that is stored, following a chain such as `getCustomer().getName()`
  through the field types: a getter with no field behind it (a computed property) in any entity,
  a `@Transient` or `transient` field, a `record` and a type that is not an entity of the project
  are not reported, since the database cannot evaluate them. The Kotlin preset applies the same
  rule to Kotlin entities; it does not follow a local that holds the rows. A sort or a total is not reported on
  a bounded result (a `Pageable` or `Limit` argument, a `Page` or `Slice`, or a
  `findFirst`/`findTopN` method), and neither is a count, since sorting or counting one page is a
  display concern; a filter on a page is reported, because it leaves the page short.

  `findAll()` without arguments keeps its older, wider forms: any `stream().filter/count/anyMatch/
  findFirst/...` and the `Flux` forms `filter`, `filterWhen`, `count`, `any`, `all`,
  `hasElements`, `next`, `take` and `elementAt`, whatever the predicate reads. On a reactive
  repository it also fires on `collectList()` followed by `map`, `flatMap` or `filter` with
  `List::size`, `List::isEmpty` or a lambda that calls `size()`, `isEmpty()` or `stream()` and a
  filter on the list, and on `collectList().block()` followed by the blocking forms. A local that
  holds a result counts as the call when the block that declares it reads it exactly once, in
  one of these forms; a local read more than once is left alone, since the method uses the rows.
  Mapping each row to a DTO is not reported. The TypeScript and JavaScript counterpart is
  `nitpicker/no-in-memory-query` and the Python one is `in-memory-query`.

- `JpaMultipleCollectionFetch` reports a query that fetches two collections side by side, so the
  database returns one row for every pair of their elements (and Hibernate throws
  `MultipleBagFetchException` for two lists). It reads JPQL with two `join fetch` of to-many fields
  in `@Query`, `@NamedQuery` and `createQuery`/`createSelectionQuery` (a literal or a constant of the
  class), an `@EntityGraph(attributePaths = ...)` of a repository or a `@NamedEntityGraph` with two
  collection attributes, and Criteria `fetch` calls on one `Root` (and the `Fetch` or `Join` taken
  from it) in one method or `Specification` lambda. A field is a collection when its type is a JDK collection or it carries
  `@OneToMany`, `@ManyToMany` or `@ElementCollection`; entities are found by class name or
  `@Entity(name)` under the source roots, superclasses included. A chain along one collection
  (`join fetch o.lines l join fetch l.parts`), a collection next to to-one relations, and plain
  `join` without `fetch` pass, and so does a field whose entity is not found. Fetch one collection
  per query and load the others in their own query, or with `@BatchSize` or
  `@Fetch(FetchMode.SUBSELECT)`. The TypeScript and JavaScript counterpart is
  `nitpicker/no-multiple-collection-joins` and the Python one is `multiple-collection-joins`.
- `SpringPagedCollectionFetch` reports a repository method that takes a `Pageable` or `Limit`, or
  returns a `Slice` or `Page`, when its `@Query` (not `nativeQuery`) has `join fetch` on a
  collection, or its `@EntityGraph(attributePaths = ...)` names one (a named graph is not judged),
  and a `createQuery` or `createSelectionQuery` whose text has `join fetch` on a collection and
  whose result is limited with `setMaxResults` or `setFirstResult` in the same chain (a query kept
  in a variable and limited later is not judged). A collection is an `@OneToMany`, `@ManyToMany` or
  `@ElementCollection` field, or a collection-typed field, of the entity in the project sources;
  `join fetch` of a to-one relation and entities the sources do not declare are not reported. When
  several classes of the project share the entity's name, this rule and `JpaMultipleCollectionFetch`
  read the one annotated `@Entity`, `@Embeddable` or `@MappedSuperclass`. Hibernate cannot limit
  such a query in SQL, so it reads every matching row and cuts the page in memory (warning
  HHH90003004). Page the ids, then fetch the collection for those ids in a second query, or load the
  collection with `@BatchSize` or `@Fetch(FetchMode.SUBSELECT)`. TypeORM, SQLAlchemy and Django page
  such queries in SQL or load the collection in a second query, so the other presets have no
  counterpart.
- `SpringTransactionalCheckedRollback` reports the `throws` clause of a `@Transactional` method
  (or a public method of a `@Transactional` class) that names a checked exception, unless the
  annotation has `rollbackFor` or `readOnly = true`. `SpringTransactionalReadOnlyWrite` reports a
  write from the shared list below (a call or a method reference such as `forEach(repo::save)`) in
  a method under `readOnly = true`, set on the method or inherited from the class; any
  `@Transactional` on the method, the jakarta one included, overrides the class. It also reports a
  setter call or field write on an entity the same method loaded into a local from a repository
  `find...`, `get...`, `read...`, `query...`, `search...`, `load...` or `fetch...` method (unwrapped
  with `orElseThrow()`, `orElse`, `orElseGet` or `get()`) or from `EntityManager.find`,
  `getReference` or `merge`: dirty checking would write it in a normal transaction and drops it under
  `readOnly`. Map the entity to a DTO when the change only shapes the response. Nitpicker drops
  such a finding when the local's declared type is a class or record of the project sources without
  `@Entity` (a DTO projection). `SpringTransactionalReadOnlyWrite` also counts a repository call that
  returns `int`, `Integer` or `void` as a `@Modifying` query whatever its name, unless the name
  starts like a read (`find`, `get`, `count`, `exists`, `sum`, `total`, `max` and the like), and
  drops the finding when the repository interface in the project sources declares that method with
  `@Query` and without `@Modifying` or `@Procedure`. `SpringProxySelfCall` also reports
  `this::method` references.
  `SpringNoSwallowedTransactionException` also covers a private or package-private helper of a
  `@Transactional` class, and a helper that a `@Transactional` method of the same class calls.
  It reads one file and leaves a catch alone in these cases (#5969): the `catch` calls
  `setRollbackOnly()` on a Spring, JTA, JPA or EJB transaction, or a `private`, `final` or `static`
  helper of the class that always throws, directly, with no `return`, `break` or `continue` before
  it (for the helper, none in an enclosing `finally` either); or the `try` calls only JDK file,
  number, text and time types, `Optional.of`, `ofNullable` and `empty`, `Class.getName` and
  `getSimpleName`, Jackson, Gson or SLF4J, with no lambda, method reference, project
  constructor or for-each loop, and every resource is created by such a call. A `catch` of only
  `NoResultException` or `NonUniqueResultException` also allows `EntityManager` and query calls, and
  a `catch` of only `EmptyResultDataAccessException` or `IncorrectResultSizeDataAccessException`
  allows the `query` methods of Spring's own JDBC template types when every argument is a literal,
  an array or a value of a plain type such as `String`, `Long` or `UUID`, so no mapper object of
  the project can be among them. Every other call keeps the finding, also a `REQUIRES_NEW` method
  of another class. With compiled classes, the effects engine also reads across files: it leaves
  alone such a JDBC catch when everything the `try` runs, in this class or another, is a JDBC query
  whose mappers are lambdas, or a library call that can run no project code it has not read, with no
  proxy on the way. A function, stream, iterator or view that it cannot follow keeps the finding,
  and so does a second catch on the same line that it cannot clear.
  Not looked at: code those allowed calls run on an argument, such as a getter Jackson reads or a
  `toString` that a log message calls. `effects/SwallowedRollback` follows those across files.
- `SpringAnnotationBeforeProxy` reports `@Transactional` (Spring, jakarta or javax), `@Async`,
  `@Cacheable`, `@CachePut`, `@CacheEvict`, `@Retryable` or `@PreAuthorize` on a `@PostConstruct`
  method, on `afterPropertiesSet()` of an `InitializingBean`, or on a no-argument method that a
  `@Bean(initMethod = ...)` of the same file names, in the class that `@Bean` method returns (or a `new` it returns, also through a chain of local
  variables, not a class it only passes to that constructor). A name written with its outer classes or
  the file's own package (`new Outer.Inner()`) counts too; a class of another package does not. Spring
  calls these on the raw bean before it wraps it in its proxy, so the annotation does nothing there:
  the start-up work runs without a transaction, blocks start-up, or skips the cache. Do the work in an
  `@EventListener(ApplicationReadyEvent.class)` method or an `ApplicationRunner`.
- `SpringLockReleasedBeforeCommit` reports a `synchronized` method, neither `static` nor `private`,
  that carries `@Transactional` (Spring, jakarta or javax) without `readOnly` (a `readOnly` other than
  the literal `false` counts as set) and without `NOT_SUPPORTED`, `NEVER` or `SUPPORTS` propagation.
  The monitor is released when the method returns, and the proxy commits after that, so a second
  thread can take the lock and still read the rows as they were before the commit. Take the lock in a
  caller around the transactional call, or lock in the database: `@Version`, or a query with
  `@Lock(PESSIMISTIC_WRITE)`.
- `SpringWriteAfterCommitDropped` reports a `save`, `delete`, `insert`, `update` or `remove` call on
  a `JpaRepository` (the verb followed by an uppercase letter, a digit, `_` or nothing, so
  `updatedSince` is a read), an `EntityManager` `persist`, `merge` or `remove`, or a `JdbcTemplate` or
  `NamedParameterJdbcTemplate` `update` or `batchUpdate` in a `@TransactionalEventListener` method
  whose phase is not `BEFORE_COMMIT` (outside lambdas and anonymous classes). After the commit the
  finished transaction is still bound to the thread, so the write joins it and is never committed,
  without an error. A listener whose own `@Transactional`, or without one its class's, has
  `propagation = REQUIRES_NEW` or `NOT_SUPPORTED`, or with `@Async` on the method or its class, is not
  reported. Repositories of other Spring Data stores (MongoDB, Redis, Elasticsearch) are not judged.
  `SpringNoRequiresNew` leaves `REQUIRES_NEW` on a `@TransactionalEventListener` method alone.
- `SpringCacheKeyOmitsParameter` reports a parameter of a `@Cacheable` method, neither `static` nor
  `private`, whose `key` is a string that does not name it (`#name`, `#p0` and `#a0` name it) while
  the method body reads it (reads inside a nested or anonymous class do not count). Calls that differ
  only in that parameter share one cache entry, so the second caller gets the first caller's result; a
  SpEL constant key such as `'all'` or `#root.methodName` leaves every parameter out. Name every
  parameter the result depends on, `key = "{#customerId, #status}"`, or drop `key` so all parameters
  form the key. A key that reads `#root.args` is not judged, and neither is a method whose key names a
  `String` parameter that the body does not read (a key the caller builds), a method without `key`,
  with a `keyGenerator`, or with a `key` given as a Java constant, and `@CachePut` or `@CacheEvict`.
- Writes and transactions share one list of writes: a repository or `EntityManager` write named as
  above (a verb name counts when the verb is followed by an uppercase letter, a digit, `_` or
  nothing, so `updatedSince` is a read), `JdbcTemplate` or `NamedParameterJdbcTemplate` `update` and `batchUpdate`, `JdbcClient`
  `update()` and `Query.executeUpdate()`, `execute` on either JDBC template when its SQL (a literal
  or a string constant of the same file) starts with `insert`, `update`, `delete`, `merge`,
  `upsert`, `replace` or `truncate`, a jOOQ `insertInto`, `update`, `deleteFrom` or `mergeInto`
  chain that runs (`execute`, `executeAsync` or a `fetch...` after `returning`), the
  `DSLContext` `executeInsert`, `executeUpdate` and `executeDelete` calls, and `store`, `insert`,
  `update`, `delete` or `merge` on a jOOQ `TableRecord`, and `execute` after a jOOQ `truncate`.
  `SpringDataWriteWithoutTransaction` reports a method
  declared on a Spring Data repository that is annotated `@Modifying`, or named as a derived delete
  (`deleteBy...`, `removeAllBy...`) on a `JpaRepository`, when neither the method nor the interface
  carries `@Transactional` (Spring Data opens transactions only for the methods it inherits).
  Nitpicker drops both rules' findings when a superclass or interface in the project sources carries
  `@Transactional`, and a `SpringDataWriteWithoutTransaction` finding when the project's main sources
  call the method and every call runs in a transaction reached through the Spring proxy: a public
  `@Transactional` method, a public method of a `@Transactional` class, or a transaction template
  callback. A read-only transaction does not count, nor does a `static` or `final` method, one marked
  `@PostConstruct` or `@TransactionalEventListener`, one called on an object built with `new`, or one
  its own class or a subclass also calls outside a transaction. Calls are matched as for
  `SpringMultiWriteWithoutTransaction` below.
  `SpringMultiWriteWithoutTransaction` reports a public method of a `@Service`, `@Component` or
  `@Repository` class without `@Transactional` on it or the class that makes two or more of those
  writes, counting each call of a non-public helper that writes, and a helper's own writes; writes inside
  `TransactionTemplate.execute`/`executeWithoutResult` or `TransactionalOperator.execute` do not
  count, nor do writes inside a jOOQ `DSLContext.transaction` or `transactionResult` lambda made through
  its configuration (`DSL.using(cfg)`, `cfg.dsl()` or a local holding one; a write through the outer
  context still counts), a method that uses `TransactionalOperator.transactional` is left alone, and two writes on
  different branches of one `if`, `?:`, `switch` or `try`/`catch` count once, as do a write in an
  `if` branch that ends in `return` or `throw` and a write after that `if`; a `finally` block always
  runs, so its write counts. One `saveAll` is one
  write. Nitpicker drops a `SpringMultiWriteWithoutTransaction` finding when the project's main sources
  (Java and Kotlin, tests aside) call the method and every call runs in a transaction. Calls are matched
  by method name on any receiver, in any file, so a same-named call elsewhere is a caller too and keeps
  the finding; the filter errs toward reporting. A call runs in a transaction when its method is
  `@Transactional` (Spring's, or `jakarta`/`javax` with `REQUIRED`, `REQUIRES_NEW` or `MANDATORY`), or the
  method has no annotation of its own and its class is; `NOT_SUPPORTED`, `NEVER` and `SUPPORTS` do not
  count, and a method-level annotation decides alone. A call inside a lambda, method reference or
  anonymous class does not count, unless the lambda is the callback of a `TransactionTemplate`,
  `TransactionOperations` or `TransactionalOperator` call on a variable declared with that type. A method
  with no caller in the project, or with one caller outside a transaction, stays reported, so a `@Service`
  entry point and a repository called from a controller are still found; a repository method that only
  transactional services call is not, because the service is the transaction boundary.
  `SpringCacheWriteInTransaction` reports, in a writing transaction (`@Transactional` without
  `readOnly = true` or a `NOT_SUPPORTED`, `NEVER` or `SUPPORTS` propagation, on the method or, for a
  public non-static method, on the class; a `TransactionTemplate` callback; a non-public helper that such a
  method calls), `put`, `putIfAbsent`, `evict`, `evictIfPresent`, `clear` and `invalidate` on a
  Spring `Cache`, and `@CachePut`, `@CacheEvict` without `beforeInvocation = true` or a `@Caching`
  with `put` or `evict` on such a method. Nitpicker drops it when the main sources configure a
  transaction-aware cache manager (`TransactionAwareCacheManagerProxy`,
  `TransactionAwareCacheDecorator`, `transactionAware()` on a builder or `setTransactionAware(true)`).
  `SpringLocalCacheWriteInTransaction` reports Caffeine and Guava `put`, `putAll`, `invalidate` and
  `invalidateAll`, writes through `asMap()`, a `get(key, loader)` whose loader writes, and a
  `put`, `putIfAbsent`, `computeIfAbsent`, `compute` or `merge` on a `Map` field whose value comes from
  a write in the same method (a generated id kept in memory). Code in an anonymous class (a
  `TransactionSynchronization`) or in a lambda passed to a method whose name says commit or
  completion runs later and is left alone.
- `SpringImmutableBeans` now includes `static` non-final fields. A private field the container injects
  (`@Value`, `@Autowired`, `@Inject`, `@Resource`) that no code of the class writes is not reported. Nor is a private field
  that only set-up code writes, when some of it runs after construction (`@PostConstruct`,
  `afterPropertiesSet`, a `@Bean(initMethod)` target, an injection method or a private helper only they call);
  a field only constructors write can be `final` and is still reported. A private field that a test source
  sets by name with `ReflectionTestUtils.setField`, `FieldUtils.writeField` or `Whitebox.setInternalState` is not
  reported when only set-up code writes it, since making it `final` would break that test; a field that main code
  also writes is still reported (engine only; the PMD path keeps the finding). The setters of a
  `@ConfigurationProperties` class count as set-up, since Spring binds them once at start-up; a call to one
  from another file is not seen (known difference). A `volatile` field is a visible concurrency choice and is
  not reported while every write outside a lock is a plain store; `++`, `+=`, a store computed from its own value
  or a check-then-set outside a lock still is. `SpringBeanCollectionState` needs
  both a plain collection and a write to it after startup. Writes the engine's context facts place at
  set-up are accepted: the constructor, an initializer block, an injection or `@Bean` method, a
  `@PostConstruct` method, `InitializingBean.afterPropertiesSet()`,
  `SmartInitializingSingleton.afterSingletonsInstantiated()`, a runner, an `ApplicationReadyEvent` listener, a
  method that a `@Bean(initMethod = ...)` in the same file names, a lambda such code runs before it returns
  (`forEach`, `computeIfAbsent`), or a private helper (also through `this::register`) that only those call;
  a lambda set-up code hands to an executor is not set-up; so are writes inside
  `synchronized` blocks or methods and in methods that take a `Lock`. Both rules leave a bean that
  is not shared alone: `@RequestScope`, `@SessionScope`, `@StepScope`, `@JobScope` or a `@Scope` that names
  anything but `singleton`, a project's own scope included. `@Scope` with only a `proxyMode`,
  `SCOPE_SINGLETON`, the `application` scope
  and `@ApplicationScope` still mean one shared bean, and `SpringImmutableBeans` still
  reports the `static` fields of any bean. The engine knows a constant means
  singleton only by the name `SCOPE_SINGLETON`, and counts any other constant as another scope. A write through a local
  variable or parameter that shadows the field's name is not a write to the field. The allowed form is a
  collection filled in the constructor and kept as `Map.copyOf`/`List.copyOf`, a
  `ConcurrentHashMap`, or a cache. `SpringHttpClientPerCall` accepts a client built in a field
  initializer or in code the context facts place at set-up (a constructor, a `@Bean` method, `@PostConstruct`,
  `afterPropertiesSet`, a start-up hook, a private helper that only those call), or returned from a `static`
  factory method; it also reports `new RestTemplateBuilder()` in
  any other method. `SpringHttpClientTimeouts` checks those places and reports
  `new RestTemplateBuilder()` whose chain has no `connectTimeout`, `readTimeout` (or their `set`
  forms), `requestFactory`, `requestFactorySettings` or `requestFactoryBuilder`, a Reactor Netty
  `HttpClient.create()` without `responseTimeout` in its chain or on its variable, a no-argument
  `ReactorClientHttpConnector`, `new RestTemplate()` without a later
  `setRequestFactory(...)`, `RestClient.create(...)`/`WebClient.create(...)` (except
  `RestClient.create(restTemplate)`, which keeps the template's factory), a `RestClient.builder()`
  or `WebClient.builder()` whose call chain has no `requestFactory` or `clientConnector`, and a
  `SimpleClientHttpRequestFactory` or `HttpComponentsClientHttpRequestFactory` whose variable never
  gets a timeout setter. The JDK `HttpClient` is left to `HttpWithoutTimeout`, which runs on every
  Java project.
- `SpringNoErrorLeak` fires for `getStackTrace()` and, for an `Exception`, `RuntimeException`,
  `Throwable`, `IllegalArgumentException`, `IllegalStateException`, `NullPointerException`,
  `IOException`, `UncheckedIOException`, `DataAccessException`, `TransactionException`,
  `PersistenceException` or `SQLException` parameter, for its (or its cause's) `getMessage()`,
  `getLocalizedMessage()` and `toString()`, `"" + ex`, `String.valueOf(ex)` and formatting it. A
  value that only reaches a logger call passes, also through a local variable
  (`String message = ex.getMessage(); log.error("{}", message, ex);`). Handlers for your own
  exception types are not judged: their message is meant for the client.
- `JpaEnumString` also reads `@ElementCollection` fields: the element type of a collection and
  the value type of a map need `@Enumerated(EnumType.STRING)`, an enum map key
  `@MapKeyEnumerated(EnumType.STRING)`. It skips static and transient fields, `@Transient`, `@Convert` and Hibernate type
  annotations, entities that put `@Id` on a getter, and enums that an `@Converter(autoApply =
  true)` class in the same file converts, directly or through a generic base class
  (`extends NameConverter<Shade>`). `JpaIdentityHashCode` reports the first read of a
  `@GeneratedValue` field (or its `getX()` getter) inside `hashCode`. Without a hand-written
  `hashCode`, Lombok counts too: `@Data` or `@Value` without `@EqualsAndHashCode`, and
  `@EqualsAndHashCode` over all fields (no arguments, or only `callSuper`), with `of` naming the
  id, or with `onlyExplicitlyIncluded = true` and `@EqualsAndHashCode.Include` on the id.
- `SpringTypedConfiguration` allows JVM properties (`java.`, `user.`, `os.`, `file.`, `line.`,
  `path.`, `javax.`, `jdk.`, `sun.`, `com.sun.`, `http.`, `https.`, `ftp.`, `socks...`) and the whole
  `System.getenv()` map, unless it is read by key (`System.getenv().get("X")`). It covers every
  class, plain helpers included, because a helper is the easy way around it; the allowed form there
  is to read the value once through `@ConfigurationProperties` and pass it in as a constructor or
  method argument. `pmd/ConfigurationReadOutsideCompositionRoot`, which covers the same reads without Spring,
  is dropped on a line this rule reports. `SpringValueSecretDefault` uses the secret words of the config files'
  `literal-secret` check (see [Literal secrets](spring-configuration-files.md)): the last key segment,
  split into words, ends in `password`, `passwd`, `passphrase`, `secret`, `token`, `credential(s)`
  or a named key (`api-key`, `apiKey`, `signing-key`, `access-key`, ...), or is a bare `key` under an
  owner word (`app.api.key`, `jwt.key`), so `routing-key`, `partitionKey` and `app.sort.key` are
  not secrets. Any non-empty
  default fires except a nested placeholder or SpEL (`${a:${B}}`, `#{...}`), so
  `${app.token:changeme}` fires and `${auth.token-ttl:3600}` does not. It also covers a non-empty
  `@DefaultValue` on a secret-named `@ConfigurationProperties` component and
  `environment.getProperty("app.client-secret", "changeme")`, and a literal initializer of a
  non-static field of a `@ConfigurationProperties` class whose prefix plus field name is
  secret-named (`@ConfigurationProperties("auth")` with `String secret = "dev-secret"`).
- `SpringNullOnlyConfigCheck` reports a configuration string tested only for `null`. A property set
  to an empty value (`shop.token.issuer-uri=`, or an empty environment variable) binds as `""`,
  which passes the test, so the feature turns on with nothing to use. The strings are: a non-static
  `String` field or record component of a `@ConfigurationProperties` class (and of the classes
  nested in it), read in that class by name, `this.name` or its getter (`getName()`, or `name()` on
  a record); a `String` field with `@Value`, or one that a constructor assigns from a `@Value`
  parameter; a `@Value` `String` parameter in its method; and a no-argument `String` getter chain on
  a field, parameter or local whose declared type is named `...Properties` (not
  `java.util.Properties`), such as `properties.getJwt().getIssuerUri()`, which needs the project's
  classes on the classpath to know the getter returns `String`; and `environment.getProperty(key)`
  on an `Environment` or `PropertyResolver` outside `@Component`, `@Service`, `@Repository`,
  `@Controller` and `@RestController` classes, where `SpringTypedConfiguration` reports the read
  itself. A parameter, local, lambda parameter, `catch` parameter or pattern variable of the same
  name is another value. The tests are `== null`, `!= null`, `Objects.isNull`/`nonNull`,
  `Optional.ofNullable(x).isPresent()`/`isEmpty()` and `environment.containsProperty(key)`, and the
  fallbacks `Objects.requireNonNullElse(x, fallback)` and
  `Optional.ofNullable(x).orElse(fallback)`/`orElseGet`, which keep an empty value too (a fallback
  of `""` or `null` passes). Not reported: a test joined by `&&`/`||` with a test of the value
  itself (`StringUtils.hasText(x)`, `hasLength`, `x.isEmpty()`, `x.isBlank()`,
  `x.trim().isEmpty()`, `"".equals(x)`, Apache `isNotBlank`, Guava `isNullOrEmpty`, or any method
  call on it, such as `x.startsWith("https")`), a null-safe conversion that gives `null` back
  (`x == null ? null : x.trim()`), and tests inside `equals`, `hashCode`, `toString` and
  `compareTo`. The allowed form is `StringUtils.hasText(x)` (or `hasLength`, or `isBlank` next to
  the null test). When an empty value is a real setting, add an exception for the rule. The
  TypeScript preset reports the same mistake on `process.env` as
  `nitpicker/no-undefined-only-env-check`, the Python preset on `os.environ` as
  `env-none-only-check`.
  `SpringNoPostConstructIo` reports the call in a `@PostConstruct` method, in
  `InitializingBean.afterPropertiesSet()`, in a method that a `@Bean(initMethod = ...)` in the same
  file names, and in a private helper that only those call, at any depth. A client factory called
  on its type (`WebClient.builder()`, `RestClient.create()`, `HttpClient.newBuilder()`,
  `HttpClient.newHttpClient()`) is not I/O. When PMD runs the rule instead of the engine, it sees
  only calls written right in a `@PostConstruct` or `afterPropertiesSet()` method.
  `SmartInitializingSingleton.afterSingletonsInstantiated()` runs once every singleton is ready, so
  I/O there is accepted. `SpringNoServiceLocator` skips an `ApplicationContextInitializer` or
  `EnvironmentPostProcessor`, which runs before the context exists and has no injection, and
  reports a class only when it looks a bean up (`getBean`, `getBeansOfType`, `getBeanProvider`,
  `containsBean` and the other lookup calls, also in a nested class) or keeps the context in a
  `static` field for other code to read; a class that holds the context only to publish events or
  read the environment passes. Enumerating beans at set-up or start-up (`getBeansOfType`,
  `getBeanNamesForType`, `getBeansWithAnnotation`, `getBeanNamesForAnnotation`, or
  `getBeanProvider(...).orderedStream()` in a constructor, `@PostConstruct`, an `ApplicationRunner`
  or `CommandLineRunner`, `afterSingletonsInstantiated()` or a start-up `@EventListener`) is a
  registry being built, not a lookup, and passes too.

**Limits.** `JpaVersion` checks each `@Entity` or `@MappedSuperclass` that declares the `@Id`,
and each entity without a superclass, so the `@Version` field belongs next to the `@Id`. A finding
is dropped when a superclass found in the project's sources declares `@Version`; a superclass from
a library counts as having none. An entity mapped to a database system schema (`@Table(schema = ...)` of
`mysql`, `information_schema`, `performance_schema`, `sys` or `pg_catalog`) is not reported, since the
application only reads it. The inverse side of a `@OneToOne` (`mappedBy`) stays
reported by `JpaLazyFetching` even when it already says `fetch = FetchType.LAZY`, since `LAZY` there needs
bytecode enhancement; the finding names the fixes that work without it.
A `JpaLazyFetching` finding on a back-reference is dropped when every visible read of the entity
filters on it: the to-one `E.f` points at `T`, `T` holds the only other association to `E`
(`@OneToMany(mappedBy = "f")`, not eager), and every derived finder and JPQL query of `E` filters on
`f` for one value (`=`, not `in`). A `findAll` or `findBy(...)` in a file that names the repository
or on a field or accessor declared with its type, a repository of `E` used only as a type, a custom
or specification supertype, a query without a readable filter, a native query naming the table,
`E.class` outside `find` and `getReference`, a QueryDSL type, a relation mapped on a getter, a renamed
`@Entity`, inheritance or a Kotlin file naming `E` keeps it. Kotlin findings are not dropped this way.
This is nitpicker's own rule, so no other tool differs.
`AbstractClassWithoutAbstractMethod` skips `@MappedSuperclass`
classes, which are abstract to stop instantiation. The JPA and Spring rules match each `jakarta.*` type and its `javax.*` twin, so Spring Boot 2
code gets them too. `SpringDataDerivedQuery` leaves redeclared CRUD methods alone (`findById`, `findAll`, `save`,
`deleteById` and the rest of `ListCrudRepository`, `ListPagingAndSortingRepository`,
`JpaRepository` and `QueryByExampleExecutor`), since Spring implements those without parsing the
name, and accepts the `@Query` of the JDBC, R2DBC, MongoDB, Neo4j, Cassandra, Couchbase and
Elasticsearch modules; the other Spring Data rules know only the JPA annotations. Proxy annotations
on interface methods are accepted, because Spring reads them for both proxy kinds.
`SpringProxySelfCall` matches by name and argument count (a varargs method takes its fixed
arguments or more). Between overloads of one count, a literal, a primitive or a `String` argument picks
the one whose parameter types it is exactly, else the most specific one it reaches by widening (`a(int)` before
`a(long)` for a `short`, `a(Object)` before `a(long)` for an `Integer`, a fixed one before a varargs one), or rules out a primitive, boxed or `String` parameter it
cannot go to; any other argument type leaves every overload in. It skips a call from a method that already runs in a
transaction (`@Transactional` on the method, or on the class for a method that is not private; not one with
`SUPPORTS`, `NOT_SUPPORTED` or `NEVER` propagation) to a `@Transactional` method that would only join it:
`REQUIRED`, `SUPPORTS` or `MANDATORY` propagation, `readOnly` and `label` in any value, and any
`rollbackFor`, `noRollbackFor`, `timeout`, `isolation` or transaction manager only when the caller declares the
same one. It keeps reporting `REQUIRES_NEW`, `NESTED`, `NOT_SUPPORTED` and `NEVER`, a differing attribute, a
callee that also carries `@Async`, a cache annotation or another proxy annotation, and every call from a method
outside a transaction. It matches a `this::name` reference by name.

The two proxy rules share one list of annotations, the same in the Kotlin preset:

| Rule (prints as)                  | Flags                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Allowed form                                                            |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `pmd/SpringProxySelfCall`         | A call from a class to its own method (`name(...)`, `this.name(...)` or `this::name`) that carries an annotation only a Spring proxy applies: Spring's `@Transactional` (except a call from a transactional method to one that would only join its transaction), `@Async`, the cache annotations, `@Retryable` (Spring Retry and Spring Framework 7), Spring Retry's `@CircuitBreaker`, `@ConcurrencyLimit`, `@PreAuthorize`, `@PostAuthorize`, `@PreFilter`, `@PostFilter` and `@Secured`; JSR-250 `@RolesAllowed` and `@DenyAll`; Resilience4j `@Retry`, `@CircuitBreaker`, `@RateLimiter`, `@Bulkhead` and `@TimeLimiter`; Micrometer `@Timed`, `@Counted` and `@Observed`; in a `@Validated` class, a Bean Validation or Hibernate Validator constraint or `@Valid` on a parameter, a type argument of one, or the method, of a method that is neither private nor static (a getter's own constraints count as a property's, not the method's); an annotation of the project meta-annotated with one of the Spring or JSR-250 ones, or with `@Constraint`; an annotation an `@Aspect` of the project names in `@annotation(...)`. | Move the annotated method to another bean and call it there.            |
| `pmd/SpringProxyMethodVisibility` | A method with one of the annotations of `SpringProxySelfCall` that is not public, or is `final` or `static`, and one of them on a `final` class. Interface methods are left out.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | Make the method public, non-final and non-static, in a non-final class. |

`@PermitAll` is left out: it checks nothing, so a call that skips it behaves the same. Micrometer's
annotations do nothing without their aspect bean (`TimedAspect`, `CountedAspect`, `ObservedAspect`),
and on a call that skips the proxy they do nothing either way. A project annotation counts through
other annotations of the project too, up to eight levels. Resilience4j and Micrometer find their
annotations by AspectJ pointcuts, which do not follow meta-annotations, so an annotation of the
project that only carries one of theirs does nothing anywhere and is not counted. The project's
annotations come from a scan of its Java sources, which hands them to the two PMD rules as rule
properties, on Gradle and Maven builds alike. An `@Aspect` names them as a type or through a bound
advice parameter, in an advice or a `@Pointcut`. A project that weaves its aspects with AspectJ at
compile or load time, instead of Spring's proxies, does run them on a self-call, and lifts the rule
with an exception.

`SpringDataNoSaveInLoop` covers
`for`, `while` and `do` loops and `forEach`, `map` and `peek` callbacks on a stream, an `Iterable`
or a `Map`, lambdas and method references (`forEach(repository::save)`) alike; `Optional.map` and
`ifPresent` run at most once and are not loops. It and `SpringDataNoFlush` skip a loop or an
iterating lambda that also calls `EntityManager.clear()`, the JPA batch idiom; for
`SpringDataNoFlush` that is the nearest loop or `forEach`, `map`, `peek` or `flatMap` lambda on a
stream, `Iterable`, `Map` or `Iterator` around the `flush()` (an `Optional.map` lambda is not a loop).
`SpringDataNoFlush` also accepts a flush that makes a write visible at once: the only statement of a
method named for it (`saveAndFlush`, `saveNow` around `saveAndFlush`, `saveAllNow`, `flushNow`), and a
flush that a later statement of its block follows with a native or JDBC query.
`SpringDataModifyingQuery` leaves a derived `deleteBy`/`removeBy` method without `@Query` alone,
since Spring Data loads and removes its entities one by one.
`SpringNoSwallowedTransactionException` reports catching `Exception`, `RuntimeException`,
`Throwable`, `DataAccessException`, `TransactionException` or `PersistenceException`, not narrower
exceptions such as `NumberFormatException`. `SpringQueryConcatenation` does not follow SQL that
comes from a helper method, a parameter or a field. `SpringDataSaveInLoopHelper` follows one helper
level (matched by name and argument count, varargs-aware), and `SpringNoPostConstructIo` follows private helpers only within one file.
`JpaEnumString` sees an `autoApply` converter only in the same file; an enum converted by a
converter in another file needs an exception. A converter that extends a base class of the same file
converts the type argument the base passes on to `AttributeConverter` (`LabelConverter<K, E>` with
`AttributeConverter<E, String>` converts the second argument; a non-generic base converts its own
argument); a base in another file exempts every type argument of the subclass. `SpringPermitAllAnyRequest` does not resolve a
pattern held in a variable (`var all = "/**"`) or an `access(...)` that allows everyone.
`SpringCsrfDisabled` and `SpringPermitAllAnyRequest` match a chain by the name of its starting
variable within one method. Layering, entities in controller signatures and test placement need a
cross-class view, which PMD does not have; they are nitpicker's own ArchUnit rules, described next.

**Tests.** `spring/e2e/java-spring-rules.e2e.test.mts` (gated like the other Java e2e tests and part of
`npm run test:java`) runs PMD through the init script on `adapters/fixtures/spring-project`, whose
sources mark every expected violation with a `// violation: <rule>` comment, and asserts the
reported set equals the marked set. The fixture also holds the legitimate forms each rule must
accept. It also runs Error Prone on the fixture and asserts its
`PrivateConstructorForUtilityClass` and `MissingOverride` findings: `MissingOverride` in
`ProductRepository` and the one plain utility class, and no `PrivateConstructorForUtilityClass` on the application or configuration classes. The other
Error Prone checks fire on the deliberate violations the Spring rule examples hold.

# Reactor rules

A project whose main compile classpath has `reactor-core` gets nitpicker's Reactor ruleset,
[`languages/java/gradle/reactor-ruleset.xml`](../../languages/java/gradle/reactor-ruleset.xml), in the
main-only PMD wrapper (`pmd-main.xml`), on Gradle (the init script) and Maven
(`maven/maven-build.mts` detects `reactor-core` next to the Spring facts and passes it to `maven/maven-lint.mts`) alike; a project without Reactor does not run it. The rules match `Mono`
and `Flux` by PMD type resolution on the auxiliary classpath. A finding prints as `pmd/<rule>`, which is
also the `rule` of a config exception, and the shared exception sentence is added by the gate.

| Rule                                 | Flags                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Allowed form                                                                                                                                                                                                               |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ReactorBlockingInOperator`          | A blocking call inside a lambda passed to `map`, `flatMap`, `flatMapMany`, `flatMapIterable`, `flatMapSequential`, `concatMap`, `switchMap`, `filter`, `handle`, `doOnNext`, `doOnSuccess`, `doOnError`, `doOnEach`, `doOnComplete`, `doOnTerminate`, `doAfterTerminate`, `doFinally`, `onErrorResume`, `onErrorReturn`, `onErrorMap`, `zipWith`, `reduce`, `scan` or `subscribe` of a `Mono` or `Flux`. The blocking calls are `Thread.sleep`, any `java.nio.file.Files` method, `java.io.File` checks and changes (`exists`, `isFile`, `length`, `listFiles`, `delete`, `mkdirs`, ...), opening a `FileInputStream`, `FileOutputStream`, `FileReader`, `FileWriter` or `RandomAccessFile` and reading or writing through one, `DriverManager.getConnection`, `InetAddress.getByName`, JDBC `Connection`, `Statement`, `ResultSet` and `DataSource` calls, `Future.get()` and `join()`, `Thread.join()`, `CountDownLatch.await()`, `BlockingQueue.take()`/`put()`, `Semaphore.acquire`, `Lock.lock`, `Process.waitFor`, `HttpClient.send`, `URL.openStream`, `URLConnection`/`HttpURLConnection` connects and streams, `Socket` connects and streams, `ServerSocket.accept`, OkHttp `Call.execute`, a `RestClient` request (`get()`, `post()`, ...), any `RestTemplate`, `RestOperations`, `JdbcTemplate`, `JdbcOperations`, `NamedParameterJdbcTemplate`, `JdbcClient` or `EntityManager` call, a Spring Data repository call (`Repository` and `QueryByExampleExecutor` subtypes) that does not return a `Mono` or `Flux`, and `block()`, `blockFirst()`, `blockLast()` or `blockOptional()` on a `Mono` or `Flux`. In-memory streams (`ByteArrayInputStream`, `StringReader`, a `BufferedReader` over one) do not block and are not reported. The list is the Kotlin preset's blocking catalog; a test (`reactor-ruleset.test.mts`) keeps the two in step. | Move the work to a bounded pool: `Mono.fromCallable(() -> blocking()).subscribeOn(Schedulers.boundedElastic())` inside `flatMap`, `publishOn(Schedulers.boundedElastic())` earlier in the chain, or a non-blocking client. |
| `ReactorBlockInReactiveMethod`       | `block()`, `blockFirst()`, `blockLast()` or `blockOptional()` on a `Mono` or `Flux` directly in the body of a method that returns a `Mono`, `Flux` or `Publisher` (not in a lambda or an inner class).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Return the inner publisher through `flatMap` or `zipWith`.                                                                                                                                                                 |
| `ReactorBlockWithoutTimeout`         | `block()`, `blockOptional()`, `blockFirst()` or `blockLast()` with no arguments on a `Mono` or `Flux`, anywhere in main sources: a publisher that never completes (a stuck connection, a lost signal) hangs the calling thread for good. A call that `ReactorBlockInReactiveMethod` or `ReactorBlockingInOperator` already reports (directly in a method that returns a `Mono`, `Flux` or `Publisher`, or in a lambda passed to an operator of a `Mono` or `Flux`) is left to that rule; a call in the lambda of `Mono.fromCallable` or `Mono.fromSupplier` is reported. Not flagged: a wait whose chain has `timeout(Duration)`, in place, in a local variable or in a helper of the class that sets it on every return, unless a later step starts more work (`flatMap`, `then(other)`, `zipWith`, `delayElement`, `repeat()`). On a `Flux`, `timeout` limits the wait for each item.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | `block(Duration.ofSeconds(30))` (`blockOptional(Duration)`, `blockFirst(Duration)`, `blockLast(Duration)`), or keep the code reactive and let the caller subscribe.                                                        |
| `ReactorCleanupSkippedOnCancel`      | A callback of `doOnTerminate` or `doAfterTerminate`, or of a `doOnComplete` and a `doOnError` that release the same target, on a `Mono` or `Flux` that calls a release method (`close`, `release`, `discard`, `dispose`, `releaseQuietly`; also as a method reference such as `decoder::discard`, or `DataBufferUtils.release(buffer)`), when the chain has no `doOnCancel`, `doFinally`, `using` or `usingWhen`, and the chain is not itself an argument of `Mono.using`/`Flux.using`/`usingWhen` and does not start from `Mono.just`/`Flux.just`/`empty` of a constant (nothing to cancel). These callbacks run on complete and error but not on cancel (a client disconnects, `take(n)`, a timeout), so the buffer, decoder or stream is never released. A callback that only logs or counts is not reported.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | Use `doFinally(signal -> decoder.discard())`, `Mono.using`/`Flux.usingWhen`, or add a `doOnCancel` next to the cleanup.                                                                                                    |
| `ReactorResourceNotReleasedOnCancel` | A local of an `AutoCloseable` or Reactor `Disposable` type created by a call or `new` directly in the lambda of `Flux.create`, `Flux.push` or `Mono.create` that is never passed to `sink.onDispose` or `sink.onCancel`, closed or disposed in the lambda (also in a `finally`), or handed to anything else (stored, passed as an argument, returned); a resource of a `try`-with-resources is not reported. Cancelling the subscription then leaves the stream open.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Register the release right after opening: `sink.onDispose(stream::close)` or `sink.onCancel(stream::close)`.                                                                                                               |
| `ReactiveSubscribeAndReturn`         | A method that returns a `Mono`, `Flux` or `Publisher` and, in its own body (not in a lambda or inner class), calls `subscribe(...)` on a `Mono` or `Flux` variable or parameter that it also returns (directly or as the start of a returned chain). The caller subscribes a second time, so the upstream work runs twice. A local built with `cache()`, `share()`, `replay()` or `autoConnect()` is not reported, nor is a subscribe on a derived chain (`input.map(...).subscribe(...)`) or in a method that does not return the publisher.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Return the publisher and let the caller subscribe, wrap the assembly in `Flux.defer(() -> ...)`, or share it on purpose with `cache()`, `share()` or `publish().autoConnect(2)`.                                           |
| `ReactiveEagerFallback`              | A call to `filter(...)` on a `WebFilterChain` or Spring Cloud Gateway `GatewayFilterChain` in the argument of `switchIfEmpty` of a `Mono` or `Flux` (`generate(exchange).switchIfEmpty(chain.filter(exchange).then(Mono.empty()))`): the rest of the chain is built, and its side effects run, while the pipeline is assembled, even when the source is not empty. A `filter` inside `Mono.defer(() -> ...)` or any lambda passes. The general eager-fallback form (any non-factory call as the fallback) and retry on a source that did its setup outside `defer` are not reported.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Use `Mono.defer(() -> chain.filter(exchange).then(Mono.empty()))` as the fallback.                                                                                                                                         |

Precision notes:

- An operator is exempt when the chain offloads it. `publishOn` moves only what comes after it, so only a
  `publishOn` upstream of the operator counts, and the nearest one decides:
  `publishOn(Schedulers.boundedElastic()).publishOn(Schedulers.parallel()).map(...)` runs the operator on
  `parallel` and is reported, and `map(...).publishOn(Schedulers.boundedElastic())` is reported. Without an
  upstream `publishOn`, a `subscribeOn` anywhere in the chain (upstream, or applied to the chain the
  operator belongs to) offloads it. `Schedulers.parallel()`, `single()` and `immediate()` never make
  blocking safe; any other scheduler (`boundedElastic()`, a scheduler field) counts as offloading.
- A chain that starts at a local `Mono` or `Flux` variable is followed into the variable's initializer
  (`Mono<Path> offloaded = paths().subscribeOn(Schedulers.boundedElastic()); offloaded.map(...)` passes,
  `Mono<Path> local = paths(); local.map(...)` is reported). A chain that starts at a parameter or a field
  of type `Mono` or `Flux`, or at a local whose initializer starts at one, is not reported: whether the
  caller already moved it to another scheduler is not known in the method.
- Only the operator's own lambda is searched, and only calls whose nearest enclosing lambda is that
  one, with one exception: a blocking call in the callable of `Mono.fromCallable`, `fromSupplier` or
  `fromRunnable` that sits directly in the operator's lambda runs on the same thread as the operator,
  so it is reported unless that `Mono` has a `subscribeOn` (or `publishOn`) in the lambda
  (`flatMap(path -> Mono.fromCallable(() -> Files.exists(path)))` is reported,
  `flatMap(path -> Mono.fromCallable(() -> Files.exists(path)).subscribeOn(Schedulers.boundedElastic()))`
  passes). A `fromCallable` that a method returns or stores is not reported, because the subscriber
  decides its thread; nor is a call in any other nested lambda (a `Supplier`) or in an inner class. A
  `block()` inside such a nested lambda (`Mono.fromSupplier(() -> other.block())` returned from a method)
  is therefore not reported either.
- Only the calls listed above are recognized, by resolved type; a call on an unresolved type is never
  reported. Main sources only: tests are not checked.
- Reactor's own runtime guard (`IllegalStateException` for `block()` on a non-blocking thread) and the
  BlockHound agent complement the static rules; they are not part of the gate.
- Kotlin: a Kotlin project gets the coroutine rules of the [Kotlin preset](../kotlin-preset/review-rules.md);
  PMD reads Java sources only, so these two rules do not run on Kotlin files.
