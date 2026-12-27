# Java and Kotlin: nitpicker rules

The rules nitpicker adds on top of the JVM tools: ArchUnit architecture rules, Spring configuration findings, the formatter check and the suppression scan, in Java and Kotlin projects. This page lists 115 rules. [All pages](README.md).

The guide for these rules: [docs/java-preset.md](../java-preset.md).

In the Java preset, an entry of `exceptions` names a finding as it prints, `<tool>/<rule>` with one of the tools `pmd`, `spotbugs`, `errorprone`, `archunit`, `effects`, `google-java-format`, `palantir-java-format`, `jacoco`, `checkstyle`, `crap`, `duplicates`, `pit`, `structure`, `coupling`, `javac`, `forbiddenapis`, `dependencies`, `spring` and `test-runtime`, or one of these rules: `function-lines-limit`, `function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`, `function-complexity-limit`, `crap-score-limit`, `crap-coverage-unknown`, `changed-branch-coverage`, `mutant-survived`, `mutant-nocoverage`, `duplicate-clone`, `stability-direction`, `package-cycle`, `no-production-runtime`, `file-lines-limit`, `line-length-limit`, `folder-files-limit`, `slow-test`, `committed-env-file`, `committed-private-key`, `committed-binary`, `large-file`, `committed-build-output`, `committed-minified-bundle`, `migration-order`, `migration-hardcoded-name`, `migration-changed`, `migration-not-null`, `test-asserts-a-mock`, `start-schema-push`, `foreign-key-index`, `field-limit-mismatch`, `musl-default-allocator`, `lint-check-suppressed-everywhere`, `pmd-xpath-rule-mistake`, `only-end-to-end-covered`, `new-member-hits-default`, `co-change`, `duplicate-definition`, `exported-name-collision`, `sibling-copy-edit`, `near-duplicate`, `decided-condition`, `duplicate-branch`, `result-slip`, `integer-slip`, `shorter-condition`, `shared-used-by-one-feature`, `feature-internal-import`, `shared-imports-feature`, `feature-cycle`, `foreign-feature-persistence`, `test-only-export`, `doc-comment-content`, `test-console-output`, `mutable-state-escape`, `context-threading`, `caller-protocol`, `protocol-contract`, `forwarding-chain`, `disjoint-consumer-groups`, `data-clump`, `repeated-policy-decision`, `foreign-state-decision`, `shallow-module`, `refused-member`, `pass-through-module`, `repeated-format`, `restated-list`, `second-library`, `repeated-condition`, `conflicting-default`, `library-copy`, `repeated-conversion`, `repeated-block`, `unread-setting`, `folder-depth-limit`, `class-methods-limit`, `class-fields-limit` and `inheritance-depth-limit`. The Kotlin preset takes the same `<tool>/<rule>` form for the Java sources of a mixed module.

Unless an entry says otherwise:

- **Presets:** Java and Kotlin
- **Analyzers:** `java` (Java); `kotlin` (Kotlin)
- **Builds:** Gradle and Maven
- **Fix:** None: fix it by hand.

<a id="archunit-rule"></a>

### `archunit/<rule>`

A rule of the project's own ArchUnit tests.

- **Labels:** maintainability
- **Printed as:** `archunit/<rule>`
- **For example:** `archunit/noCyclesBetweenFeatures`
- **Why it is on:** The project writes ArchUnit rules as tests named `*ArchTest` or `*ArchitectureTest`; nitpicker runs them and reports each violated rule by the name of its test field or method.
- **Allowed form:** Fix the code the rule's message names.
- **Exception:** If this is intended, add `{"rule":"archunit/<rule>","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/slice-4-archunit.md)

<a id="archunit-contract-infrastructure-type"></a>

### `archunit/contract-infrastructure-type`

A public method of a `@Service`, a controller, or a public class directly in a feature package takes or returns a persistence handle (JPA `EntityManager`, `EntityManagerFactory`, `EntityTransaction`, `Query`; Hibernate `Session`, `StatelessSession`, `SessionFactory`; JDBC `Connection`, `Statement`, `ResultSet`, `DataSource`; `JdbcTemplate` and the other Spring JDBC, R2DBC and Mongo operations; R2DBC and MongoDB driver types; jOOQ `DSLContext`) or a web request or response object (servlet request, response, session and `Part`; `ServerWebExchange`; `ServerHttpRequest`/`ServerHttpResponse`; `WebRequest`; `MultipartFile`; WebFlux `ServerRequest`/`ServerResponse`; `HttpEntity` and `ResponseEntity`; JAX-RS `Response` and `ContainerRequestContext`; Micronaut `HttpRequest`/`HttpResponse`; Vert.x `RoutingContext`).

- **Labels:** maintainability, spring
- **Scope:** A project with Spring, or with feature folders, in its main sources.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Take a repository or a port interface and return a record (DTO) or a domain type from \<Class>.\<method>: \<PersistenceHandle> is a persistence handle, so every caller of this service depends on the database session. Keep \<PersistenceHandle> inside the repository or adapter that owns the transaction.
- **Exception:** If this is intended, add `{"rule":"archunit/contract-infrastructure-type","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-ddd-aggregate-reference"></a>

### `archunit/ddd-aggregate-reference`

A root or entity of one aggregate holds the root of another (`Customer customer` in `Order`); hold its identifier (`CustomerId`) or an `Association<Customer, CustomerId>`.

- **Labels:** maintainability
- **Scope:** A module with jMolecules (`org.jmolecules:jmolecules-ddd`) on its main compile classpath, with or without Spring.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Refer to \<OtherRoot> by its identifier or an Association\<\<OtherRoot>, ID> in \<Class>: \<OtherRoot> is the root of another aggregate, and holding it lets one aggregate change another outside its consistency boundary.
- **Exception:** If this is intended, add `{"rule":"archunit/ddd-aggregate-reference","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-ddd-foreign-entity"></a>

### `archunit/ddd-foreign-entity`

A root or entity holds an entity that belongs to another aggregate (`List<CartLine>` in `Order` when `CartLine implements Entity<Cart, ...>`), or an `@Entity` that two roots reach (each root is reported, naming the other).

- **Labels:** maintainability, persistence
- **Scope:** A module with jMolecules (`org.jmolecules:jmolecules-ddd`) on its main compile classpath, with or without Spring.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Refer to \<Aggregate> by its identifier in \<Class> instead of holding \<Entity>: \<Entity> belongs to the aggregate \<Aggregate>, and an entity belongs to exactly one aggregate.
- **Exception:** If this is intended, add `{"rule":"archunit/ddd-foreign-entity","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-ddd-value-object-reference"></a>

### `archunit/ddd-value-object-reference`

A value object holds an aggregate root or an entity; hold its identifier.

- **Labels:** maintainability
- **Scope:** A module with jMolecules (`org.jmolecules:jmolecules-ddd`) on its main compile classpath, with or without Spring.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Hold the identifier of \<Entity> in \<Class>, not the object: a value object is compared by its values, and \<Entity> is an entity with an identity and lifecycle of its own.
- **Exception:** If this is intended, add `{"rule":"archunit/ddd-value-object-reference","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-controller-controller"></a>

### `archunit/spring-controller-controller`

A controller holds or creates another controller: a field, constructor or method parameter of that type, also inside a generic, or `new OtherController()`. Naming another controller's class in a link (`methodOn(OrderController.class)`, a `Class<OrderController>`) is fine.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Move what \<Class> needs from \<OtherController> into a service both controllers call: a controller handles its own requests and does not hold another controller.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-controller-controller","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-controller-entity"></a>

### `archunit/spring-controller-entity`

A request-mapping or `@ModelAttribute` method of a controller takes or returns an `@Entity` type, also inside a generic such as `List<Customer>`; methods declared on implemented interfaces (the OpenAPI-generator layout) and inherited from base controllers count.

- **Labels:** maintainability, spring, persistence
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Take and return a record (DTO) in \<Class>.\<method> and map it in the service: the entity \<Entity> stays out of controller signatures.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-controller-entity","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-controller-repository"></a>

### `archunit/spring-controller-repository`

A `@Controller` or `@RestController` depends on a repository (`@Repository`, or a type extending Spring Data's `Repository`) or on data access directly (`JdbcTemplate`, `NamedParameterJdbcTemplate`, `JdbcClient`, `SimpleJdbcInsert`, R2DBC `DatabaseClient`, `JdbcAggregateTemplate`, `R2dbcEntityTemplate`, `MongoTemplate`, `EntityManager`, `EntityManagerFactory`, Hibernate `Session`, `DataSource`, or their interfaces), in a field, parameter, return type or call.

- **Labels:** maintainability, spring, persistence
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Have \<Class> call a service that uses \<Repository>: controllers call services only, not repositories or data access.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-controller-repository","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-feature-boundary"></a>

### `archunit/spring-feature-boundary`

A class uses a class from a sub-package of another root package (`orders.internal.X` from `billing`); the classes directly in the other package are fine; not reported: a top-level `config` or `configuration` wiring class (and its nested and anonymous classes) in a package named `config` or `configuration`, and a target that resolves to a generated source path (see [Generated sources](../java-preset/generated-sources.md)); a generated target needs a resolved path, since no marker-header check runs on it.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Have \<Class> use only the classes directly in \<root>.\<feature>, or move what both need to \<root>.shared: \<OtherClass> is internal to that feature (\<root>.\<feature>.\<package>).
- **Exception:** If this is intended, add `{"rule":"archunit/spring-feature-boundary","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-layout"></a>

### `archunit/spring-layout`

A class sits directly in the root package (only `@SpringBootApplication`, `@Configuration` and `@ConfigurationProperties` classes and a `SpringBootServletInitializer` subclass may), or in a root sub-package named by layer: `controller(s)`, `service(s)`, `repository`/`repositories`, `entity`/`entities`, `model(s)`, `dto(s)`, `dao(s)`, `util(s)`, `common`, `web`, `api`, `rest`, `resource(s)`, `persistence`, `domain`, `mapper(s)`, `exception(s)`, `adapter(s)`, `application`, `infrastructure`, `infra`, `port(s)`, `usecase(s)`, `helper(s)`, `db`, `database`.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Put \<Class> in the feature package it belongs to, \<root>.\<feature>, which holds that feature's controller, service and repository together (pure utilities go to \<root>.shared); "\<layer>" is a layer package.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-layout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-no-dirties-context"></a>

### `archunit/spring-no-dirties-context`

A test class or method has `@DirtiesContext`, unless the class owns its context (below).

- **Labels:** tests, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Reset state in \<Name>Test itself, or test the class without a Spring context: @DirtiesContext rebuilds the context and slows the suite.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-no-dirties-context","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-repository-service"></a>

### `archunit/spring-repository-service`

A repository holds or calls a `@Service`: a field, parameter, a class it constructs, or an instance method call or method reference (`LookupService::name`). A static helper call or a service type only in a return type is not reported. A repository depending on a controller or the web layer is `spring-service-web`.

- **Labels:** maintainability, spring, persistence
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Have the service call \<Class> and pass it what it needs from \<Service>: a repository only reads and writes data and depends on no service.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-repository-service","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-request-state"></a>

### `archunit/spring-request-state`

Request data reaches a field of a singleton bean or a static field outside set-up: assigned, written into an array element, or passed to a collection, map, `Map.Entry` or `AtomicReference` mutator (`add`, `put`, `computeIfAbsent`, `set`, ...).

- **Labels:** bug, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Pass the request data from \<request source> on through parameters and return values instead of passing it to \<Class>.\<field> with \<mutator>(): \<Class> is a singleton that every request shares, so request data kept there leaks between users and races between threads. Per-request data belongs in a @RequestScope bean, and a cache needs a size and an expiry (Spring Cache, Caffeine).
- **Exception:** If this is intended, add `{"rule":"archunit/spring-request-state","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-scope-capture"></a>

### `archunit/spring-scope-capture`

A singleton bean (a `@Component` class or a `@Bean` method without `@Scope`, or with `singleton` or `application` scope) takes a request-, session-, `websocket`-, Spring Batch `step`- or `job`-scoped bean without a scoped proxy: in a constructor or `@Bean` method parameter, an `@Autowired`, `@Inject` or `@Resource` field or method, also as `Optional<T>`, an array or a collection or map of them.

- **Labels:** bug, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Inject ObjectProvider\<\<ScopedBean>> into \<Class> and call getObject() per use, or give \<ScopedBean> a scoped proxy (proxyMode = ScopedProxyMode.TARGET_CLASS): a singleton gets one \<ScopedBean> when it is created, which fails outside a \<scope> and otherwise keeps the first \<scope>'s bean.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-scope-capture","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-service-web"></a>

### `archunit/spring-service-web`

A `@Service` or repository depends on the web layer: a controller or `@ControllerAdvice`, `ResponseEntity` in its own field, method or constructor signatures (not in the methods that send with an outbound client, `WebClient`, `RestClient`, `RestTemplate` or an HTTP interface adapter, and handle its entity), or the `jakarta.servlet`, `javax.servlet`, `org.springframework.web.bind`, `org.springframework.web.servlet`, `org.springframework.web.multipart`, `org.springframework.web.context.request` (`RequestContextHolder`, `WebRequest`), `org.springframework.web.server` (`ServerWebExchange`, `ResponseStatusException`), `org.springframework.web.reactive` (except the outbound client package `org.springframework.web.reactive.function.client`) or `org.springframework.http.server` packages, so servlet and WebFlux apps are held to the same rule.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Keep \<Class> free of web types: take and return plain values, throw a domain exception for errors, and map them to and from \<WebType> in the controller or a @ControllerAdvice.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-service-web","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-shared-pure"></a>

### `archunit/spring-shared-pure`

A `shared` class is a Spring bean (`@Component` and its stereotypes, `@Configuration`) or an `@Entity`, or depends on a class in any other root package.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Move \<Class> into the package that uses it, or drop its use of \<OtherClass>: \<root>.shared holds pure utilities and depends on no feature package such as \<root>.\<feature>.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-shared-pure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-test-placement"></a>

### `archunit/spring-test-placement`

Such a test is in the unit test source set (`test` on Gradle, the one test source directory on Maven) and is not an integration test by the shared rule of the [slow-test check](../java-preset/slow-tests.md): a class named `*IT`, `*ITCase`, `*IntegrationTest(s)`, `*IntegrationSpec` or `*ISpec`, or a package with an `integration`, `it` or `e2e` segment. The message offers the forms that keep the package (an `*IT` name, an integration test source set), so a slice test of a package-private controller still compiles; plain unit tests live anywhere. A nested class that is not `@Nested` and has no tests of its own, inherited or in a `@Nested` class of its own is a fixture and is not reported, which ArchUnit would do.

- **Labels:** tests, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Run \<Name>Test as an integration test. Move it to an integration test source set or rename it \<Name>IT for Maven Failsafe. Both options preserve package-private access. A package named integration, it or e2e also counts.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-test-placement","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-typed-request-field"></a>

### `archunit/spring-typed-request-field`

A project type that a controller binds from the request (a `@RequestBody`, `@RequestPart`, `@ModelAttribute` or `HttpEntity` parameter, or the payload of a `@MessageMapping` or `@SubscribeMapping` method) has a field typed `Object`, `JsonNode` (or a subtype such as `ObjectNode`), a `Map` whose values are `Object` or `?`, a raw `Map` or collection, a project class extending `HashMap<String, Object>`, or a collection, array, `Optional` or map of those, or a `@JsonAnySetter` method or field, also in a nested type.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Type \<Type>.\<field> with a record or an enum and validate it: \<Controller>.\<method> binds it from the request, and an Object, JsonNode or Map\<String, Object> field, or a collection of those, skips validation and lets a client send any shape. A Map with typed values, such as Map\<String, String>, is fine.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-typed-request-field","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="archunit-spring-unmapped-exception"></a>

### `archunit/spring-unmapped-exception`

A handler method of a controller (a `@RequestMapping` or composed mapping on the method, its superclass or interface) can throw a project exception class that no `@ExceptionHandler` maps, that carries no `@ResponseStatus` (on it or a superclass) and that is no `ResponseStatusException` or `ErrorResponse`; one finding per handler and exception class.

- **Labels:** reliability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** One of nitpicker's own architecture rules, run with ArchUnit over the compiled classes: it keeps the package-by-feature layout, the layering and the aggregate boundaries that the TypeScript preset keeps with its import rules.
- **Allowed form:** Map \<Exception> to a status: \<Class>.\<method> can throw it (through \<Service>.\<method>), and no @ExceptionHandler, @ResponseStatus or ResponseStatusException maps it, so the client gets a 500. Add an @ExceptionHandler for it (or a base class) in a @RestControllerAdvice, or annotate it with @ResponseStatus. An exception fits a class that only signals a server fault.
- **Exception:** If this is intended, add `{"rule":"archunit/spring-unmapped-exception","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-architecture-rules.md)

<a id="coupling-duplicate-class"></a>

### `coupling/duplicate-class`

A class that two modules on the same runtime class path both declare.

- **Labels:** bug
- **Why it is on:** The JVM loads the first copy and ignores the other without a message. Which one runs depends on the class path order, and a fix in the other copy has no effect.
- **Allowed form:** Keep one copy and let the other module depend on it.
- **Exception:** If this is intended, add `{"rule":"coupling/duplicate-class","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/review-rules.md)

<a id="coupling-needless-public-type"></a>

### `coupling/needless-public-type`

Report-only: a public top-level Java type of an application that only its own package uses.

- **Labels:** maintainability, simplification
- **Why it is on:** javac, Error Prone and PMD read one module at a time and cannot know who else uses a type. A public type that nobody outside needs widens what a reader has to consider.
- **Allowed form:** Declare the type package-private.
- **Exception:** It never fails a run, so it takes no exception.
- **See also:** [Java preset guide](../java-preset/review-rules.md)

<a id="coupling-unread-parameter"></a>

### `coupling/unread-parameter`

Report-only: a parameter of an interface or overridden method that no implementation in the whole build reads.

- **Labels:** simplification
- **Why it is on:** An override must keep the parameters of the method it implements, so tools that read one method skip it, and the interface has no body to read. Every caller keeps working out a value that nothing uses.
- **Allowed form:** Remove the parameter from the topmost declaration, the implementations and the callers.
- **Exception:** If this is intended, add `{"rule":"coupling/unread-parameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/review-rules.md)

<a id="coupling-unused-class"></a>

### `coupling/unused-class`

A top-level Java class of an application that no code, test or project file of the build names, or that only classes of one unused group name. A nested type of a used class counts too. Groups and nested types are report-only.

- **Labels:** simplification
- **Why it is on:** javac, Error Prone, PMD and SpotBugs read one module at a time and cannot know that nothing uses a class. Dead classes are still read, compiled, changed and tested by accident.
- **Allowed form:** Delete the class.
- **Exception:** If this is intended, add `{"rule":"coupling/unused-class","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/review-rules.md)

<a id="coupling-unused-method"></a>

### `coupling/unused-method`

Report-only: a method of an application that no code of the whole build calls, or that only tests call.

- **Labels:** simplification
- **Why it is on:** javac, Error Prone, PMD and SpotBugs read one module at a time, so they only find unused private methods. A dead method is still read, changed and tested, and it keeps the code it calls alive.
- **Allowed form:** Delete the method, with any test of it.
- **Exception:** If this is intended, add `{"rule":"coupling/unused-method","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/review-rules.md)

<a id="dependencies-unused-declared-dependency"></a>

### `dependencies/unused-declared-dependency`

A dependency declared for the main sources that no main class uses.

- **Labels:** simplification
- **Why it is on:** A dependency nothing uses widens the class path and the attack surface, and the build still resolves it on every run.
- **Allowed form:** Remove it, or declare it where it is used: testImplementation, runtimeOnly or compileOnly (Maven: test, runtime or provided scope).
- **Exception:** If this is intended, add `{"rule":"dependencies/unused-declared-dependency","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="effects-accumulatorcopyinloop"></a>

### `effects/AccumulatorCopyInLoop`

A loop that reassigns a local from a copy of itself (`all = Stream.concat(all.stream(), Stream.of(x)).toList()`, `byId = new HashMap<>(byId)`, `List.copyOf`, `Arrays.copyOf`, Guava `copyOf`, `newArrayList`, `ImmutableList.builder().addAll(acc)`), on every iteration (a copy behind an `if` in the loop, such as amortized growth `if (size == values.length) values = Arrays.copyOf(values, size * 2)`, is not reported), and a `Stream.reduce` accumulator that returns such a copy of its accumulator ([#440](https://github.com/jhonDoe15/nitpicker/issues/440)).

- **Labels:** performance
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Build the result once with `collect(Collectors.toList())`, `toMap`, `groupingBy`, `flatMap`, or one mutable collection filled in the loop: in `<method>()` each loop step copies `<variable>` into a new collection, so the work grows with the square of the list.
- **Exception:** If this is intended, add `{"rule":"effects/AccumulatorCopyInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-asyncmethoddoesblockingwork"></a>

### `effects/AsyncMethodDoesBlockingWork`

A method that returns a `Future`, `ListenableFuture`, `CompletableFuture`, `CompletionStage` or Kotlin `Deferred` and returns `Futures.immediateFuture(x)`, `CompletableFuture.completedFuture(x)`, `completedStage(x)` or `CompletableDeferred(x)` where `x` (or the local it was assigned from) comes from a `database` or `remote` call made on the calling thread, directly or through project helpers; methods annotated `@Async` (on the method, the class, the interface method, or through a meta-annotation), and values that are constants, parameters or fields, are not reported ([#796](https://github.com/jhonDoe15/nitpicker/issues/796)).

- **Labels:** performance, async
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Submit the work to an executor (`executor.submit`, `supplyAsync(..., executor)`), use the client's real async API, or make the method synchronous: `<method>()` calls `<repository>.findBy()` on the calling thread and only wraps the result with `CompletableFuture.completedFuture()`, so a caller on an event-loop or single-thread executor waits on it.
- **Exception:** If this is intended, add `{"rule":"effects/AsyncMethodDoesBlockingWork","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-asyncreadbeforecommit"></a>

### `effects/AsyncReadBeforeCommit`

Work started on another thread inside a transaction that looks up a row the same method just added, before the commit makes it visible (#4975): the method saves a JPA entity it made itself (`save`, `saveAndFlush` or `persist`, with a generated or freshly made id) and then hands the id, the entity or an event that holds one of them to an `@Async` method, an `@Async` `@EventListener`, an executor, `CompletableFuture.runAsync`/`supplyAsync` or a thread, whose code asks for that entity by that id.

- **Labels:** bug, spring, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Start this work after the commit: publish an event that a `@TransactionalEventListener` handles, or register it with `TransactionSynchronization.afterCommit()`. `<method>()` adds a new `<Entity>` with `<repository>.save()` in a transaction (@Transactional) and, before it commits, calls `<service>.process()`, which calls `<repository>.findById()` on another thread, which fails or finds nothing when it runs first.
- **Exception:** If this is intended, add `{"rule":"effects/AsyncReadBeforeCommit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-checkthenwritewithoutlock"></a>

### `effects/CheckThenWriteWithoutLock`

In a public method of a Spring bean, a Spring Data repository read (`find*`, `get*`, `exists*`, `count*`) whose result decides, through a branch, a later write (`save*`, `delete*`, `insert*`, `update*`) on the same repository, or the lambda of `orElseGet` on the read: `if (users.existsByEmail(e)) throw ...; users.save(...)`, a count against a limit, `findByEmail(e).orElseGet(() -> users.save(...))`, a status check on the found entity before it is saved; the method may or may not be `@Transactional`, because a default isolation level does not stop two callers from passing the same check ([#791](https://github.com/jhonDoe15/nitpicker/issues/791)).

- **Labels:** bug, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Make the check and the write one atomic step: read with `@Lock(LockModeType.PESSIMISTIC_WRITE)` inside a transaction, add a `@Version` column to the entity, use an upsert, or back the check with a unique constraint: `<method>()` reads with `<repository>.existsBy...()` and then decides a write with `<repository>.save()`, so two concurrent callers can both pass the check.
- **Exception:** If this is intended, add `{"rule":"effects/CheckThenWriteWithoutLock","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-deletediteminmemory"></a>

### `effects/DeletedItemInMemory`

A loop, `forEach` or `Stream` step over the items of an entity with a soft-delete or visibility flag (`deletedAt`, `deleted`, `archived`, `hidden`, `visibility` and similar) that never reads the flag, taken from a to-many relationship getter of an `@Entity` (`basket.getItems()`) or from a repository method that does not mention the flag (`findAll`, `findByBasketId`), when at least 5 places iterate that entity and at least 80% of them check the flag (a `getDeletedAt()` or `isDeleted()` call, a field read, a method reference, or a repository method that filters); a repository method whose name says it includes deleted items (`findAllIncludingDeleted`, `findByBasketWithDeleted`) is neither judged nor counted ([#1220](https://github.com/jhonDoe15/nitpicker/issues/1220)).

- **Labels:** bug
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** This loop or lookup over `<Entity>` items takes them from `<collection>` and does not check `deletedAt`, so deleted items are included. 9 of the 10 places that iterate `<Entity>` skip the deleted ones: filter here the same way (`item.deletedAt`), load the collection with the filter (a repository method or `@SQLRestriction`), or, for a view that wants the deleted items, add it to `exceptions`.
- **Exception:** If this is intended, add `{"rule":"effects/DeletedItemInMemory","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-dualwritewithoutoutbox"></a>

### `effects/DualWriteWithoutOutbox`

A method with a database write (`save`, `persist`, `merge`, `delete`, `insert`, `update`, `executeUpdate` and similar on a `database` client) and a different `message` call site, each direct or through helpers; `ApplicationEventPublisher.publishEvent` counts as a call to the project's `@EventListener` and `@TransactionalEventListener` methods for that event type, and a publish from a `@TransactionalEventListener` (after commit by default) or from `TransactionSynchronization.afterCommit` is reported with an after-commit message ([#322](https://github.com/jhonDoe15/nitpicker/issues/322)).

- **Labels:** reliability, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Write the message to an outbox table in the same transaction and let a relay publish it (or use change data capture or a database-backed queue): `<method>()` writes with `<repository>.save()` and publishes through `<helper>`, which calls `<call>`, so a rollback after the publish announces a change that never happened, and a crash after the commit loses the message.
- **Exception:** If this is intended, add `{"rule":"effects/DualWriteWithoutOutbox","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-entityloadedforexistence"></a>

### `effects/EntityLoadedForExistence`

A `count`/`countBy...` repository call whose only use is an existence test (`> 0`, `>= 1`, `!= 0`, `== 0`, `< 1`, `<= 0`; `> 1` and `== 1` are not), and a finder returning one `@Entity` or an `Optional` of one (a projection or scalar result is not reported) whose only use is `isPresent()`, `isEmpty()`, `== null` or `!= null`; a result used anywhere else, and the list form (`findAllBy(...).isEmpty()`, reported by `SpringDataFilterInQuery`), are not reported ([#838](https://github.com/jhonDoe15/nitpicker/issues/838)).

- **Labels:** performance, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Ask the database with `existsBy...` (or an `exists` query) instead, which stops at the first row: `<method>()` counts the matching rows with `<repository>.countBy()` only to compare the count with zero.
- **Fix:** With `nitpicker --fix --rule effects/EntityLoadedForExistence`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"effects/EntityLoadedForExistence","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-entityloadedforonecolumn"></a>

### `effects/EntityLoadedForOneColumn`

A repository finder result of an `@Entity` whose only use is to read one persistent property of each row: `repository.findByTeam(id).stream().map(User::getEmail)` or `.map(u -> u.getEmail())`, a loop that adds one getter to a list (a loop that also adds the element itself is not reported), and in Kotlin `map { it.email }`; the property must be a stored column (a field of the entity or its superclasses that is not `@Transient`, `transient`, `static` or a relationship), so computed getters are not reported ([#838](https://github.com/jhonDoe15/nitpicker/issues/838)).

- **Labels:** performance, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Select only the column with a projection (`@Query("select e.email from <Entity> e where ...")`, an interface or record projection): `<method>()` loads whole `<Entity>` entities with `<repository>.findBy()` only to read `getEmail()` from each, with their eager relations.
- **Exception:** If this is intended, add `{"rule":"effects/EntityLoadedForOneColumn","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-entityreloadedafterbulkupdate"></a>

### `effects/EntityReloadedAfterBulkUpdate`

A whole `@Transactional` method that loads an entity, changes its row with a `@Modifying` update query (JPQL or native) whose `where` names the row by identifier, and loads it again by the same identifier. The persistence context gives back the object from the first load, so the code reads the values from before the query, or writes them back when it changes another field (#5020). Loads, updates and clears in project helpers and default repository methods count, up to three calls deep, and so does an update in a `TransactionTemplate` callback or a `REQUIRES_NEW` method. `SpringDataModifyingQuery` asks for the clearing flag on every such query; this rule names the method that already reads old values. Not reported: a query with `clearAutomatically = true` (unless it runs in a `REQUIRES_NEW` method), a `clear`, `refresh`, `detach` or `evict` in between, a branch where the first load found nothing, code that sets the same field on the entity or hands it to a mapper, a second load that only serves as a reference or from which only fields the query leaves alone are read, locked, hinted or cached finders and projections. Not read: `delete` and `insert` queries, updates of several rows, `EntityManager.createQuery(...)`, an entity used after the query without a second load, a helper that holds two of the three steps, conditions that exclude each other, a `@Transactional` in another propagation than the default, `MANDATORY` or `REQUIRES_NEW`.

- **Labels:** bug, spring, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Put `clearAutomatically = true, flushAutomatically = true` on the `@Modifying` of `<repository>.updateStatus()`, or call `entityManager.refresh(entity)` after it: `<method>()` loads `<Entity>` with `<repository>.findById()`, the query changes `<property>` in the database only, and `<repository>.findById()` gives back the object loaded before, with the old value.
- **Exception:** If this is intended, add `{"rule":"effects/EntityReloadedAfterBulkUpdate","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-graphqlfieldperparent"></a>

### `effects/GraphqlFieldPerParent`

A Spring for GraphQL `@SchemaMapping` method or a Netflix DGS `@DgsData` method whose parent type is not a root type (`Query`, `Mutation`, `Subscription`) and that calls a `database` or `remote` client, directly or through project helpers: the resolver runs once per parent object, so a list of N parents costs N queries. The schema is read from the module's resources (`.graphqls`, `.graphql` or `.gqls`): only parent types the schema returns as a list (`[Book]`, or the `node` of a connection edge), and the types reachable from them through fields, are reported, and a project without a schema file (code-first) is not reported; the parent is the first parameter that is not an `@Argument`, `@Arguments`, `@ContextValue` or `@LocalContextValue` parameter or a framework type (`Authentication`, `Principal`, `DataFetchingEnvironment`, `GraphQLContext`, `Locale`) ([#799](https://github.com/jhonDoe15/nitpicker/issues/799)).

- **Labels:** performance, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Batch this field with `@BatchMapping` (one call for all parents) or a registered `DataLoader`, or read the value from the parent object: `<method>()` calls `<helper>`, which calls `<call>` once per parent object, so a list of N parents sends N queries, and nothing in the code looks like a loop.
- **Exception:** If this is intended, add `{"rule":"effects/GraphqlFieldPerParent","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-handlerwithoutauth"></a>

### `effects/HandlerWithoutAuth`

A Spring route handler (a `@GetMapping`, `@PostMapping`, `@PutMapping`, `@DeleteMapping`, `@PatchMapping` or `@RequestMapping` method of a `@RestController` or `@Controller`) with no authorization requirement, when the project has at least 10 handlers and at least 90% of them declare one: `@PreAuthorize`, `@PostAuthorize`, `@Secured`, `@RolesAllowed`, `@PermitAll` or `@DenyAll` on the method or on the controller class, an annotation of your own that carries one of those (`@AdminOnly`), or a public mark by name (`@Public`, `@Anonymous`, `@AllowAnonymous`, `@Unauthenticated`, `@NoAuth`) ([#758](https://github.com/jhonDoe15/nitpicker/issues/758)).

- **Labels:** security
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** This route handler declares no authorization, while 9 of the 10 handlers of the project do (usually `@PreAuthorize`), so it is open to every caller. Add the same requirement to the handler or its controller class, or mark it public the way the project marks its public routes; a handler that a `SecurityFilterChain` opens on purpose (login, health) goes in `exceptions` for `effects/HandlerWithoutAuth`.
- **Exception:** If this is intended, add `{"rule":"effects/HandlerWithoutAuth","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-iocallinloop"></a>

### `effects/IoCallInLoop`

A call whose kind is `database` or `remote`, on a client or through a project helper, once per loop item: in a `for`, `while` or `do` body, in an iterating callback (`forEach`, `map`, `filter`, `flatMap`, `peek`, `reduce`, `sorted`, `min`, `max`, `collect` and the other `Stream` steps, `Iterable.forEach`, `Iterator.forEachRemaining`, `Map.forEach`, `removeIf`, `replaceAll`, `Collectors.toMap`/`groupingBy` and the other collectors that take a function, `Comparator.comparing`, `Arrays.setAll`/`sort`, Kotlin sequence steps and `compareBy`), also as a method reference (`ids.forEach(loader::load)`); a `database` call also inside a concurrent per-item form (`parallelStream()`, `parallel()`, `CompletableFuture.supplyAsync`/`runAsync` joined in the method, an executor `submit`/`execute`/`invokeAll`/`invokeAny`, `StructuredTaskScope.fork`, Kotlin `async`/`launch`, `Flow.flatMapMerge`); not the batched and fixed-count loops listed below.

- **Labels:** performance
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Fetch all items at once (`findAllById`, `WHERE id IN (...)`, or a helper that takes the whole list): `<method>()` calls `<helper>`, which calls `<call>` once per loop item, one query each. Paging, polling and retry loops are fine; a loop the rule misjudges (a cursor kept in an object or array, a page count read first) goes in `exceptions`.
- **Exception:** If this is intended, add `{"rule":"effects/IoCallInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-jobloopwithoutitemisolation"></a>

### `effects/JobLoopWithoutItemIsolation`

In a job entry point, a loop or iterating callback whose body makes a `database` or `remote` call, direct or through project helpers, with no `try`/`catch` around the call inside the loop, so the first item that throws skips every later item until the next run: a `@Scheduled` method, a `@KafkaListener` method with a batch parameter (`List`, `Collection`, `ConsumerRecords`), a `@SqsListener` method, Quartz `Job.execute`, and the non-public methods of the same class that they call; a catch that rethrows, or a `try` around the whole loop, does not isolate an item ([#804](https://github.com/jhonDoe15/nitpicker/issues/804)).

- **Labels:** reliability
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Catch the failure of each item inside the loop and record it, or enqueue one job per item so the queue isolates them: the loop in the `@Scheduled` job `<method>()` makes a query or write for each item (calls `<helper>`, which calls `<call>`) with no `try` around it, so the first item that throws skips every item after it until the next run, and an item that keeps failing blocks all the others. A job that fails on purpose so that the whole run is retried goes in `exceptions`.
- **Exception:** If this is intended, add `{"rule":"effects/JobLoopWithoutItemIsolation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-lastdayleftout"></a>

### `effects/LastDayLeftOut`

Report-only: a range of days whose last day is compared at midnight, so that everything later that day is missing (#6191): the end is a day that was picked (a parameter, a request, a parsed text) or the last day of a month or year, it becomes the start of that day (`atStartOfDay()`, `atTime(LocalTime.MIN)`), and the query keeps a time up to and including it (`Between`, `<=`), or before it (`<`) when it is the last day of a month or year. Also a range whose start and end are the start of the same day, with `<=` or `<`, today included: it holds nothing or one moment. Read in Spring Data, JPQL, SQL, criteria, QueryDSL, MyBatis `@Select` and `@Delete` texts and wrappers, and filters in the code. Not reported: a day that is added on the way, also by one of several callers, an end left out with `<` or by a derived `Between` of MongoDB, a range whose start is computed from its end or cannot be worked out, a range of one day that the code refuses, a method that loops over the days without the last one or computes the day before it, a condition under an `or` or a `not`, a last day that is read on its own, an end named `until`, `toExclusive` or `nextDay`, today, a single cutoff without a start, a column that holds only days, and a column nothing shows to hold a time. Also silent: a day that a public method of a module takes when other modules of the build use that module, because their calls are not seen. Not seen yet: a query in a MyBatis XML file, a `LocalDate` handed to a query as it is, a moment parsed from text.

- **Labels:** bug, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** End the range before the start of the next day: at or after `from.atStartOfDay()` and before `to.plusDays(1).atStartOfDay()`. `<method>()` compares `<Entity>.<time>` with the start of the last day, so whatever happened during that day is missing, and a range of one day finds nothing. `LocalTime.MAX` is no safe end, because a driver or database that keeps fewer digits can round it up to the next day. If the end is meant to be left out, compare with `<` (`LessThan`), or say so in its name (`toExclusive`).
- **Exception:** If this is intended, add `{"rule":"effects/LastDayLeftOut","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-lazyrelationinloop"></a>

### `effects/LazyRelationInLoop`

A lazy JPA relationship read on each element of a query result, in a loop or an iterating callback, and then used (`invoice.getCustomer().getName()`, `invoice.getLines().size()`): `@OneToMany` and `@ManyToMany` unless `fetch = EAGER`, `@ManyToOne` and `@OneToOne` with `fetch = LAZY`, on a field or getter of an `@Entity` or `@MappedSuperclass`; the list comes from a Spring Data repository query method (`findAll`, `findAllById`, derived and `@Query` methods) or `EntityManager.createQuery(...)`/`createNamedQuery`/`createNativeQuery(...).getResultList()` in the same method, directly or through `stream()`, `filter`, `sorted` and similar steps ([#314](https://github.com/jhonDoe15/nitpicker/issues/314)).

- **Labels:** performance, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Fetch `<Entity>.<relation>` with the query that loads the list: add `@EntityGraph(attributePaths = "<relation>")` to `<query>` or a `JOIN FETCH` of `<relation>` to its query, batch the loads with `@BatchSize` on the relationship or `hibernate.default_batch_fetch_size`, or select a projection that holds the values: `<method>()` reads the lazy `<relation>` of each `<Entity>` that `<query>` returns, one more query per item.
- **Exception:** If this is intended, add `{"rule":"effects/LazyRelationInLoop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-lostupdate"></a>

### `effects/LostUpdate`

Report-only: a stored number that is read, changed in the code and written back, so that one of two requests at the same moment loses its change (#6002): through a JPA entity (saved, or changed inside a transaction), an update query with the finished number, `JdbcTemplate`, MyBatis-Plus or a MongoDB repository. A transaction at its default isolation level does not prevent it on PostgreSQL and MySQL; inside a transaction the rule reports only when the settings or the driver show one of these. Not reported: a sum in the query, a row lock taken by the read, a compared `@Version`, an isolation level that prevents it on that database, a Java or distributed lock, also one that an aspect of the project takes, a row made in the same transaction, a job or listener that is the only one to write the number, an `@EventListener` for an event of the project (it runs inside the publisher). Not seen yet: a `@TransactionalEventListener` that runs in a transaction of its own after the commit, two Redis messages that one `MessageListener` handles at once, a row that `JdbcTemplate` reads through a `RowMapper` or `queryForMap`, a query of an `EntityManager`, `MongoTemplate.findOne`, a number in an `@Embedded` part.

- **Labels:** bug, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Two requests at once lose one change of `<Entity>.<number>`: `<method>()` reads the number, changes it in the code and writes it back, over what the other request wrote. Let the database do the sum in a `@Modifying` query (`set e.number = e.number - :amount`), or read the row with `@Lock(LockModeType.PESSIMISTIC_WRITE)` in the same transaction, or add a `@Version` column and try again when the save fails.
- **Exception:** If this is intended, add `{"rule":"effects/LostUpdate","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-overridedropsbasestate"></a>

### `effects/OverrideDropsBaseState`

An override that moves the work of the overridden method elsewhere (it calls a method of the same name and parameters on another object, or writes a field of the subclass with the same name and type), so a private field of a base class the build compiled misses its update while an inherited public method of that base still answers from it (#5067). Only the override's own body counts for the move: delegating through a helper or a lambda is not seen.

- **Labels:** bug
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Keep `<field>` of the base class correct: call the `super` method too, or override `<reader>()` so it answers from where this override puts the work. `<method>()` moves the work of the method it overrides elsewhere, so `<field>` misses its update, and the inherited `<reader>()` still reads it.
- **Exception:** If this is intended, add `{"rule":"effects/OverrideDropsBaseState","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-reactivelookupperelement"></a>

### `effects/ReactiveLookupPerElement`

A `database` or `remote` call, direct or through project helpers, made for each element of an in-memory collection in a Reactor pipeline: `Flux.fromIterable`, `fromStream` or `fromArray` (through `filter` and other `Flux` steps) followed by `map`, `flatMap`, `flatMapSequential` or `concatMap` (not after `buffer` or `window`, which batch the elements; with an explicit concurrency argument only `database` lookups are reported, since the limit bounds the fan-out but still sends one query per element) whose lambda, method reference or helper reaches a repository (also a `ReactiveCrudRepository`), a `WebClient` or another client, or a project service that does ([#1071](https://github.com/jhonDoe15/nitpicker/issues/1071)).

- **Labels:** performance, async
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Fetch all the elements with one call (`findAllById`, `where id in (:ids)`, a batch endpoint), then join the results in memory: `<method>()` calls `<helper>`, which calls `<call>` once per element of an in-memory collection inside a reactive pipeline, so N elements send N queries.
- **Exception:** If this is intended, add `{"rule":"effects/ReactiveLookupPerElement","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-remotecallintransaction"></a>

### `effects/RemoteCallInTransaction`

A `remote` call, direct or through project helpers, inside a transaction that also uses the database (a `database` call in the same scope proves a connection is held; a bare annotation is not enough): a `@Transactional` method (Spring or Jakarta, on the method or, for public methods, on the class, unless `propagation` is `NOT_SUPPORTED` or `NEVER`), a `TransactionTemplate`/`TransactionOperations` `execute` or `executeWithoutResult` callback, an Exposed `transaction {}`, or the code between `Connection.setAutoCommit(false)` and `commit()`/`rollback()` ([#317](https://github.com/jhonDoe15/nitpicker/issues/317)).

- **Labels:** reliability, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Make the remote call before the transaction starts or after it commits; when its side effect must match the transaction, write an outbox row in the transaction and send it from a worker: `<method>()` calls `<helper>`, which calls `<call>` inside the `@Transactional` method `<holder>()`, which also uses the database, so a pooled connection stays held for the remote call's latency and the pool runs dry under load.
- **Exception:** If this is intended, add `{"rule":"effects/RemoteCallInTransaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-remotecallunderlock"></a>

### `effects/RemoteCallUnderLock`

A `remote` call, direct or through project helpers, while a lock is held: a `synchronized` method or block, from `Lock.lock()`/`lockInterruptibly()`/`tryLock()` to the last `unlock()` of the same lock (`ReentrantLock`, read/write locks, Redisson `RLock`, Kotlin `withLock`), a kotlinx `Mutex`, or a `Semaphore` created with one permit; an early `return` inside the block does not end the scope, and a `Semaphore` with more permits is a concurrency bound, not a lock ([#317](https://github.com/jhonDoe15/nitpicker/issues/317)).

- **Labels:** reliability, async
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Make the remote call before taking the lock or after releasing it, and keep only the change of the shared state inside; copy the value you need out of the lock first: `<method>()` calls `<helper>`, which calls `<call>` while holding the `synchronized` method `<holder>()`, so every thread waiting for the lock also waits for the remote call's latency. A fill-once block stays allowed: the call under an `if` that tests the state the block then sets (a token refresh, a cached download), so callers wait for one request instead of each sending their own. When the remote effect must happen exactly once per state change, record it in an outbox row and send it from a worker.
- **Exception:** If this is intended, add `{"rule":"effects/RemoteCallUnderLock","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-retrywithoutidempotency"></a>

### `effects/RetryWithoutIdempotency`

A write that is not idempotent, direct or through project helpers, inside a retry scope: a Stripe `create` without `RequestOptions` carrying `setIdempotencyKey`, a `message` publish without a deduplication id (SQS and SNS FIFO `messageDeduplicationId` pass; Kafka, AMQP, JMS, Pub/Sub and NATS do not), or constant SQL text starting with `INSERT` without `ON CONFLICT`, `ON DUPLICATE KEY`, `INSERT IGNORE` or `INSERT OR IGNORE/REPLACE` sent through a database call; retry scopes are `@Retryable` (Spring Retry, Spring Framework 7) and resilience4j `@Retry` methods, lambdas passed to resilience4j `Retry.decorate*`/`execute*`, `RetryTemplate.execute` and Failsafe executors whose policies include a `RetryPolicy` (a circuit breaker alone does not retry), and the attempts of a hand-written retry loop ([#318](https://github.com/jhonDoe15/nitpicker/issues/318)).

- **Labels:** reliability
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Make the insert an upsert keyed on a stable id (`ON CONFLICT`, `ON DUPLICATE KEY UPDATE`, `MERGE`), or retry only the read: `<method>()` calls `<helper>`, which calls `<call>` inside the `@Retryable` method `<holder>()`, and when a call times out after the other side accepted the write, the retry makes it again.
- **Exception:** If this is intended, add `{"rule":"effects/RetryWithoutIdempotency","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-retrywithstaleobject"></a>

### `effects/RetryWithStaleObject`

An optimistic-lock retry that resends an object read or built outside the retried scope, in Java and Kotlin: a Reactor `retry`/`retryWhen` (whose `Retry` specification or its filter names `OptimisticLockingFailureException`, `OptimisticLockException` or a Hibernate stale-state exception; the rest of the method is not read) on a chain whose `save`, `update`, `create`, `insert` or other repository write takes a method parameter, a local assigned before the chain or a variable captured by a `Mono.defer` lambda; a `for`/`while` loop with a `catch` of the conflict whose body saves an object loaded before the loop and does not `refresh` it (`entityManager.refresh(object)` counts as a re-read); and a `@Retryable` method that lists the conflict and saves its own entity parameter ([#739](https://github.com/jhonDoe15/nitpicker/issues/739)).

- **Labels:** bug, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Re-read the row by id and re-apply the change inside the retried scope (`Mono.defer { findById(id).map(change).flatMap(save) }`, a loop that loads the row on each attempt, or a `@Retryable` method that takes the id): `<method>()` retries after an optimistic-lock conflict (retry loop) but sends an object that was read or built outside the retry, then calls `<repository>.save()` with `order`, which keeps the old version, so every attempt fails the same way.
- **Exception:** If this is intended, add `{"rule":"effects/RetryWithStaleObject","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-rowschangedinmemory"></a>

### `effects/RowsChangedInMemory`

Rows loaded by a Spring Data finder (`findBy...`, `findAll`) of an `@Entity` that are used only to be changed or deleted, in Java and Kotlin: a loop or `forEach` whose body only calls setters with values that do not depend on the element (constants, parameters, locals), followed by `saveAll(rows)` or by the end of a `@Transactional` method (dirty checking), or `deleteAll(rows)`/`deleteAllInBatch(rows)`, or a loop of `repository.delete(element)`. Not reported: values from the element, bodies that call anything else, rows used elsewhere, and entities a bulk statement would skip (`@Version`, `@PreUpdate`, `@PostUpdate`, `@PreRemove`, `@PostRemove`, `@EntityListeners`, `@LastModifiedDate`, `@LastModifiedBy`, `@DomainEvents`, `AbstractAggregateRoot`, Envers `@Audited`, any `cascade`, and for deletes Hibernate `@SQLDelete`/`@SoftDelete` and collection tables: `@ElementCollection`, `@ManyToMany`, `@JoinTable`, `@CollectionTable`), and values that change inside the loop (a counter, `position++`, any local assigned in the loop) ([#836](https://github.com/jhonDoe15/nitpicker/issues/836)).

- **Labels:** performance, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Change the rows with one statement (`@Modifying @Query("update <Entity> e set e.status = :to where ...")`) instead of loading them: `<method>()` loads `<Entity>` rows with `<repository>.findBy()` only to set the same value on each and write them back. An entity with `@Version`, `@PreUpdate`/`@PreRemove`, `@EntityListeners`, auditing, domain events or cascades is not reported, because a bulk statement skips what these run.
- **Exception:** If this is intended, add `{"rule":"effects/RowsChangedInMemory","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-softdeletefiltermissing"></a>

### `effects/SoftDeleteFilterMissing`

A read of an entity that has a soft-delete or visibility flag (`deleted`, `deletedAt`, `isDeleted`, `archived`, `hidden`, `visible`, `visibility` and similar boolean, timestamp or enum properties) that leaves the flag out, where at least 5 reads of that entity exist and at least 80% of them filter on it: a Spring Data repository method, derived (`findByOwner`) or `@Query`, reported at each call site, and a `createQuery`, `createNativeQuery` or `JdbcTemplate` read with constant SQL or JPQL text, reported at the call; an entity with `@SQLRestriction`, `@Where`, `@FilterDef` or `@SoftDelete` is left alone, as are built-in `findById` and `findAll` ([#754](https://github.com/jhonDoe15/nitpicker/issues/754)).

- **Labels:** bug, persistence
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Filter out deleted rows with the predicate the other reads of `<Entity>` apply: `<query>` reads `<Entity>` without a condition on `deletedAt`, which 9 of the 10 reads of it check, so a deleted row shows up here. Add the condition to the query (or `@SQLRestriction` on the entity, so every read applies it); a trash, restore or purge read that wants the deleted rows goes in `exceptions`.
- **Exception:** If this is intended, add `{"rule":"effects/SoftDeleteFilterMissing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-staticioaccess"></a>

### `effects/StaticIoAccess`

A Spring component (a stereotype annotation, direct or composed) that does `database`, `remote` or `message` I/O through a static method, a hand-written `getInstance()` singleton or a static instance of a class of the build (the same module or one it depends on) declared outside the component's own top-level class, when the I/O goes through state held in a static field. Not reported: a call that is handed a collaborator the component holds or was given (a client, or an interface, component or client-holding class of the build), a `ThreadLocal`, a static field a non-private method sets from its parameter, itself or through private methods of the class (#5717), a static method that builds the client for the call, the component's own or inherited static fields, JDK and library singletons, static methods of the component, classes without a stereotype and calls into a library. Not seen: a method reference, a client behind `Supplier.get()` or Kotlin `by lazy`, and a static field passed to another static method as its client (#5059).

- **Labels:** maintainability, spring
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Inject what does this I/O instead of reaching it through `<holder>`: `<method>()` calls `<helper>`, which calls `<call>`, which reaches remote I/O through a static field, so no constructor shows the dependency and no test or configuration can replace it.
- **Exception:** If this is intended, add `{"rule":"effects/StaticIoAccess","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-swallowedrollback"></a>

### `effects/SwallowedRollback`

A failure that is caught inside the transaction it has already marked for rollback, so the commit fails (`UnexpectedRollbackException`) and all the work is lost (#5931): the `try` calls a method whose transaction proxy joins the open transaction (`@Transactional` with `REQUIRED`, `SUPPORTS` or `MANDATORY`, a write of a JPA repository, an `EntityManager` write), and the `catch` goes on instead of throwing. Not reported: a call whose code is not known for certain (an interface with several implementations, a bean of another application context, an `@Async` method), an exception that nothing visible throws (a lookup, `throws Exception` of a callback), another or an unknown transaction manager (`transactionManager`, `transactionManagerRef`, the one a template is made with), `REQUIRES_NEW` and `NESTED`, `rollbackToSavepoint`, a method only the object itself calls or refers to, a manager set up with `setGlobalRollbackOnParticipationFailure(false)`, an `EntityManager` the code opens itself, a method Spring calls at start-up, `LockTimeoutException` and `QueryTimeoutException` of JPA, a `save` that writes at the commit (a loaded row, a row with its id set, an id from a sequence), and a method that ends in an exception later because of what the `catch` left behind, also in an object that keeps the failure, or that hands it on in a failed future, and a `catch` that calls an interface, a method a subclass replaces or a function when any of the code it can run may throw or roll back, or when the code does not show which function runs. `@Transactional` on a method that is not public counts from Spring 6.0 on, read from the manifest of the `spring-tx` jar, and that of JTA only in the package (`javax` or `jakarta`) the Spring on the class path reads. Not seen: a transaction set up in XML or opened with `getTransaction`, a `catch` that tests `getClass()`, plain JDBC without a proxy, a value that shows before the call that it cannot fail, a manager bean of another module, a method that throws only above some number of failures (`if (failures > 10)`), a method called after the `catch` that checks an argument the `catch` changed, even if only for `null`, a failure raised by `Assert` in the called method (#6428).

- **Labels:** bug, spring, persistence
- **Library versions:** `org.springframework:spring-tx` `>=6.0.0`: @Transactional on a protected or package-private method of a class opens or joins a transaction (up to 5.3 only public methods have one, and the annotation on any other is ignored).
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Throw this failure on, or keep it out of the transaction: `<method>()` calls `<service>.add()`, which calls `<repository>.save()` inside the transaction of `<method>()` (@Transactional), catches its `Exception` and goes on. The failure has already marked that transaction for rollback, so the commit fails and everything in it is lost. To go on after a failure, run each call in a transaction of its own: drop the outer transaction when the called method opens one, or make the call in a `TransactionTemplate` with `REQUIRES_NEW`. For a business exception thrown before any write, `noRollbackFor` on the called method is enough.
- **Exception:** If this is intended, add `{"rule":"effects/SwallowedRollback","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="effects-waitonasynctwin"></a>

### `effects/WaitOnAsyncTwin`

`.get()`, `.get(timeout, unit)`, `.join()`, `Futures.getUnchecked`, `Futures.getDone` or `Uninterruptibles.getUninterruptibly` applied directly to the result of a call to `fooAsync(args)` when the same type declares `foo` with the same parameter types (timed waits, `get(timeout, unit)` and `orTimeout` chains, are not reported: the synchronous twin cannot time out; nor is a wait inside `foo` itself, or on a `fooAsync` that cannot be overridden and fans out, see below) ([#796](https://github.com/jhonDoe15/nitpicker/issues/796)).

- **Labels:** bug, async
- **Why it is on:** The effects engine reads the compiled classes itself (no JVM) and follows the project helpers a call goes through, so it reports what a source pattern cannot see; the Java and Kotlin presets share it on Gradle and Maven.
- **Allowed form:** Call the synchronous `findById()` instead: `<method>()` waits on `<Dao>.findByIdAsync()`, which takes an executor thread, blocks the caller anyway and turns every failure into an `ExecutionException`.
- **Exception:** If this is intended, add `{"rule":"effects/WaitOnAsyncTwin","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/effects-rules.md), [Kotlin preset guide](../kotlin-preset/effects-rules.md)

<a id="errorprone-inlinesuppression"></a>

### `errorprone/InlineSuppression`

An inline suppression of errorprone in a Java source.

- **Labels:** maintainability
- **Why it is on:** A suppression annotation hides a finding from the report, so a source scan reports every one.
- **Allowed form:** Do not silence Error Prone or NullAway inline: fix the finding (for NullAway, annotate what may be null with @Nullable).
- **Exception:** If this is intended, add `{"rule":"errorprone/InlineSuppression","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="forbiddenapis-clock-now"></a>

### `forbiddenapis/clock-now`

A `now()` call of a `java.time` class that takes no `Clock`.

- **Labels:** maintainability
- **Why it is on:** The forbidden-apis check reads the compiled main classes against nitpicker's own signature list: each signature is an API with a safer or more testable replacement, and the check reports every use.
- **Allowed form:** Inject a java.time.Clock and call now(clock), so the code can be tested with a fixed time.
- **Exception:** If this is intended, add `{"rule":"forbiddenapis/clock-now","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="forbiddenapis-java-deserialization"></a>

### `forbiddenapis/java-deserialization`

A `new ObjectInputStream`, which reads Java-serialized objects.

- **Labels:** security
- **Why it is on:** The forbidden-apis check reads the compiled main classes against nitpicker's own signature list: each signature is an API with a safer or more testable replacement, and the check reports every use.
- **Allowed form:** Do not read Java-serialized objects. Use JSON or another data format.
- **Exception:** If this is intended, add `{"rule":"forbiddenapis/java-deserialization","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="forbiddenapis-legacy-date-time"></a>

### `forbiddenapis/legacy-date-time`

A call of the legacy date classes: `Date`, `Calendar`, `TimeZone` or `SimpleDateFormat`.

- **Labels:** maintainability
- **Why it is on:** The forbidden-apis check reads the compiled main classes against nitpicker's own signature list: each signature is an API with a safer or more testable replacement, and the check reports every use.
- **Allowed form:** Use java.time (Instant, LocalDate, ZonedDateTime, ZoneId and DateTimeFormatter) instead of the legacy date classes. Convert a Date another API returns with toInstant() in the same expression.
- **Exception:** If this is intended, add `{"rule":"forbiddenapis/legacy-date-time","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="forbiddenapis-new-thread"></a>

### `forbiddenapis/new-thread`

A `Thread.start` call, which starts a thread by hand.

- **Labels:** maintainability, async
- **Why it is on:** The forbidden-apis check reads the compiled main classes against nitpicker's own signature list: each signature is an API with a safer or more testable replacement, and the check reports every use.
- **Allowed form:** Do not start threads by hand. Submit the work to an injected ExecutorService (a ThreadFactory or a shutdown hook may still create the Thread).
- **Exception:** If this is intended, add `{"rule":"forbiddenapis/new-thread","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="forbiddenapis-runtime-exec"></a>

### `forbiddenapis/runtime-exec`

A `Runtime.exec` call that runs a command string.

- **Labels:** security
- **Why it is on:** The forbidden-apis check reads the compiled main classes against nitpicker's own signature list: each signature is an API with a safer or more testable replacement, and the check reports every use.
- **Allowed form:** Run commands with ProcessBuilder and an argument list, never a command string.
- **Exception:** If this is intended, add `{"rule":"forbiddenapis/runtime-exec","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="forbiddenapis-thread-sleep"></a>

### `forbiddenapis/thread-sleep`

A `Thread.sleep` or `TimeUnit.sleep` call in main code.

- **Labels:** bug
- **Why it is on:** The forbidden-apis check reads the compiled main classes against nitpicker's own signature list: each signature is an API with a safer or more testable replacement, and the check reports every use.
- **Allowed form:** Do not sleep in production code. Schedule the work (ScheduledExecutorService) or wait on the condition.
- **Exception:** If this is intended, add `{"rule":"forbiddenapis/thread-sleep","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="google-java-format-format"></a>

### `google-java-format/format`

A Java file is not formatted with google-java-format.

- **Labels:** style
- **Why it is on:** The Java presets keep one layout, the formatter's. google-java-format runs in check mode and reports every file it would change.
- **Allowed form:** File is not formatted with google-java-format. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand. Not your formatter: pin "conventions.java.formatter" to "google", "palantir", "spring" or "none" in nitpicker.config.json.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"google-java-format/format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/style.md)

<a id="javac-cast"></a>

### `javac/cast`

A cast to the type the expression already has.

- **Labels:** simplification
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Remove the cast.
- **Exception:** If this is intended, add `{"rule":"javac/cast","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-dep-ann"></a>

### `javac/dep-ann`

A declaration with a `@deprecated` Javadoc tag but no `@Deprecated` annotation.

- **Labels:** maintainability
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Add @Deprecated to the declaration with the @deprecated Javadoc tag.
- **Exception:** If this is intended, add `{"rule":"javac/dep-ann","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-deprecation"></a>

### `javac/deprecation`

A call of an API marked `@Deprecated`.

- **Labels:** maintainability
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Call the replacement named in the API's Javadoc.
- **Exception:** If this is intended, add `{"rule":"javac/deprecation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-identity"></a>

### `javac/identity`

Synchronization on an instance of a value-based class, as javac 25 and later name it.

- **Labels:** bug
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Synchronize on a dedicated lock object instead of a value-based instance.
- **Exception:** If this is intended, add `{"rule":"javac/identity","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-rawtypes"></a>

### `javac/rawtypes`

A generic type used without its type arguments.

- **Labels:** maintainability
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Add the type arguments, as in List\<String>.
- **Exception:** If this is intended, add `{"rule":"javac/rawtypes","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-removal"></a>

### `javac/removal`

A call of an API marked `@Deprecated(forRemoval = true)`.

- **Labels:** maintainability
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Call the replacement named in the API's Javadoc; this API is going to be removed.
- **Exception:** If this is intended, add `{"rule":"javac/removal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-strictfp"></a>

### `javac/strictfp`

A redundant `strictfp` modifier on Java 17 or later.

- **Labels:** simplification
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Remove the redundant strictfp modifier.
- **Exception:** If this is intended, add `{"rule":"javac/strictfp","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-synchronization"></a>

### `javac/synchronization`

Synchronization on an instance of a value-based class.

- **Labels:** bug
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Synchronize on a dedicated lock object instead of a value-based instance.
- **Exception:** If this is intended, add `{"rule":"javac/synchronization","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="javac-unchecked"></a>

### `javac/unchecked`

An operation javac cannot check at compile time, such as an unchecked cast.

- **Labels:** maintainability
- **Why it is on:** A javac lint compile of the main sources reports these warnings, and a warning a change adds fails the gate; the lint is not hidden by `@SuppressWarnings`.
- **Allowed form:** Use a typed API, a checked conversion or a generic method instead of the unchecked operation.
- **Exception:** If this is intended, add `{"rule":"javac/unchecked","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guards](../java-preset/guards.md)

<a id="palantir-java-format-format"></a>

### `palantir-java-format/format`

A Java file is not formatted with palantir-java-format.

- **Labels:** style
- **Why it is on:** The Java presets keep one layout, the formatter's. palantir-java-format runs in check mode and reports every file it would change.
- **Allowed form:** File is not formatted with palantir-java-format. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand. Not your formatter: pin "conventions.java.formatter" to "google", "palantir", "spring" or "none" in nitpicker.config.json.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"palantir-java-format/format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/style.md)

<a id="pmd-affixremovedbyreplace"></a>

### `pmd/AffixRemovedByReplace`

A `String` `replace(".git", "")`, or `replace(suffix, "")`, `replace(root, "")` with a suffix, prefix or directory name, used to remove a suffix or prefix.

- **Labels:** bug
- **Why it is on:** `replace` removes every occurrence anywhere in the text, so `blog.git.io` loses its `.git` and a path that contains the directory twice is rewritten in the wrong place. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** `replace` removes the suffix anywhere in the text, not only at the end (`blog.git.io` loses its `.git`). Remove it with an anchored check: `endsWith` and `substring`, or `startsWith` and `substring` for a prefix.
- **Exception:** If this is intended, add `{"rule":"pmd/AffixRemovedByReplace","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/suffixes-and-prefixes-removed-by-replace.md), [TypeScript and JavaScript counterpart `nitpicker/no-unanchored-affix-replace`](typescript-nitpicker.md#eslint-nitpicker-no-unanchored-affix-replace), [Python counterpart `unanchored-affix-replace`](python-nitpicker.md#python-rules-unanchored-affix-replace), [Go counterpart `go-rules/unanchored-affix-replace`](go-nitpicker.md#go-rules-unanchored-affix-replace)

<a id="pmd-affixwithoutboundary"></a>

### `pmd/AffixWithoutBoundary`

A `String` `startsWith` or `endsWith` on a path, route, package or host whose argument has no separator boundary: `path.startsWith(base)`, `host.endsWith(domain)`, `uri.startsWith("http://localhost")`.

- **Labels:** bug, security
- **Why it is on:** A text prefix also accepts a sibling that only shares the text (`/foo` matches `/foobar`, `example.com` matches `evilexample.com`), which leaks files, routes and cookies, or lets a redirect through. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** A text prefix check also accepts siblings that only share the text (`/foo` matches `/foobar`). Compare whole segments: `x.equals(base) || x.startsWith(base + "/")`, or use `Path.startsWith`.
- **Exception:** If this is intended, add `{"rule":"pmd/AffixWithoutBoundary","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/paths-and-hosts-matched-by-text.md), [TypeScript and JavaScript counterpart `nitpicker/no-prefix-without-boundary`](typescript-nitpicker.md#eslint-nitpicker-no-prefix-without-boundary), [Python counterpart `prefix-without-boundary`](python-nitpicker.md#python-rules-prefix-without-boundary), [Go counterpart `go-rules/prefix-without-boundary`](go-nitpicker.md#go-rules-prefix-without-boundary)

<a id="pmd-backoffshiftoverflow"></a>

### `pmd/BackoffShiftOverflow`

A product with `1 << n`, `1L << n` (Kotlin `1 shl n`) as one factor, where `n` is a plain name that nothing in the method bounds below about 30 (a comparison with a limit, or `Math.min(n, k)` with `k` at most 30) and either `n` or the method is named like a retry (`attempt`, `retry`, `retries`, `tries`, `backoff`, `delay`, `wait`, `sleep`, `failure`).

- **Labels:** bug, reliability
- **Why it is on:** For a large attempt count the shift wraps and the product overflows, so the delay turns negative or small and the retries spin or wait for no time at all. A clamp of the shift to the type width does not help. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** Cap the exponent (`Math.min(attempt, 20)`), compare the attempt with a limit first, or use `Math.multiplyExact` and fall back to the maximum delay.
- **Exception:** If this is intended, add `{"rule":"pmd/BackoffShiftOverflow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/backoff-delays-that-overflow.md), [TypeScript and JavaScript counterpart `nitpicker/no-overflowing-backoff`](typescript-nitpicker.md#eslint-nitpicker-no-overflowing-backoff), [Go counterpart `go-rules/backoff-shift-overflow`](go-nitpicker.md#go-rules-backoff-shift-overflow)

<a id="pmd-casemismatchedlookup"></a>

### `pmd/CaseMismatchedLookup`

A `contains`, `get`, `containsKey`, `indexOf` or `remove` whose key is lower-cased or upper-cased, on a collection built from literals that are not in that case or from a parameter, or a key that is normalized where the collection is filled but passed as written to the lookup.

- **Labels:** bug
- **Why it is on:** The lookup misses every value that is not already in the key's case (a hint such as `DISABLE_AUDIT_NAMES` ignoring names with capitals). Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** The key is lower-cased but `<names>` holds values in their original case, so any value that is not already lower-case never matches. Normalize both sides where the collection is built (`value.toLowerCase(Locale.ROOT)`), use a case-insensitive collection, or compare with `equalsIgnoreCase`.
- **Exception:** If this is intended, add `{"rule":"pmd/CaseMismatchedLookup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/case-normalized-keys-in-collections-that-are-not.md), [TypeScript and JavaScript counterpart `nitpicker/no-case-mismatched-lookup`](typescript-nitpicker.md#eslint-nitpicker-no-case-mismatched-lookup), [Python counterpart `case-mismatched-lookup`](python-nitpicker.md#python-rules-case-mismatched-lookup), [Go counterpart `go-rules/case-mismatched-lookup`](go-nitpicker.md#go-rules-case-mismatched-lookup)

<a id="pmd-commentedoutcode"></a>

### `pmd/CommentedOutCode`

A comment in a Java source whose lines read as Java statements or declarations.

- **Labels:** simplification
- **Why it is on:** Commented-out code goes stale and hides what is live; version control keeps the old version.
- **Allowed form:** Delete the commented-out code; version control keeps it.
- **Fix:** Automatic in Java, none in Kotlin.
- **Exception:** If this is intended, add `{"rule":"pmd/CommentedOutCode","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-copiedconstantintest"></a>

### `pmd/CopiedConstantInTest`

A string or number literal in a test that equals an `UPPER_SNAKE` constant of a main-source class, object or file the test can see.

- **Labels:** tests, maintainability
- **Why it is on:** When the constant changes, a test that holds a copy of its value keeps checking the old value, or a boundary test stops testing the boundary. Nitpicker computes it over the sources of every module and prints it as a PMD rule, like the other test honesty rules.
- **Allowed form:** This literal copies \<Owner>.\<NAME> from \<file>: when \<Owner>.\<NAME> changes, the test keeps checking the old value or stops testing the case it was written for. Use \<Owner>.\<NAME> (or an expression on it, such as \<Owner>.\<NAME> + 1). If the value is a contract the test pins on purpose, assert it next to the constant: assertEquals(\<value>, \<Owner>.\<NAME>).
- **Exception:** If this is intended, add `{"rule":"pmd/CopiedConstantInTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/tests-that-copy-a-constant.md), [TypeScript and JavaScript counterpart `nitpicker/no-copied-constant`](typescript-nitpicker.md#eslint-nitpicker-no-copied-constant), [Python counterpart `copied-constant-in-test`](python-nitpicker.md#python-rules-copied-constant-in-test), [Go counterpart `go-rules/copied-constant-in-test`](go-nitpicker.md#go-rules-copied-constant-in-test)

<a id="pmd-copypastedtest"></a>

### `pmd/CopyPastedTest`

Three or more test methods (or Kotest cases) of one class whose bodies are the same once string, number, character, boolean and null literals are ignored.

- **Labels:** tests, maintainability
- **Why it is on:** A copy per case hides which value is the case and makes a new case a copy-paste. A table has one row per case and one body to read. Nitpicker computes it over the test sources of every module and prints it as a PMD rule, like the other test honesty rules.
- **Allowed form:** This test repeats the body of 2 others and differs only in its literals. Put the cases in one parameterized test: `@ParameterizedTest` with `@CsvSource` or `@MethodSource` (TestNG: `@Test(dataProvider = ...)` with a `@DataProvider`), with a row per case. A test whose copies differ in a call is not a copy. An exception fits only a group that must stay separate tests, such as copies that need their own annotations.
- **Exception:** If this is intended, add `{"rule":"pmd/CopyPastedTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/copy-pasted-tests.md), [TypeScript and JavaScript counterpart `nitpicker/no-copy-pasted-tests`](typescript-nitpicker.md#eslint-nitpicker-no-copy-pasted-tests), [Python counterpart `copy-pasted-tests`](python-nitpicker.md#python-rules-copy-pasted-tests), [Go counterpart `go-rules/copy-pasted-tests`](go-nitpicker.md#go-rules-copy-pasted-tests)

<a id="pmd-delegateskipsdefaultmethod"></a>

### `pmd/DelegateSkipsDefaultMethod`

A class that implements a project interface, holds a delegate field of that interface and forwards most of its overrides to it, but declares no `default` method that returns a constant, does nothing or throws (a metrics getter, a capability flag, a callback), nor does a project superclass or subclass, so calls to it never reach the delegate. At most three such defaults.

- **Labels:** bug
- **Why it is on:** The call runs the interface default on the wrapper, so the wrapped object behaviour (metrics, a flag, a callback) is lost, usually after the interface gained a default method. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** This wrapper forwards `<Interface>` methods to `<delegate>` but not the default methods, so those calls run the default and never reach the delegate; forward them, or override one calling `<Interface>.super.<method>()` to keep the default.
- **Exception:** If this is intended, add `{"rule":"pmd/DelegateSkipsDefaultMethod","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/wrappers-that-skip-a-default-method.md)

<a id="pmd-expandingreplacement"></a>

### `pmd/ExpandingReplacement`

A `replaceAll` or `replaceFirst` with two arguments, a matcher `replaceAll(repl)`, or a Kotlin `Regex` `replace(text, repl)` whose replacement is not a literal, a constant, a lambda or `Matcher.quoteReplacement`/`Regex.escapeReplacement`.

- **Labels:** bug
- **Why it is on:** The replacement is read as a template: `$1`, `${name}` and a backslash in a namespace, a tenant id or a table name are expanded or throw `IllegalArgumentException` instead of being inserted. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** The replacement `<value>` is built at run time and read as a template: `$1`, `${name}` and a backslash in it are expanded or throw instead of being inserted. Use `Matcher.quoteReplacement(value)`, or `String.replace(CharSequence, CharSequence)`, which is literal.
- **Exception:** If this is intended, add `{"rule":"pmd/ExpandingReplacement","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/replacement-strings-that-expand.md), [TypeScript and JavaScript counterpart `nitpicker/no-expanding-replacement-string`](typescript-nitpicker.md#eslint-nitpicker-no-expanding-replacement-string), [Python counterpart `expanding-replacement`](python-nitpicker.md#python-rules-expanding-replacement), [Go counterpart `go-rules/expanding-replacement`](go-nitpicker.md#go-rules-expanding-replacement)

<a id="pmd-hiddeninheritedfield"></a>

### `pmd/HiddenInheritedField`

A local variable, parameter, lambda or pattern variable, or field with the name of a non-static, non-private field that the class inherits from a project superclass and can see, when the class also uses the inherited field by its short name, through `this.` or through `super.`. Constructor and setter (`setX`, `withX`) parameters, parameters never read, passed to `super.sameMethod(...)` or assigned to the field (`this.x = requireNonNull(x)`), static methods and superclasses from libraries are left out.

- **Labels:** maintainability
- **Why it is on:** Inside the class the short name now means two things: the new variable in one method and the inherited field in the next, so a reader who knows the superclass reads the wrong one. Nitpicker reads the sources of every module for it, because the superclass is usually in another file, and prints it as a PMD rule.
- **Allowed form:** The variable `<name>` has the name of the field `<name>` that this class inherits from `<Superclass>` and also uses, so the short name `<name>` means two things in one class. Rename the variable after its own role. An exception fits only when the name is fixed from outside, such as a name a framework or a generated API requires.
- **Exception:** If this is intended, add `{"rule":"pmd/HiddenInheritedField","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/inherited-fields-hidden-by-a-local-name.md)

<a id="pmd-indexboundoffbyone"></a>

### `pmd/IndexBoundOffByOne`

An `if` whose condition has the disjunct `i > x.size()` (also `x.length()`, `x.length`, `x.count` and the reversed `x.size() < i`), whose branch leaves, followed by `x.get(i)`, `x.charAt(i)` or `x[i]` in the same block or in a later disjunct; also `i <= x.size()` in an `&&` chain or `if` whose branch reads `x[i]`.

- **Labels:** bug
- **Why it is on:** The one value the check lets through, `i == x.size()`, throws `IndexOutOfBoundsException` instead of getting the guard's intended error. `>` and `<=` are right only for insertion positions. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** Compare with `index >= size` (reject) or `index < size` (accept) before a read; `>` and `<=` are right only for insertion positions.
- **Exception:** If this is intended, add `{"rule":"pmd/IndexBoundOffByOne","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/index-checks-that-let-the-length-through.md), [TypeScript and JavaScript counterpart `nitpicker/no-index-bound-off-by-one`](typescript-nitpicker.md#eslint-nitpicker-no-index-bound-off-by-one), [Python counterpart `index-bound-off-by-one`](python-nitpicker.md#python-rules-index-bound-off-by-one), [Go counterpart `go-rules/index-bound-off-by-one`](go-nitpicker.md#go-rules-index-bound-off-by-one)

<a id="pmd-inlinesuppression"></a>

### `pmd/InlineSuppression`

An inline suppression of pmd in a Java source.

- **Labels:** maintainability
- **Why it is on:** A suppression annotation hides a finding from the report, so a source scan reports every one.
- **Allowed form:** Do not silence PMD inline: fix the finding. PMD also honors "all", "unused", "serial" and "fallthrough". The one accepted marker is @SuppressWarnings("PMD.SpringDataNativeQuery") on a repository method that needs native SQL.
- **Exception:** If this is intended, add `{"rule":"pmd/InlineSuppression","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-malformedquerytext"></a>

### `pmd/MalformedQueryText`

SQL text built by `+` or `+=` from literal parts that is malformed once the parts are joined: a comparison operator, `LIKE` or `IN` with no operand, an `INSERT` with different numbers of columns and values, or two parts joined with no space (`"... FROM t" + "WHERE ..."`).

- **Labels:** bug, persistence
- **Why it is on:** The statement fails on the path that uses the fragment, often an optional filter. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** The query text `...AND group_id LIKE...` has a comparison operator with no operand after it, so the statement fails on the path that uses this fragment. Add a bind placeholder or the value.
- **Exception:** If this is intended, add `{"rule":"pmd/MalformedQueryText","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/query-text-that-is-malformed-once-joined.md), [TypeScript and JavaScript counterpart `nitpicker/no-malformed-query-text`](typescript-nitpicker.md#eslint-nitpicker-no-malformed-query-text), [Python counterpart `malformed-query-text`](python-nitpicker.md#python-rules-malformed-query-text), [Go counterpart `go-rules/malformed-query-text`](go-nitpicker.md#go-rules-malformed-query-text)

<a id="pmd-maxvalueoverflow"></a>

### `pmd/MaxValueOverflow`

An integer `+`, `*` or `+=` with an operand that can hold `Integer.MAX_VALUE` or `Long.MAX_VALUE` (a constant, field or local initialised to it, a parameter a call passes it or defaults to it), whose result is an index, length, bound, `Math.min` argument or compared.

- **Labels:** bug
- **Why it is on:** A "no limit" value overflows as soon as it is added to something, and the negative result goes on as an index or bound. Nitpicker reads the sources of every module for it and prints it as a PMD rule, like the other cross-file rules.
- **Allowed form:** `<width>` can hold Integer.MAX_VALUE (a "no limit" value), so `<start> + <width>` overflows to a negative number that is then used as an index, length, bound or comparison. Compare without adding (`width >= length - start`), widen first (`(long) start + width`), use `Math.addExact`, or check the sentinel before the arithmetic (`if (<width> == Integer.MAX_VALUE) ...`).
- **Exception:** If this is intended, add `{"rule":"pmd/MaxValueOverflow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/sums-that-overflow-a-maximum-value.md), [Go counterpart `go-rules/max-value-overflow`](go-nitpicker.md#go-rules-max-value-overflow)

<a id="pmd-mutatingmethodindomain"></a>

### `pmd/MutatingMethodInDomain`

In a class of a `domain` package, a mutating call (`add`, `remove`, `put`, `clear`, `sort`, `set` and the other mutators of `java.util` collections, Kotlin `MutableList` and friends, or a setter of `Date`, `Calendar` or `BitSet`) on a parameter the method did not create.

- **Labels:** maintainability
- **Why it is on:** Domain code builds new values instead of changing the ones it is given, so a caller never finds its list, map or date changed by a call. Nitpicker reads the sources of every module for it and prints it as a PMD rule. A collection created and filled in the same function is allowed.
- **Allowed form:** Domain code does not change a value it was given, and `items.add(...)` changes the `List` parameter `items`; leave it as it is and build a new one instead: `List.copyOf(x)`, `Stream.toList()` or a new `ArrayList<>(x)` filled before it is returned. A collection created and filled in the same function is allowed.
- **Exception:** If this is intended, add `{"rule":"pmd/MutatingMethodInDomain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/mutating-methods-in-domain-code.md), [TypeScript and JavaScript counterpart `nitpicker/no-mutating-method-in-domain`](typescript-nitpicker.md#eslint-nitpicker-no-mutating-method-in-domain), [Python counterpart `mutating-method-in-domain`](python-nitpicker.md#python-rules-mutating-method-in-domain), [Go counterpart `go-rules/mutating-method-in-domain`](go-nitpicker.md#go-rules-mutating-method-in-domain)

<a id="pmd-nanonlyguard"></a>

### `pmd/NanOnlyGuard`

`Double.isNaN(x)`, `Float.isNaN(x)` or `x.isNaN()` on a local assigned from `Double.parseDouble`, `Double.valueOf`, `Float.parseFloat`, `toDoubleOrNull` or `toFloatOrNull`, in a method that has no `isFinite` or `isInfinite` call, no infinity constant and no relational comparison of that local.

- **Labels:** bug
- **Why it is on:** `Infinity` and `-Infinity` pass an `isNaN` check, and a text such as "Infinity" or "1e999" parses to them, so the value goes on as a limit or an amount. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** Check `Double.isFinite(x)` (Kotlin `x.isFinite()`), which rejects NaN and both infinities.
- **Exception:** If this is intended, add `{"rule":"pmd/NanOnlyGuard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/nan-only-checks-on-parsed-numbers.md), [TypeScript and JavaScript counterpart `nitpicker/no-nan-only-check`](typescript-nitpicker.md#eslint-nitpicker-no-nan-only-check), [Python counterpart `nan-only-guard`](python-nitpicker.md#python-rules-nan-only-guard), [Go counterpart `go-rules/nan-only-guard`](go-nitpicker.md#go-rules-nan-only-guard)

<a id="pmd-negativecountargument"></a>

### `pmd/NegativeCountArgument`

`repeat`, `copyOf`, `new ArrayList<>(n)` (Kotlin also `take`, `takeLast`, `drop`, `dropLast`, `List(n)`) called with a count that is a subtraction of two non-constants, directly or through a local, with no `Math.max`, `coerceAtLeast` or `coerceIn` and no earlier comparison of the two sides.

- **Labels:** bug
- **Why it is on:** A negative count throws `IllegalArgumentException` (or `NegativeArraySizeException`) as soon as the right side is the larger one. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** Clamp the count with `Math.max(0, ...)` (Kotlin `coerceAtLeast(0)`), or guard it with a comparison first.
- **Exception:** If this is intended, add `{"rule":"pmd/NegativeCountArgument","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/counts-computed-by-subtraction.md), [TypeScript and JavaScript counterpart `nitpicker/no-negative-count`](typescript-nitpicker.md#eslint-nitpicker-no-negative-count), [Go counterpart `go-rules/negative-count`](go-nitpicker.md#go-rules-negative-count)

<a id="pmd-nullablereturnuse"></a>

### `pmd/NullableReturnUse`

The result of a project method that can return `null` (a `return null;` that other callers check, a local that stays `null` on some path, a Javadoc `@return` that says so, or a result most other callers check) dereferenced, unboxed, iterated, switched on or passed to a project method that dereferences it, with no null check before the use.

- **Labels:** bug
- **Why it is on:** NullAway needs an `@Nullable` annotation to know the method can return `null` and SpotBugs only follows nulls inside one method, so the caller throws a `NullPointerException` on the path where the method returns `null` (three Defects4J bugs have this shape). Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** `<Owner>.<method>` can return `null`, and `<value>` is dereferenced here without a null check, which throws NullPointerException on that path; add `if (<value> == null) return ...;` or annotate the method `@Nullable` and handle it. If the caller knows from context that the value is set, add `Objects.requireNonNull(<value>, "why")` to document it.
- **Exception:** If this is intended, add `{"rule":"pmd/NullableReturnUse","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/results-of-methods-that-can-return-null.md)

<a id="pmd-nullbranchfallthrough"></a>

### `pmd/NullBranchFallThrough`

An `if (x == null)` with no `else` whose branch does something (a call, an append, a log, an assignment to another variable) and does not leave, followed in the same block by a dereference of `x`, unboxing, iteration, `x!!` or the same call with `x`.

- **Labels:** bug
- **Why it is on:** On the null path the later use throws a `NullPointerException`, or the value is handled twice (the Defects4J jackson-databind `serializeAsColumn` bug writes `null` and then goes on). Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** The null branch handles `<value>` and then falls through to code that uses `<value>`; add `return` (or an `else`) so the null case is handled once.
- **Exception:** If this is intended, add `{"rule":"pmd/NullBranchFallThrough","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/null-branches-that-fall-through.md), [TypeScript and JavaScript counterpart `nitpicker/no-null-branch-fall-through`](typescript-nitpicker.md#eslint-nitpicker-no-null-branch-fall-through), [Python counterpart `null-branch-fall-through`](python-nitpicker.md#python-rules-null-branch-fall-through), [Go counterpart `go-rules/nil-branch-fall-through`](go-nitpicker.md#go-rules-nil-branch-fall-through)

<a id="pmd-patterntranslation"></a>

### `pmd/PatternTranslation`

A chain of two or more `replace`, `replaceAll` or `replaceFirst` calls on one value whose replacements are regex tokens (`.*`, `[^/]*`, `.`) that reaches `Pattern.compile`, `Regex` or `toRegex`, or are `LIKE` tokens (`%` and `_`), with no `Pattern.quote`, `Regex.escape` or escaping replace first.

- **Labels:** bug, security
- **Why it is on:** A configured glob or pattern with a `.`, `$`, `+` or `%` in it then means something else in the target language: an allow-list widens, a table name breaks the regex, a `%` becomes a wildcard. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** `<value>` is turned into a regular expression by `replace` calls that leave the target's metacharacters unescaped, so a `.`, `$` or `%` in it changes what matches: escape the value first (`Pattern.quote(value)` or `Regex.escape(value)`) and restore the wildcards from their escaped form, or tokenise the pattern and map each token.
- **Exception:** If this is intended, add `{"rule":"pmd/PatternTranslation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/patterns-translated-without-escaping.md), [TypeScript and JavaScript counterpart `nitpicker/no-unescaped-pattern-translation`](typescript-nitpicker.md#eslint-nitpicker-no-unescaped-pattern-translation), [Python counterpart `pattern-translation`](python-nitpicker.md#python-rules-pattern-translation), [Go counterpart `go-rules/pattern-translation`](go-nitpicker.md#go-rules-pattern-translation)

<a id="pmd-placeholderimplementation"></a>

### `pmd/PlaceholderImplementation`

In main sources: a comment that calls the code a stand-in for the real work ("in a real application ...", "simulate the API call", "placeholder implementation", "replace with the real ...", "mock data for now"), on or right above a statement that is one by its shape: a `return` of a literal or an empty collection that is not the first statement of an `if`, loop or other block, a bare `Thread.sleep`, an assignment whose value is one plain name, or a method body that holds only the comment.

- **Labels:** bug
- **Why it is on:** The stand-in compiles and a demo works, so it reaches production: a fixed delay instead of a request, a constant instead of a query, an amount that is never converted.
- **Allowed form:** The comment calls this code a stand-in for the real work, and the code is one: it returns a fixed value, only sleeps, passes a value on unchanged or does nothing. Do the real work, or throw `UnsupportedOperationException`, so that no caller takes the stand-in for a result. Deleting the comment alone leaves the stand-in in place.
- **Exception:** If this is intended, add `{"rule":"pmd/PlaceholderImplementation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-preconditionmessagenamesothervalue"></a>

### `pmd/PreconditionMessageNamesOtherValue`

A precondition (`Assert.notNull`, `Objects.requireNonNull`, `Preconditions.checkState`, Kotlin `requireNotNull` and `require`) whose message starts with the name of another parameter or local, such as `Assert.notNull(timeToLive, "timeUnit must not be null")`.

- **Labels:** bug
- **Why it is on:** The failure points at the wrong argument, or the value the message names goes through unchecked. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** The check is on `<value>` but its message names `<name>`, so a failure points at the wrong value. Check `<name>`, or change the message to name `<value>`.
- **Exception:** If this is intended, add `{"rule":"pmd/PreconditionMessageNamesOtherValue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/preconditions-whose-message-names-another-value.md), [TypeScript and JavaScript counterpart `nitpicker/no-mismatched-precondition-message`](typescript-nitpicker.md#eslint-nitpicker-no-mismatched-precondition-message), [Python counterpart `precondition-message-names-other-value`](python-nitpicker.md#python-rules-precondition-message-names-other-value), [Go counterpart `go-rules/precondition-message-names-other-value`](go-nitpicker.md#go-rules-precondition-message-names-other-value)

<a id="pmd-selfrecursion"></a>

### `pmd/SelfRecursion`

A method or function that calls itself, or two or more functions of one file that call each other, where the call has the same name and number of arguments. Overloads that delegate to each other, a call on another receiver and a call inside a scheduled callback are not reported.

- **Labels:** reliability, maintainability
- **Why it is on:** Recursion over input of unknown depth overflows the stack. Error Prone `InfiniteRecursion` reports only the case that never stops; a retry, a tree walk or a flattening that recurses is a loop over attempt numbers or a worklist.
- **Allowed form:** `<function>` calls itself. Retry or poll: loop over attempt numbers. Tree walk (directories, AST, JSON): loop over a worklist, a `Deque` or `List` that each step adds the node's children to. Flat data: a stream with `map` or `flatMap`, or a loop. An exception fits only when the recursion is bounded and deliberate.
- **Exception:** If this is intended, add `{"rule":"pmd/SelfRecursion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/self-recursion.md), [TypeScript and JavaScript counterpart `nitpicker/no-self-recursion`](typescript-nitpicker.md#eslint-nitpicker-no-self-recursion), [Python counterpart `self-recursion`](python-nitpicker.md#python-rules-self-recursion), [Go counterpart `go-rules/self-recursion`](go-nitpicker.md#go-rules-self-recursion)

<a id="pmd-springcontextpermockset"></a>

### `pmd/SpringContextPerMockSet`

A `@SpringBootTest` class whose configuration equals that of other test classes of the module except for its set of `@MockBean`, `@MockitoBean`, `@SpyBean` and `@MockitoSpyBean` fields, when the classes with that configuration have three or more distinct sets. One class of every set but the largest is reported, as a descriptive finding that never fails the gate. Classes with `@DirtiesContext`, a nested configuration, `@DynamicPropertySource` or a superclass outside the module are left out.

- **Labels:** tests, performance, spring
- **Why it is on:** Spring caches the application context by configuration, and the set of mock beans is part of the key, so each of these classes starts the whole application again. In a suite with many of them the context starts are most of the run time. Nitpicker reads the test sources of every module for it and prints it as a PMD rule.
- **Allowed form:** This test class starts its own application context. Its configuration is the same as that of 4 other test classes of the module (\<TestClass> is one) except for its mock beans (the mock beans @MockBean \<Type>), and every distinct set of @MockBean, @MockitoBean, @SpyBean and @MockitoSpyBean fields is a separate entry in Spring's context cache, so these classes start 3 contexts between them. Declare the mocks in a base class or @TestConfiguration that all of them share, or test this class without the whole context: a slice such as @WebMvcTest or a unit test that creates the class with new.
- **Exception:** If this is intended, add `{"rule":"pmd/SpringContextPerMockSet","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/spring-test-contexts.md)

<a id="pmd-todowithoutissue"></a>

### `pmd/TodoWithoutIssue`

A `TODO`, `FIXME`, `XXX`, `HACK` or `STOPSHIP` comment in a Java source with no issue reference.

- **Labels:** maintainability
- **Why it is on:** A task marker without an issue is never picked up, so it stays in the code for good.
- **Allowed form:** A TODO or FIXME needs an issue reference: write `TODO(#123): ...` or `TODO PROJ-123: ...`, or do the work now.
- **Exception:** If this is intended, add `{"rule":"pmd/TodoWithoutIssue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="pmd-uncheckedresponsebody"></a>

### `pmd/UncheckedResponseBody`

A JDK `HttpClient` (`send` with `BodyHandlers`) or OkHttp (`newCall(...).execute()`) response whose `body()` is passed to a JSON parser (`readValue`, `readTree`, `fromJson`, `parseString`, `decodeFromString`, `JSONObject`) before `statusCode()`, `isSuccessful` or any other member of the response is read.

- **Labels:** bug
- **Why it is on:** An error status from a proxy, gateway or CDN usually carries an HTML or empty body, so the parser throws an opaque error and the real status is lost. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** Check `statusCode()` (or `isSuccessful`) before the body is parsed, and throw with the status and body text.
- **Exception:** If this is intended, add `{"rule":"pmd/UncheckedResponseBody","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/response-bodies-parsed-before-the-status-is-checked.md), [TypeScript and JavaScript counterpart `nitpicker/no-unchecked-response-json`](typescript-nitpicker.md#eslint-nitpicker-no-unchecked-response-json), [Python counterpart `unchecked-response-json`](python-nitpicker.md#python-rules-unchecked-response-json), [Go counterpart `go-rules/unchecked-response-json`](go-nitpicker.md#go-rules-unchecked-response-json), [Rust counterpart `no-unchecked-response-json`](rust-nitpicker.md#rust-rules-no-unchecked-response-json)

<a id="pmd-unescapedhtmlvalue"></a>

### `pmd/UnescapedHtmlValue`

A string literal holding an HTML tag that is concatenated, templated (`${value}` in Kotlin) or formatted (`%s`) with a value that is not a literal, a number or the result of an escape call.

- **Labels:** bug, security
- **Why it is on:** A `<`, `&` or quote in a name, a title or a message breaks the markup or injects a tag into a page, an email or a rendered report. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** The value `<value>` is put into an HTML string as it is, so a `<`, `&` or quote in it breaks the markup or injects a tag. Escape it first (`HtmlUtils.htmlEscape`, `StringEscapeUtils.escapeHtml4`, `Encode.forHtml`, Kotlin `kotlinx.html`), or build the page with a template engine that escapes.
- **Exception:** If this is intended, add `{"rule":"pmd/UnescapedHtmlValue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/html-built-from-unescaped-values.md), [TypeScript and JavaScript counterpart `nitpicker/no-unescaped-html-interpolation`](typescript-nitpicker.md#eslint-nitpicker-no-unescaped-html-interpolation), [Python counterpart `unescaped-html-value`](python-nitpicker.md#python-rules-unescaped-html-value), [Go counterpart `go-rules/unescaped-html-value`](go-nitpicker.md#go-rules-unescaped-html-value)

<a id="pmd-uninjectabledelay"></a>

### `pmd/UninjectableDelay`

In production code, `Thread.sleep`, `TimeUnit.X.sleep`, Kotlin `delay` or a `schedule` call that waits a `static final` or top-level `const` of 500 ms or more, inside a public method, constructor or function with no parameter that can carry the delay.

- **Labels:** tests, maintainability
- **Why it is on:** A test of that code has to wait the full delay out or fake the clock. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** \<timer> waits \<NAME> (\<ms> ms), a constant that public "\<function>" cannot override, so a test must wait it out or fake the clock. Accept the delay as a constructor or method parameter (or a field the constructor sets) that defaults to \<NAME>. An exception fits only when the delay is deliberately fixed.
- **Exception:** If this is intended, add `{"rule":"pmd/UninjectableDelay","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/delays-that-tests-cannot-override.md), [TypeScript and JavaScript counterpart `nitpicker/no-uninjectable-delay`](typescript-nitpicker.md#eslint-nitpicker-no-uninjectable-delay), [Python counterpart `uninjectable-delay`](python-nitpicker.md#python-rules-uninjectable-delay), [Go counterpart `go-rules/uninjectable-delay`](go-nitpicker.md#go-rules-uninjectable-delay)

<a id="pmd-unpagedlisting"></a>

### `pmd/UnpagedListing`

A `listObjectsV2` or `listObjects` call of the AWS, Aliyun or Tencent SDK in a method that never reads a page marker (`isTruncated`, `nextContinuationToken`, `getNextMarker`) and sets no `maxKeys(1)`, or a Jedis `ftSearch(index, query)` with no `limit` and no loop.

- **Labels:** bug
- **Why it is on:** The API returns one page (1000 keys, or 10 search documents), and the rest is silently ignored. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** An object-store listing call returns one page (1000 keys) and the rest is ignored. Use the paginator (`listObjectsV2Paginator(request)`), or loop on `isTruncated()` and `nextContinuationToken()`. An existence check sets `maxKeys(1)`.
- **Exception:** If this is intended, add `{"rule":"pmd/UnpagedListing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/object-store-and-search-listings-read-once.md), [TypeScript and JavaScript counterpart `nitpicker/no-unpaged-listing`](typescript-nitpicker.md#eslint-nitpicker-no-unpaged-listing), [Python counterpart `unpaged-listing`](python-nitpicker.md#python-rules-unpaged-listing), [Go counterpart `go-rules/unpaged-listing`](go-nitpicker.md#go-rules-unpaged-listing)

<a id="pmd-untestedroundtrip"></a>

### `pmd/UntestedRoundTrip`

Two public methods of one main-source class or file that turn values into each other (`toJson`/`fromJson`, `encode`/`decode`), with no test that calls both.

- **Labels:** tests
- **Why it is on:** A field that one half drops or garbles passes every test that checks each half alone. Nitpicker computes it over the sources of every module and prints it as a PMD rule, like the other test honesty rules.
- **Allowed form:** \<Owner>.\<encode> and \<Owner>.\<decode> turn values into each other, and no test runs one on the output of the other, so a field that one of them drops or garbles goes unnoticed. Add a test that calls both on the same value: assertEquals(value, \<Owner>.\<decode>(\<Owner>.\<encode>(value))), with values that need escaping or mapping (quotes, newlines, non-ASCII, empty and absent fields).
- **Exception:** If this is intended, add `{"rule":"pmd/UntestedRoundTrip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/round-trip-tests.md)

<a id="pmd-wallclockelapsed"></a>

### `pmd/WallClockElapsed`

A local assigned from a wall-clock read (`System.currentTimeMillis()`, `Instant.now()`, `LocalDateTime.now()`, `clock.instant()`, `clock.millis()`) whose every use is a subtraction from another wall-clock read (or `Duration.between` with one), when the difference is compared with a limit or passed to a `record`, `observe` or `timing` call.

- **Labels:** bug
- **Why it is on:** The wall clock jumps with NTP corrections, manual changes and VM pauses, so the duration comes out negative or huge and a timeout fires early or never. A monotonic clock reads `System.nanoTime()` and does not move backwards. Nitpicker reads the sources of every module for it and prints it as a PMD rule.
- **Allowed form:** Read `System.nanoTime()` (Kotlin `TimeSource.Monotonic.markNow()`) for both ends, or use a `Stopwatch` or a Micrometer `Timer.Sample`.
- **Exception:** If this is intended, add `{"rule":"pmd/WallClockElapsed","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java preset guide](../java-preset/elapsed-time-measured-with-the-wall-clock.md), [TypeScript and JavaScript counterpart `nitpicker/no-wall-clock-elapsed`](typescript-nitpicker.md#eslint-nitpicker-no-wall-clock-elapsed), [Python counterpart `wall-clock-elapsed`](python-nitpicker.md#python-rules-wall-clock-elapsed), [Go counterpart `go-rules/wall-clock-elapsed`](go-nitpicker.md#go-rules-wall-clock-elapsed)

<a id="spotbugs-inlinesuppression"></a>

### `spotbugs/InlineSuppression`

An inline suppression of spotbugs in a Java source.

- **Labels:** maintainability
- **Why it is on:** A suppression annotation hides a finding from the report, so a source scan reports every one.
- **Allowed form:** Do not silence SpotBugs inline: fix the bug.
- **Exception:** If this is intended, add `{"rule":"spotbugs/InlineSuppression","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="spring-active-profile"></a>

### `spring/active-profile`

`spring.profiles.active` or `spring.profiles.include` with a literal value in the main (profile-less) document, one finding per line.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/active-profile`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/active-profile","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.profiles.active`: Set SPRING_PROFILES_ACTIVE in each deployment instead, or spring.profiles.default for a fallback that a deployment can override. spring.profiles.active in the packaged main file turns those profiles on in every environment.
  - `spring.profiles.include`: Name them in a spring.profiles.group entry instead, and activate that group with SPRING_PROFILES_ACTIVE in each deployment. spring.profiles.include in the packaged main file turns those profiles on in every environment.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-actuator-exposure"></a>

### `spring/actuator-exposure`

`management.endpoints.web.exposure.include` containing `*` or a sensitive endpoint (below); `management.endpoints.access.default=unrestricted`; `management.endpoint.shutdown.access=unrestricted`; `management.endpoint.heapdump.access` `read-only` or `unrestricted`; `management.endpoint.shutdown.enabled` or `management.endpoints.enabled-by-default` true.

- **Labels:** security, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/actuator-exposure`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/actuator-exposure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `management.endpoints.web.exposure.include`: List only the actuator endpoints you need in management.endpoints.web.exposure.include, for example health,info; \* exposes every endpoint.
  - `management.endpoints.access.default`: Leave management.endpoints.access.default unset, or set it to read-only, and open single endpoints with management.endpoint.\<id>.access; unrestricted also opens the shutdown and heapdump endpoints.
  - `management.endpoint.heapdump.access`: Set management.endpoint.heapdump.access to none, or remove it; unrestricted lets callers stop the application or download its memory.
  - `management.endpoint.shutdown.enabled`: Remove management.endpoint.shutdown.enabled=true; it turns the shutdown endpoint on.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-datasource-without-timeout"></a>

### `spring/datasource-without-timeout`

`spring.datasource.url` or `spring.datasource.hikari.jdbc-url` naming a database server (an H2, HSQLDB, Derby, SQLite or Testcontainers `jdbc:tc:` URL is skipped) while no live profile sets a non-zero query deadline: `spring.jpa.properties.jakarta.persistence.query.timeout` (or `javax`), `spring.transaction.default-timeout`, `spring.jdbc.template.query-timeout`, `spring.datasource.dbcp2.default-query-timeout`, a Hikari `data-source-properties.socketTimeout` or `oracle.jdbc.ReadTimeout`, a Hikari `data-source-properties.options` or `connection-init-sql` or a Tomcat pool `connection-properties` or `init-sql` that sets `statement_timeout`, `max_execution_time`, `socketTimeout` or `queryTimeout`, or a URL that carries one of them; one deadline in any live profile covers every URL; a zero, `-1` or `PT0S` value sets no limit; a DataSource built in code is left out; one finding per URL line.

- **Labels:** reliability, spring, persistence
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Exception:** If this is intended, add `{"rule":"spring/datasource-without-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.datasource.url`: Set a deadline for database queries, such as spring.jpa.properties.jakarta.persistence.query.timeout=30000 or socketTimeout in the JDBC URL; without one a stuck query holds its request and pool connection for good.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-ddl-auto"></a>

### `spring/ddl-auto`

`spring.jpa.hibernate.ddl-auto` or `spring.jpa.properties.hibernate.hbm2ddl.auto` other than `none`/`validate`, or `spring.jpa.generate-ddl` true.

- **Labels:** reliability, spring, persistence
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/ddl-auto`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/ddl-auto","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.jpa.hibernate.ddl-auto`: Manage the schema with Flyway or Liquibase and set spring.jpa.hibernate.ddl-auto to none or validate; other modes let Hibernate change the schema.
  - `spring.jpa.generate-ddl`: Manage the schema with Flyway or Liquibase and keep spring.jpa.generate-ddl false; true lets Hibernate change the schema.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-error-details"></a>

### `spring/error-details`

`server.error.include-stacktrace`, `include-message` or `include-binding-errors` set to `always` or `on-param`; `include-exception` true; also as a placeholder default (`${X:always}`).

- **Labels:** security, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/error-details`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/error-details","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `server.error.include-stacktrace`: Set server.error.include-stacktrace=never; other values send stack traces to clients.
  - `server.error.include-message`: Set server.error.include-message=never and return a fixed ProblemDetail from a @RestControllerAdvice; other values send exception messages to clients.
  - `server.error.include-binding-errors`: Set server.error.include-binding-errors=never and report field errors from a @RestControllerAdvice; other values send rejected values to clients.
  - `server.error.include-exception`: Set server.error.include-exception=false; true sends exception class names to clients.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-literal-secret"></a>

### `spring/literal-secret`

A literal value under a key whose last segment is, or ends in a separate word that is, a secret word (below).

- **Labels:** security, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/literal-secret`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/literal-secret","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.datasource.password`: Set SPRING_DATASOURCE_PASSWORD in the environment, or read it from a secret store, and remove the literal secret from spring.datasource.password.
  - `spring.datasource.url`: Supply the credential in spring.datasource.url from the environment, for example through a placeholder without a default, and take it out of the URL.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-missing-enable"></a>

### `spring/missing-enable`

`@Scheduled`, `@Async`, the cache annotations, `@PreAuthorize` and friends, or `@Retryable` used in Java or Kotlin while no main class has the matching `@Enable...` and no XML `annotation-driven` element enables it.

- **Labels:** bug, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** An annotation such as `@Scheduled` or `@Async` does nothing until the matching `@Enable...` is present, and Spring raises no error when it is missing.
- **Fix:** With `nitpicker --fix --rule spring/missing-enable`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/missing-enable","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `enable-scheduling`: Add @EnableScheduling to one @Configuration class; without it @Scheduled does nothing.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-open-in-view"></a>

### `spring/open-in-view`

JPA in the main sources (`jakarta.persistence` or `javax.persistence` import), a JPA provider on the module's classpath (Hibernate, Spring Data JPA, EclipseLink or OpenJPA; an unknown classpath counts) and `spring.jpa.open-in-view` unset, or true.

- **Labels:** performance, spring, persistence
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/open-in-view`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/open-in-view","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.jpa.open-in-view`: Set spring.jpa.open-in-view=false. Spring Boot enables open-in-view by default, which holds a database connection through view rendering and hides N+1 queries.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-risky-startup-flags"></a>

### `spring/risky-startup-flags`

`spring.main.allow-circular-references`, `allow-bean-definition-overriding` or `lazy-initialization` true.

- **Labels:** maintainability, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/risky-startup-flags`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/risky-startup-flags","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.main.allow-circular-references`: Remove spring.main.allow-circular-references=true and restructure the beans; the flag hides wiring problems instead of fixing them.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-unbound-property"></a>

### `spring/unbound-property`

A key in an `application*` file (main or test resources) or a test override (`@SpringBootTest` and slice `properties`, `@TestPropertySource(properties)`, `TestPropertyValues`, `withPropertyValues`, `DynamicPropertyRegistry.add`) that binds to no known property, under a group that is described; see below.

- **Labels:** bug, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Spring ignores a key that binds to no property, so a misspelled or removed setting silently never takes effect.
- **Exception:** If this is intended, add `{"rule":"spring/unbound-property","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.datasource.user`: spring.datasource.user binds to no property, so Spring ignores it; did you mean spring.datasource.username? Declare a key that code reads by name in META-INF/additional-spring-configuration-metadata.json.
  - `spring.redis.host`: spring.redis.host was removed from Spring Boot and binds to nothing; use spring.data.redis.host.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-unsafe-diagnostics"></a>

### `spring/unsafe-diagnostics`

`spring.jpa.show-sql` or `spring.jpa.properties.hibernate.show_sql` true; Hibernate bind logging (`org.hibernate.orm.jdbc.bind`, `orm.jdbc.extract`, `type.descriptor.sql`, any parent such as `org.hibernate.type`, and `root`) at TRACE or ALL; `management.endpoint.env.show-values`, `configprops.show-values`, `health.show-details` or `health.show-components` `always`; `spring.h2.console.enabled` or `settings.web-allow-others` true; also as a placeholder default (`${SHOW_SQL:true}`).

- **Labels:** security, spring, persistence
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** Nitpicker reads the Spring configuration files of a Spring project (`application.properties`, `application.yml` and their profile variants) for settings that are unsafe outside a test or local profile.
- **Fix:** With `nitpicker --fix --rule spring/unsafe-diagnostics`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spring/unsafe-diagnostics","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `spring.jpa.show-sql`: Log SQL with the logging.level.org.hibernate.SQL logger in a local profile and remove spring.jpa.show-sql=true, which prints SQL to standard output, outside logging.
  - `logging.level.org.hibernate.orm.jdbc.bind`: Leave logging.level.org.hibernate.orm.jdbc.bind at its default level; trace logs bound SQL values, including passwords and personal data.
  - `spring.h2.console.enabled`: Enable spring.h2.console.enabled only in a local profile; it opens the H2 web console.
  - `management.endpoint.env.show-values`: Set management.endpoint.env.show-values to when-authorized or never; always serves internals to every caller.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="spring-untrimmed-request-text"></a>

### `spring/untrimmed-request-text`

A `@RequestParam String`, or a field of a form object or `@RequestBody` (`owner.getLastName()`), given untrimmed to a finder named `...StartingWith`, `Containing`, `Like`, `IgnoreCase` or `Equals` or a plain `findBy<Field>` (not an id, uuid, token, code, status or type field), a `setParameter`, `like`, `equal` or `addValue` call, or a `JdbcTemplate` query, directly or through a method of the same class; quiet when the handler trims it or a `StringTrimmerEditor` is registered in an `@InitBinder` of a `@ControllerAdvice` (one global trimmer; a controller's own `@InitBinder` clears only that controller); `@PathVariable` is not read.

- **Labels:** bug, spring
- **Scope:** A project with Spring on the compile classpath.
- **Why it is on:** A padded search text finds nothing; trim request text once.
- **Exception:** If this is intended, add `{"rule":"spring/untrimmed-request-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `find.owner`: Trim owner.getLastName() before the lookup: call strip() on it, or register one StringTrimmerEditor in an @InitBinder of a @ControllerAdvice so every handler gets trimmed text.
- **See also:** [Java preset guide](../java-preset/spring-configuration-files.md)

<a id="test-runtime-test-not-run"></a>

### `test-runtime/test-not-run`

A test class that no Test task or Failsafe execution runs.

- **Labels:** tests
- **Why it is on:** A test that never runs cannot fail, so it proves nothing.
- **Fix:** With `nitpicker --fix --rule test-runtime/test-not-run`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"test-runtime/test-not-run","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `Gradle`: Register a Test task for the \<sourceSet> source set (testClassesDirs = sourceSets.\<sourceSet>.output.classesDirs, classpath = sourceSets.\<sourceSet>.runtimeClasspath) so \<Test> runs: no test task runs that source set, so its tests never run.
  - `Maven`: Bind the integration-test and verify goals of maven-failsafe-plugin in this module so \<Test>IT runs: Surefire skips classes named IT\*, \*IT and \*ITCase, and Failsafe does not run here, so its tests never run.
- **See also:** [Java preset guide](../java-preset/tests-that-never-run.md)
