# Nitpicker checks

The checks nitpicker runs itself in every preset: function and file size, CRAP, coverage, mutation, duplicates, coupling, dead code, test runtime, repository hygiene and the policy checks on nitpicker.config.json. This page lists 88 rules. [All pages](README.md).

The guide for these rules: [spec/checks.md](../../spec/checks.md).

Unless an entry says otherwise:

- **Fix:** None: fix it by hand.

<a id="change-history-co-change"></a>

### `change-history/co-change`

Two folders of production code that changed together in most of the commits of the less-changed one, which the history check reads when `history.coChange` is on.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `change-history`
- **Why it is on:** Folders that keep changing together usually share knowledge that has no single owner, so every change has to touch both.
- **Allowed form:** This is correlation, not proof of coupling: if they share knowledge (a format, a constant, a schema) give it one owner, and if they only ever change as one unit, merge them.
- **Threshold:** two folders of production code that changed together in at least 5 of the last 300 commits and in at least 60% of the commits of the less-changed one (only edits of production code count, and commits of more than 30 files are ignored); opt-in with `history.coChange`, never fails
- **Exception:** If this is intended, add `{"rule":"co-change","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coding-standards-baseline-expansion"></a>

### `coding-standards/baseline-expansion`

A change raises an allowance in the legacy baseline (`nitpicker.legacy.json`).

- **Labels:** maintainability
- **Printed as:** `coding-standards/baseline-expansion`, `java/baseline-expansion`, `kotlin/baseline-expansion` and `python/baseline-expansion`
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `coding-standards` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** The baseline records old problems so that they can shrink; raising it would hide new ones.
- **Allowed form:** Fix the new sites instead of baselining them.
- **Exception:** It has no exception: fix the sites instead of raising the allowance of the legacy inventory.

<a id="coding-standards-callback-protocol-rule"></a>

### `coding-standards/callback-protocol/<rule>`

A callback breaks its protocol: `source-loader-does-not-merge-published-state`, `publication-owner-does-not-commit-external-state` or `correlated-callback-declares-correlation-input`.

- **Labels:** bug
- **Printed as:** `coding-standards/callback-protocol/<rule>`
- **For example:** `coding-standards/callback-protocol/source-loader-does-not-merge-published-state`
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `coding-standards`
- **Why it is on:** Callbacks that belong together keep one owner for the state they publish and declare the input that correlates them. No contract is declared by default, so the rules report only where a callback contract is configured.
- **Allowed form:** Commit published state in its owner, read only bounded metadata or independent upstream snapshots in a loader, and declare the correlation input in the options.
- **Exception:** If this is intended, add `{"rule":"callback-protocol/<rule>","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coding-standards-doc-comment-content"></a>

### `coding-standards/doc-comment-content`

A doc comment that only restates its declaration name, or whose description is longer than the limit.

- **Labels:** style
- **Printed as:** `coding-standards/doc-comment-content` and `facts/doc-comment-content`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coding-standards` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A comment that repeats the name adds noise; a long one belongs in names and types.
- **Fix:** None in TypeScript and JavaScript, automatic in Java and Kotlin, with `nitpicker --fix --rule coding-standards/doc-comment-content` in Python.
- **Threshold:** a doc comment or docstring that only restates its declaration name (a tag or section with text, such as `@param id the account` or `Args:`, says more), or a description longer than 10 lines for members or 20 for types, lists, tags, sections and code examples not counted, reported as descriptive (a Go `Deprecated:` paragraph or code block says more; TypeScript and JavaScript report it as `nitpicker/no-comments`)
- **Exception:** If this is intended, add `{"rule":"doc-comment-content","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the TypeScript and JavaScript presets: If this is intended, add `{"rule":"nitpicker/no-comments","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `restatingDocComment`: This doc comment only restates \<name>. ⟦Delete it, or say what the name cannot: a unit, a limit, an edge case or why.⟧
  - `longDocComment`: This doc comment's description is \<lines> lines (limit \<limit>). ⟦Keep the non-obvious point, a unit, a limit or an edge case, and put the rest in names and types.⟧

<a id="coding-standards-public-contract-production-use"></a>

### `coding-standards/public-contract-production-use`

A method of an exported interface that a production class implements, which no production code outside the implementations uses.

- **Labels:** simplification, maintainability
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `coding-standards`
- **Why it is on:** A contract method that production code never calls is dead surface that every implementation has to carry.
- **Allowed form:** Remove the method from the interface, or call it from production code.
- **Exception:** If this is intended, add `{"rule":"public-contract-production-use","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coding-standards-runtime-boundary-rule"></a>

### `coding-standards/runtime-boundary/<rule>`

A module breaks the runtime boundary of its role: `forbidden-runtime-dependency`, `forbidden-runtime-call` or `unresolved-runtime-dependency`.

- **Labels:** maintainability
- **Printed as:** `coding-standards/runtime-boundary/<rule>`
- **For example:** `coding-standards/runtime-boundary/forbidden-runtime-call`
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `coding-standards`
- **Why it is on:** Module roles keep the runtime dependencies and side effects of each layer in one direction. No role is declared by default, so the rules report only where a role is configured.
- **Allowed form:** Depend on the allowed module, move the call to a module whose role may make it, and write the specifier of a dynamic import as a string literal.
- **Exception:** If this is intended, add `{"rule":"runtime-boundary/<rule>","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coupling-domain-imports-adapter"></a>

### `coupling/domain-imports-adapter`

Domain code that uses a project class in an adapter or infrastructure package.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Domain rules that do I/O or depend on infrastructure cannot be tested or reused without that infrastructure, and the infrastructure cannot change without them.
- **Allowed form:** Declare a port (an interface) in the domain and let the adapter implement it.
- **Exception:** If this is intended, add `{"rule":"domain-imports-adapter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"coupling/domain-imports-adapter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"domain-imports-adapter","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coupling-domain-imports-client"></a>

### `coupling/domain-imports-client`

Domain code that uses a database, HTTP or messaging client.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Domain rules that do I/O or depend on infrastructure cannot be tested or reused without that infrastructure, and the infrastructure cannot change without them.
- **Allowed form:** Move the client call into an adapter behind a port the domain declares.
- **Threshold:** domain code that uses a database, HTTP or messaging client: JDBC and `javax.sql`, JPA `EntityManager*`, `Query` and Hibernate sessions (not the mapping annotations), Spring `jdbc`, `r2dbc`, `web.client`, `web.reactive.function.client`, Spring Data templates and repository types, OkHttp, Apache HttpClient, Feign, Retrofit, Ktor client, Kafka, AMQP, JMS, Jedis, Lettuce, Redisson, the MongoDB, Cassandra and Elasticsearch drivers, jOOQ, Jdbi, MyBatis, the AWS SDK and Google Cloud data clients. Java and Kotlin: a production class in a package with a `domain` segment (and none of `adapter`, `adapters`, `infrastructure`, `infra`), from compiled class dependencies; TypeScript and JavaScript: dependency-cruiser `domain-does-not-import-network-or-database-clients`; Python: `io-in-domain`; Go: a production file in a folder with a `domain` segment (and none of the adapter segments), from its imports: `database/sql`, `net/http`, `net/rpc`, `net/smtp`, SQL drivers, sqlx, GORM, ent, Bun, the MongoDB, Redis, Kafka, AMQP, NATS, Elasticsearch and Cassandra clients, Resty, gRPC, the AWS and Google Cloud SDKs
- **Exception:** If this is intended, add `{"rule":"domain-imports-client","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"coupling/domain-imports-client","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"domain-imports-client","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coupling-domain-imports-framework-context"></a>

### `coupling/domain-imports-framework-context`

Domain code that looks collaborators up in the framework container.

- **Labels:** maintainability
- **Presets:** Java and Kotlin
- **Analyzers:** `java` (Java); `kotlin` (Kotlin)
- **Why it is on:** A domain that asks the container for its dependencies hides them and cannot run without the framework.
- **Allowed form:** Take the collaborator as a constructor parameter.
- **Exception:** If this is intended, add `{"rule":"domain-imports-framework-context","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"coupling/domain-imports-framework-context","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coupling-domain-imports-io"></a>

### `coupling/domain-imports-io`

Domain code that does file, network, thread or process work.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Domain rules that do I/O or depend on infrastructure cannot be tested or reused without that infrastructure, and the infrastructure cannot change without them.
- **Allowed form:** Do the I/O in an adapter behind a port the domain declares, and pass the result in.
- **Exception:** If this is intended, add `{"rule":"domain-imports-io","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"coupling/domain-imports-io","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"domain-imports-io","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coupling-domain-imports-logger"></a>

### `coupling/domain-imports-logger`

Domain code that uses a logger.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Logging from the domain ties its rules to a logging library and mixes reporting with decisions.
- **Allowed form:** Return the outcome, or raise a domain event, and log it in the calling layer.
- **Threshold:** domain code that uses a logger: SLF4J, `java.util.logging`, `System.Logger`, Log4j, Logback, Commons Logging, JBoss Logging, kotlin-logging. Java and Kotlin: a production class in a package with a `domain` segment (and none of `adapter`, `adapters`, `infrastructure`, `infra`), from compiled class dependencies; TypeScript and JavaScript: dependency-cruiser `domain-does-not-import-the-logger`; Python: `logger-in-domain`; Go: a production file in a folder with a `domain` segment (and none of the adapter segments), from its imports: `log`, `log/slog`, `log/syslog`, zap, logrus, zerolog, go-kit log, hclog, logr
- **Exception:** If this is intended, add `{"rule":"domain-imports-logger","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"coupling/domain-imports-logger","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"domain-imports-logger","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coupling-domain-imports-random"></a>

### `coupling/domain-imports-random`

Domain code that draws random values or ids.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Hidden randomness makes domain rules impossible to test exactly or to replay.
- **Allowed form:** Pass the id or a generator in from the caller.
- **Exception:** If this is intended, add `{"rule":"domain-imports-random","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"coupling/domain-imports-random","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"domain-imports-random","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coupling-domain-reaches-io"></a>

### `coupling/domain-reaches-io`

Domain code that uses a project helper outside the domain whose own dependencies reach I/O, a client or a logger.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A helper in between does not make the I/O go away; the domain still depends on it.
- **Allowed form:** Move the I/O behind a port the domain declares, or move the pure part of the helper into the domain.
- **Exception:** If this is intended, add `{"rule":"domain-reaches-io","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"coupling/domain-reaches-io","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"domain-reaches-io","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coupling-feature-cycle"></a>

### `coupling/feature-cycle`

A runtime import between two features that closes a cycle of features.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Features that depend on each other cannot be understood, changed or removed one at a time.
- **Allowed form:** Break the cycle: move the shared part to a shared root, or invert one dependency through an interface.
- **Exception:** If this is intended, add `{"rule":"feature-cycle","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coupling-feature-internal-import"></a>

### `coupling/feature-internal-import`

A production module outside a feature that imports a module behind the public face of that feature.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A feature that others reach into cannot change its internals without breaking them.
- **Allowed form:** Import the feature's public face (its index file or package `__init__`), or export what you need from it.
- **Exception:** If this is intended, add `{"rule":"feature-internal-import","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coupling-foreign-feature-persistence"></a>

### `coupling/foreign-feature-persistence`

A production module of one feature that uses a persistent entity or data access module of another feature, also through that feature's public face.

- **Labels:** maintainability, persistence
- **Printed as:** `coupling/foreign-feature-persistence` and `structure/foreign-feature-persistence`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A feature that writes or reads the tables of another one shares its schema, so neither can change its storage alone.
- **Allowed form:** Call a service the other feature exposes, or keep a read model of your own fed by that feature's events or queries.
- **Threshold:** a production module of one feature that uses a persistent entity or data access module of another feature, also through that feature's public face (re-exports are followed by name); TypeScript and JavaScript: a module importing a database client or ORM, or defining TypeORM, MikroORM, Sequelize, Mongoose or Drizzle tables, reported by the `structure` check; Python: a module importing a database driver or ORM session API, or defining Django, SQLAlchemy, SQLModel (`table=True`), Peewee, Tortoise or document models; Java and Kotlin: `@Entity`, `@MappedSuperclass`, Spring Data `@Document`, `@Table`, `@RedisHash`, `@Node`, Exposed tables and entities, `@Repository`, Spring Data repository interfaces, or a class using JDBC, JPA `EntityManager`, Hibernate sessions, Spring JDBC, R2DBC or Mongo templates, jOOQ or Jdbi; read models (`@Immutable`, `@Subselect`, `@View`, TypeORM `@ViewEntity`) are not persistence
- **Exception:** If this is intended, add `{"rule":"foreign-feature-persistence","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coupling-package-cycle"></a>

### `coupling/package-cycle`

Packages that depend on each other in a loop.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A cycle makes the packages impossible to change, test or release apart.
- **Allowed form:** Move the shared types down into a package both can use, or invert one dependency behind an interface.
- **Exception:** If this is intended, add `{"rule":"package-cycle","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"package-cycle","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coupling-shared-imports-feature"></a>

### `coupling/shared-imports-feature`

A production module under a shared root that imports a feature module.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Shared code that depends on one feature ties every other feature to it.
- **Allowed form:** Move the code into the feature, or move what it needs from the feature into the shared root.
- **Exception:** If this is intended, add `{"rule":"shared-imports-feature","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coupling-shared-used-by-one-feature"></a>

### `coupling/shared-used-by-one-feature`

A module under a shared root that exactly one feature reaches and nothing else uses.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** `shared` is for code several features use; code with one user belongs with it.
- **Allowed form:** \<path> is used only by feature \<feature>. ⟦Move it into \<directory>.⟧
- **Fix:** With `nitpicker --fix --rule coupling/shared-used-by-one-feature` in TypeScript and JavaScript, none in Java, Kotlin and Python.
- **Exception:** If this is intended, add `{"rule":"shared-used-by-one-feature","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="coupling-stability-direction"></a>

### `coupling/stability-direction`

A package that depends on a less stable package.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `coupling` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Stable code that depends on volatile code breaks whenever the volatile code changes (the Stable Dependencies Principle).
- **Allowed form:** Depend on an abstraction in a more stable package, or move the dependency inward. An import that exists only for the type checker is never the reported dependency.
- **Exception:** If this is intended, add `{"rule":"stability-direction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"stability-direction","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="coverage-changed-branch-coverage"></a>

### `coverage/changed-branch-coverage`

A branch the change added or touched with coverage below the minimum.

- **Labels:** tests
- **Printed as:** `coverage/changed-branch-coverage`, `jacoco/changed-branch-coverage` and `coverage-py/changed-branch-coverage`
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `coverage` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Only changed code is held to coverage, so a change cannot add code that no test exercises.
- **Allowed form:** Cover the branch with a test. When a branch cannot be reached from a test, accept it with an exception that names its function; it applies to that function only.
- **Threshold:** a changed branch with coverage below 95% (Rust on a stable toolchain: a line with code no test reaches, or a function no test runs)
- **Exception:** If this is intended, add `{"rule":"changed-branch-coverage","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="crap-crap-coverage-unknown"></a>

### `crap/crap-coverage-unknown`

A function with unknown coverage and so no CRAP score, because no test runs it.

- **Labels:** tests
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `crap` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A function no test runs cannot be scored, and is the riskiest kind.
- **Exception:** If this is intended, add `{"rule":"crap-coverage-unknown","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `crapCoverageUnknown`: \<name> has unknown coverage and no CRAP score: no test runs it. ⟦Add a test that calls it; for inline composition-root wiring, move it to a named function in adapters/ and test that.⟧
  - `crapCoverageUnknownJava`: \<name> has unknown coverage and no CRAP score: JaCoCo has no data for it, so no test runs it or it is annotated @Generated. ⟦Add a test that calls it, and remove @Generated from hand-written code.⟧

<a id="crap-crap-score-limit"></a>

### `crap/crap-score-limit`

A function whose CRAP score (its complexity combined with how little of it the tests cover) is at or above the limit.

- **Labels:** tests, maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `crap` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Complex code that tests do not cover is the code most likely to break unnoticed.
- **Threshold:** CRAP score at or above 9; override with `thresholds.crapLimit` (positive number)
- **Exception:** If this is intended, add `{"rule":"crap-score-limit","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `crapScoreLimit`: \<name> has CRAP \<crap>; score must be below \<limit>. ⟦Test its uncovered branches, or split a branchy part into its own function.⟧
  - `crapScoreLimitCovered`: \<name> has CRAP \<crap> although tests cover it; score must be below \<limit>. ⟦Reduce its branches: split a branchy part into its own function.⟧

<a id="dead-code-exports"></a>

### `dead-code/exports`

Unused export.

- **Labels:** simplification
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `dead-code`
- **Why it is on:** An export that nothing imports is dead surface; every reader has to understand it.
- **Allowed form:** Remove `export`, or the declaration if nothing uses it.
- **Fix:** With `nitpicker --fix --rule dead-code/exports`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"exports","paths":["<path>"],"name":"<name>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="dead-code-files"></a>

### `dead-code/files`

Unused file.

- **Labels:** simplification
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `dead-code`
- **Why it is on:** Nothing imports the file, and no entry point, test or configuration reaches it.
- **Allowed form:** Delete the file, or import it where it is needed.
- **Fix:** With `nitpicker --fix --rule dead-code/files`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"files","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="dead-code-test-only-export"></a>

### `dead-code/test-only-export`

An export, module or main class that only tests use (a re-export is not an import).

- **Labels:** simplification, tests
- **Printed as:** `dead-code/test-only-export` and `coupling/test-only-export`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `dead-code` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Code that only tests call is not part of the product, and its tests prove nothing about it.
- **Fix:** With `nitpicker --fix --rule dead-code/test-only-export` in TypeScript and JavaScript, none in Java, Kotlin and Python.
- **Exception:** If this is intended, add `{"rule":"test-only-export","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `testOnlyExport`: Export \<name> is only imported by tests. ⟦Remove `export`, or import it from production code.⟧
  - `testOnlyReexport`: If a host or tool loads \<reexporter> instead of importing it, list it in "layout.entryPoints".⟧
  - `testOnlyModule`: Module \<name> is only imported by tests. ⟦Move it to a test-support/ folder, or import it from production code.⟧
  - `testOnlyDeclaration`: \<name> is only used by tests. ⟦Make it private to its module, or use it from production code.⟧
  - `testOnlyFile`: Module \<name> is only used by tests. ⟦Move it beside the tests as a test helper, or use it from production code.⟧

<a id="dead-code-types"></a>

### `dead-code/types`

Unused exported type.

- **Labels:** simplification
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `dead-code`
- **Why it is on:** An exported type that nothing imports is dead surface; every reader has to understand it.
- **Allowed form:** Remove `export`, or the type if nothing uses it.
- **Fix:** With `nitpicker --fix --rule dead-code/types`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"types","paths":["<path>"],"name":"<name>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="dead-code-unlisted-dependency"></a>

### `dead-code/unlisted-dependency`

An import of a package that `package.json` does not list.

- **Labels:** bug
- **Presets:** TypeScript, JavaScript and Python
- **Analyzers:** `dead-code` (TypeScript and JavaScript); `python` (Python)
- **Why it is on:** An unlisted package works only by accident of what else is installed.
- **Allowed form:** Add the package to the right dependencies of `package.json`.
- **Exception:** If this is intended, add `{"rule":"unlisted-dependency","paths":["<path>"],"packages":["<package>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"unlisted-dependency","paths":["<path>"],"packages":["<package>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="dead-code-unresolved-import"></a>

### `dead-code/unresolved-import`

An import that resolves to no file and no package.

- **Labels:** bug
- **Presets:** TypeScript, JavaScript and Python
- **Analyzers:** `dead-code` (TypeScript and JavaScript); `python` (Python)
- **Why it is on:** It fails when the code runs.
- **Allowed form:** Fix the path, or install the package and list it in `package.json`.
- **Exception:** If this is intended, add `{"rule":"unresolved-import","paths":["<path>"],"packages":["<package>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"unresolved-import","paths":["<path>"],"packages":["<package>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="dead-code-unused-dependency"></a>

### `dead-code/unused-dependency`

A dependency in `package.json` that nothing imports or runs.

- **Labels:** simplification
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `dead-code` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Unused dependencies add install time and attack surface.
- **Allowed form:** Remove it from `package.json`.
- **Fix:** Automatic in TypeScript and JavaScript, none in Java, Kotlin, Python and Rust.
- **Exception:** If this is intended, add `{"rule":"unused-dependency","paths":["<path>"],"packages":["<package>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Java and Kotlin presets: If this is intended, add `{"rule":"dependencies/unused-declared-dependency","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"unused-dependency","paths":["<path>"],"packages":["<package>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="duplicates-duplicate-clone"></a>

### `duplicates/duplicate-clone`

A new block of code that repeats another block, also when only the names and literals differ.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `duplicates` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Copies drift apart and each fix has to be made twice.
- **Allowed form:** Extract the shared code into one function or module and call it from both places. When the copies are meant to be copies, the message names the files to add to `exclude`.
- **Threshold:** jscpd in `mild` mode, also over sources with names and literals normalized (at least 100 tokens, except code that only repeats one or two statements); any new clone fails
- **Exception:** If this is intended, add `{"rule":"duplicate-clone","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"duplicate-clone","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="entry-points-public-alternative-bypass"></a>

### `entry-points/public-alternative-bypass`

An import that goes around the public entry point of a package.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Kotlin and Python
- **Analyzers:** `entry-points` (TypeScript and JavaScript); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Importing internals defeats the entry point that keeps a package replaceable.
- **Allowed form:** Import from the public entry point.
- **Fix:** With `nitpicker --fix --rule entry-points/public-alternative-bypass` in TypeScript and JavaScript, none in Kotlin and Python.
- **Exception:** If this is intended, add `{"rule":"public-alternative-bypass","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="mutation-mutant-nocoverage"></a>

### `mutation/mutant-nocoverage`

A mutant in code that no test runs.

- **Labels:** tests
- **Printed as:** `mutation/mutant-nocoverage`, `pit/mutant-nocoverage` and `mutmut/mutant-nocoverage`
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `mutation` (TypeScript, JavaScript, Python and Rust); `java` (Java); `kotlin` (Kotlin)
- **Why it is on:** Code no test reaches is not protected against change.
- **Allowed form:** Add a test that runs the code and asserts its result.
- **Exception:** If this is intended, add `{"rule":"mutant-nocoverage","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="mutation-mutant-survived"></a>

### `mutation/mutant-survived`

A mutant (a small deliberate change to production code) that every test survived.

- **Labels:** tests
- **Printed as:** `mutation/mutant-survived`, `pit/mutant-survived` and `mutmut/mutant-survived`
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `mutation` (TypeScript, JavaScript, Python and Rust); `java` (Java); `kotlin` (Kotlin)
- **Why it is on:** A mutant that survives shows a test that runs the code without checking what it does.
- **Allowed form:** Strengthen the test so that it fails for the mutant: assert the exact value instead of only running the code. An equivalent mutant is accepted with an exception after review.
- **Exception:** If this is intended, add `{"rule":"mutant-survived","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-committed-binary"></a>

### `repository-hygiene/committed-binary`

A committed archive or compiled binary (`gradle-wrapper.jar`, a tarball that a package.json dependency spec names and fixtures in test folders are allowed).

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** Binaries bloat the history, cannot be reviewed and go stale.
- **Allowed form:** Remove the file; fetch or build it in the build instead.
- **Fix:** With `nitpicker --fix --rule repository-hygiene/committed-binary` in TypeScript, Java, Kotlin and Python, none in JavaScript and Rust.
- **Exception:** If this is intended, add `{"rule":"committed-binary","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-committed-build-output"></a>

### `repository-hygiene/committed-build-output`

A committed build output folder (`dist`, `build`, `out`, `coverage` or `target` next to a project manifest; `.next`, `.nuxt`, `storybook-static`, `.turbo` or `.parcel-cache` anywhere).

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** Build output is generated, so committing it creates noise and merge conflicts.
- **Allowed form:** Remove the folder from version control and add it to `.gitignore`.
- **Fix:** With `nitpicker --fix --rule repository-hygiene/committed-build-output` in TypeScript, Java, Kotlin and Python, none in JavaScript and Rust.
- **Exception:** If this is intended, add `{"rule":"committed-build-output","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-committed-env-file"></a>

### `repository-hygiene/committed-env-file`

A committed `.env` file with secret-looking values (templates, secret-manager references and placeholders are fine).

- **Labels:** security
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** An env file with real secrets leaks them to everyone with repository access.
- **Allowed form:** Remove the file from version control, ignore it, and commit a `.env.example` template.
- **Fix:** With `nitpicker --fix --rule repository-hygiene/committed-env-file` in TypeScript, Java, Kotlin and Python, none in JavaScript and Rust.
- **Exception:** If this is intended, add `{"rule":"committed-env-file","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-committed-minified-bundle"></a>

### `repository-hygiene/committed-minified-bundle`

A tracked `.js`, `.mjs`, `.cjs` or `.ts` file of at least 20 KB that looks minified (an average line over 500 characters, or one line holding over 90% of the bytes), outside build output, `node_modules`, vendored and test folders.

- **Labels:** performance, maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** Analyzers treat a minified bundle as code: it slows every run by orders of magnitude and produces findings nobody can act on.
- **Allowed form:** Move the file out of the source root, load it as a dependency, or exclude it in the layout.
- **Threshold:** a tracked `.js`, `.mjs`, `.cjs` or `.ts` file of at least 20 KB that looks minified (an average line over 500 characters, or one line holding over 90% of the bytes), outside build output, `node_modules`, vendored and test folders
- **Exception:** If this is intended, add `{"rule":"committed-minified-bundle","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-committed-private-key"></a>

### `repository-hygiene/committed-private-key`

A committed private key: a key file, or any text file holding a private-key block (test and fixture folders are skipped).

- **Labels:** security
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** A key in git is a leaked key.
- **Allowed form:** Remove the key from the repository, rotate it, and load it from a secret store or the environment.
- **Fix:** With `nitpicker --fix --rule repository-hygiene/committed-private-key` in TypeScript, Java, Kotlin and Python, none in JavaScript and Rust.
- **Exception:** If this is intended, add `{"rule":"committed-private-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-field-limit-mismatch"></a>

### `repository-hygiene/field-limit-mismatch`

A bounded string column (`VARCHAR(n)` in a schema or migration, `@Column(length = n)`, Prisma `@db.VarChar(n)`, TypeORM, Drizzle, SQLAlchemy, GORM `size:n`) whose field is bound from a request with no validation bound at or below `n`; a validation bound or pattern (`@Size`, `@Pattern`, `@Digits`, zod, class-validator, pydantic, Go `validate` tags) that admits more than the column holds; or an OpenAPI or JSON Schema `maxLength`, `minLength` or `maximum` that differs from the validation of the same field. A generated DTO counts the spec as its validation.

- **Labels:** bug, persistence
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** Input that passes validation then fails at the database as a 500 instead of a 400, or the published contract accepts values the server rejects. Fields are matched by entity or table name and field name; enum fields and columns with no source declaration are skipped; a column wider than its validation is never reported.
- **Allowed form:** Give the field a validation bound equal to the column width (`@Size(max = 30)`, `.max(30)`, `Field(max_length=30)`, `validate:"max=30"`) and make the spec state the same bounds; only fields whose limits changed are reported on a change.
- **Exception:** If this is intended, add `{"rule":"field-limit-mismatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-foreign-key-index"></a>

### `repository-hygiene/foreign-key-index`

A foreign key a migration (SQL, Liquibase or Alembic) or an sqlc schema file adds, or a Prisma relation, with no index that starts with its columns, in a project that does not use MySQL or MariaDB.

- **Labels:** performance, persistence
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** PostgreSQL does not index a foreign-key column by itself, so deleting a referenced row and every join or lookup by the column scan the whole table.
- **Allowed form:** Create an index that starts with the foreign-key columns in a migration (or `@@index` in the Prisma schema); a composite index counts when the columns come first.
- **Exception:** If this is intended, add `{"rule":"foreign-key-index","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-large-file"></a>

### `repository-hygiene/large-file`

A committed file larger than the limit (lockfiles are exempt).

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** Large files bloat every clone for ever.
- **Allowed form:** Keep large data outside the repository (artifact storage, Git LFS).
- **Threshold:** a file larger than 1 MB (lockfiles are exempt)
- **Exception:** If this is intended, add `{"rule":"large-file","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-lint-check-suppressed-everywhere"></a>

### `repository-hygiene/lint-check-suppressed-everywhere`

A Checkstyle `<suppress>` that matches every file (no `lines` or `columns`) for a module the project's Checkstyle configuration enables, or a PMD ruleset that includes a rule and excludes every file or sets `violationSuppressRegex` to `.*`.

- **Labels:** performance
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** The check still runs on every file and can never report anything, so it only costs time.
- **Allowed form:** Remove the module from the configuration instead of filtering its output.
- **Exception:** If this is intended, add `{"rule":"lint-check-suppressed-everywhere","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-migration-hardcoded-name"></a>

### `repository-hygiene/migration-hardcoded-name`

A migration that names the `public` schema, a database or an owner role.

- **Labels:** maintainability, persistence
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** Another install keeps its tables in another schema, or has another database name or roles.
- **Allowed form:** Leave the schema out, target the current database, and leave out the owner or use `CURRENT_USER`.
- **Exception:** If this is intended, add `{"rule":"migration-hardcoded-name","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-migration-order"></a>

### `repository-hygiene/migration-order`

A migration the change adds that sorts before the newest migration on the base branch, or an Alembic or Django migration that forks the history.

- **Labels:** bug, persistence
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** A database that already ran the newer migration skips the older one or refuses to start.
- **Allowed form:** Create the migration again with a current version, or point it at the latest migration.
- **Exception:** If this is intended, add `{"rule":"migration-order","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-musl-default-allocator"></a>

### `repository-hygiene/musl-default-allocator`

A Rust binary crate that runs work on several threads (`rayon`, `threadpool`, `tokio` with the multi-thread runtime, or `std::thread` in its own or its path dependencies' sources) and is built for a `*-musl` target, with no `#[global_allocator]` for that target.

- **Labels:** performance
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** musl's allocator takes one lock for every allocation, so threads that allocate queue behind each other: a lint run took 13.4 s on the musl build against 1.3 s on the glibc build of the same code.
- **Allowed form:** Declare a global allocator that scales across threads for the musl target (`#[cfg(target_env = "musl")] #[global_allocator] static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;`). An exception fits when the binary is single-threaded in practice or does not allocate on its hot path.
- **Exception:** If this is intended, add `{"rule":"musl-default-allocator","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-pmd-xpath-rule-mistake"></a>

### `repository-hygiene/pmd-xpath-rule-mistake`

A project-owned PMD XPath rule that names an element the PMD 7 Java tree has no node type for (it selects nothing), scans from the document root inside a predicate (a `//X` path or `ancestor::CompilationUnit//` in `[...]`; a cheap `/CompilationUnit/X` child path is not reported), or applies a single-item function or `eq`/`ne` to an unguarded `FormalParameters/FormalParameter`, `ArgumentList/*`, `ClassBody/*` or `Block/*` path.

- **Labels:** bug, performance
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** A root scan inside a predicate is evaluated again for every candidate node; a single-item function over several nodes is a type error, so PMD skips the rule for that file without failing the build.
- **Allowed form:** Bind the nodes once or walk from the candidate; pick one node with `[1]`, guard with `count(...) = 1`, or compare with `=`.
- **Threshold:** a project-owned PMD XPath rule that names an element the PMD 7 Java tree has no node type for (it selects nothing), scans from the document root inside a predicate (a `//X` path or `ancestor::CompilationUnit//` in `[...]`; a cheap `/CompilationUnit/X` child path is not reported), or applies a single-item function (`string`, `lower-case`, `starts-with`, `contains`, `matches`, `normalize-space`...) or `eq`/`ne` to an unguarded `FormalParameters/FormalParameter`, `ArgumentList/*`, `ClassBody/*` or `Block/*` path
- **Exception:** If this is intended, add `{"rule":"pmd-xpath-rule-mistake","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="repository-hygiene-start-schema-push"></a>

### `repository-hygiene/start-schema-push`

A `start`, `prestart`, `serve` or `start:*` script (not `start:dev`, `start:local`, `start:watch`, `start:debug` or `start:test`) in `package.json`, or a script it runs, that pushes the ORM schema (`prisma db push`, `prisma migrate dev`, `drizzle-kit push`, `typeorm schema:sync`, `mikro-orm schema:update`).

- **Labels:** reliability, persistence
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `repository-hygiene`
- **Why it is on:** A schema push changes the database on every start without a migration, so a deploy can drop columns and their data.
- **Allowed form:** Apply migrations in the deploy step (`prisma migrate deploy`, `drizzle-kit migrate`, `typeorm migration:run`) and keep schema pushes for local development scripts.
- **Exception:** If this is intended, add `{"rule":"start-schema-push","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-caller-protocol"></a>

### `structure/caller-protocol`

The same 3 or more steps on one value of a project class, repeated by 3 or more callables in 2 or more modules.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** A sequence every caller has to repeat is knowledge the class should own; each copy can get the order or the cleanup wrong.
- **Allowed form:** Give the class one operation that runs the steps, and call that.
- **Threshold:** report-only: the same 3 or more steps on one value of a project class repeated by 3 or more callables in 2 or more modules
- **Exception:** If this is intended, add `{"rule":"caller-protocol","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-class-fields-limit"></a>

### `structure/class-fields-limit`

A class with more instance fields than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Many fields mean a class holds state that belongs in separate types.
- **Allowed form:** \<name> has \<value> fields (limit \<limit>). ⟦Group related fields into a record or a class of their own.⟧
- **Threshold:** more than 10 instance fields in a class of the main Java sources, the Python source roots or the TypeScript and JavaScript sources, or in a Go struct outside test files; override with `thresholds.classFields`
- **Exception:** If this is intended, add `{"rule":"class-fields-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-class-methods-limit"></a>

### `structure/class-methods-limit`

A class with more methods than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A class with many methods usually has more than one responsibility.
- **Allowed form:** \<name> has \<value> methods (limit \<limit>). ⟦Split it into classes by responsibility.⟧
- **Threshold:** more than 20 methods in a class of the main Java sources, the Python source roots or the TypeScript and JavaScript sources, or on a Go type outside test files; override with `thresholds.classMethods`
- **Exception:** If this is intended, add `{"rule":"class-methods-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-component-story-missing"></a>

### `structure/component-story-missing`

A component file without a story, in a package that has Storybook.

- **Labels:** maintainability
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `structure`
- **Why it is on:** When most components have a story, a component without one is an oversight.
- **Exception:** If this is intended, add `{"rule":"component-story-missing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **Allowed forms by message:**
  - `componentStoryMissing`: Most components in this project have a story. ⟦Add \<story> for \<name>.⟧
  - `componentStoryMissingUnenforced`: \<name> has no story. ⟦Add \<story>.⟧ Not enforced until more than half of the components have one.

<a id="structure-context-threading"></a>

### `structure/context-threading`

A parameter of a project type with 5 or more fields passed whole through 2 or more callables, one in another module, that together read at most a third of its fields.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** Passing a whole context for a few of its fields makes every caller build all of it and hides what the code really needs.
- **Allowed form:** Pass the values that are read, or a small type with just them.
- **Threshold:** report-only: a parameter of a project type with 5 or more fields passed whole through 2 or more callables, one in another module, that together read at most a third of its fields
- **Exception:** If this is intended, add `{"rule":"context-threading","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-data-clump"></a>

### `structure/data-clump`

The same 3 or more typed parameters (names and types) in 3 or more exported functions of 2 or more modules.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** Values that always travel together are a concept with no type, so their rules are checked in many places or nowhere.
- **Allowed form:** Give them one value type that owns their rules, and pass that instead.
- **Threshold:** report-only: the same 3 or more typed parameters (names and types) in 3 or more exported functions of 2 or more modules
- **Exception:** If this is intended, add `{"rule":"data-clump","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-decided-condition"></a>

### `structure/decided-condition`

A condition that the guards before it in the same function already decide: always true (a redundant check) or always false (dead code).

- **Labels:** simplification
- **Printed as:** `structure/decided-condition` and `facts/decided-condition`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** The same holds for a coercion of the tested value inside the branch the test decides (`x ? Boolean(x) : d`, `bool(x)` under `if x:`): it is always true there, so either the coercion or the test is wrong.
- **Allowed form:** The dead case is often a real bug: the branch the author meant to run never can.
- **Threshold:** an `if`, `while`, `when` arm, ternary or `&&`/`||` operand in a production function that the guards before it decide, proved by a solver (Z3, fixed resource limit): enclosing `if`s and their `else`, guard clauses that return, throw, break or continue, earlier `when` arms, the arms of a `switch`, `when (subject)` or `match` (the label in its own arm, every earlier label excluded in `default`/`else`, nothing for fall-through, pattern or guarded arms) and a `case` label the facts before the switch rule out, precondition calls and asserts matched by their import (`Objects.requireNonNull`, Guava `Preconditions`, Spring `Assert`, commons-lang `Validate`, Kotlin `require`/`check`/`requireNotNull`, `node:assert`, project `asserts` functions; a Java, Kotlin or Python `assert` may be switched off at run time, so it only reports a check as redundant, never code as dead), the left side of `&&`/`||`, a coercion of the tested value that the same guards settle (`Boolean.TRUE.equals(x)` under `if (x != null && x)`, Kotlin `x == true` under `if (x == true)`, Python `bool(x)` under `if x:`, TypeScript `Boolean(x)` or `!!x` under `if (x)`), the test of a counted loop (Java and TypeScript `for`, Python `range`, Kotlin `until`, `..` and `downTo`), the branches of a ternary or `if` expression, and facts about names a lambda captures when they cannot change; Java and Kotlin `equals` and `Objects.equals` against a string, boolean or enum constant count as `==`; sizes and lengths (Go `len` and `cap` too; whole numbers, never negative, `isEmpty()` meaning a size of 0), index searches (at least -1; Go `strings`/`bytes`/`slices` `Index` functions and Python `str.find`/`rfind` too), absolute values of floating-point numbers and `Math.random()` are known by the declared types of their receivers (TypeScript: the type checker), a same-file getter that only returns a field and a known pure library method return the same value until something changes, never for a volatile field, a Kotlin property with a custom getter or delegate, or a TypeScript accessor or property the type checker does not show as plain data, which are new values at every read; `==` on Java references, Kotlin `===` and Python `is` (except `is None`) are identity tests that never relate to equality; a collection type counts only when it resolves to the library type; the smaller or larger of two integers (`Math.min`/`max`, `minOf`/`maxOf`, Python `min`/`max`) is known, a call of a same-file function that cannot be overridden (Java `private`/`static`/`final`, a TypeScript or Python module function) and only returns a side-effect-free condition is read as that condition, through at most 2 levels, and the message names the helper; a declaration or plain assignment of a literal (or of a local of an exact type) to a local, until the next write to it; a write to a name, or a call that is not pure, forgets what was known about it; Java and Kotlin `int`/`long` arithmetic, Go integer arithmetic of every width (`int` is 64 bits, nothing is promoted, unsigned types wrap) and Python integer sums, differences and products are exact to the solver (fixed-width integers wrap around on overflow), other arithmetic is an opaque value; in Go, a name whose address is taken, or that a method is called on, counts as changeable by any call and `if err != nil` tells only about `err`; TypeScript and JavaScript report it as `nitpicker/no-decided-condition`
- **Exception:** If this is intended, add `{"rule":"decided-condition","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-disjoint-consumer-groups"></a>

### `structure/disjoint-consumer-groups`

The exported members of one module or class, used from other modules, that split into 2 or more groups no caller module uses together and that share no field or helper.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** A module that serves unrelated groups of callers is several modules in one, so a change for one group touches the others.
- **Allowed form:** Split the module along the groups.
- **Threshold:** report-only: the exported members of one module or class, used from other modules, split into 2 or more groups of 2 or more members that no caller module uses together and that share no field or helper
- **Exception:** If this is intended, add `{"rule":"disjoint-consumer-groups","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-duplicate-branch"></a>

### `structure/duplicate-branch`

Two arms of one branch (an `if` chain, a ternary, a `switch`, a `select` or a `when`) with the same body; report-only, the same statements at the start or end of every arm, adjacent guards that end in a jump with one body (one `a || b`), and a nested `if`/`else` that repeats the outer `else` (one `a && b`).

- **Labels:** simplification
- **Printed as:** `structure/duplicate-branch` and `facts/duplicate-branch`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Equal arms are a copy-paste left-over: either the condition is pointless or one arm was meant to differ.
- **Allowed form:** Merge the arms (their conditions or labels into one), or change the arm that was meant to differ; move shared statements before or after the branch.
- **Fix:** None in TypeScript, JavaScript and Python, with `nitpicker --fix --rule structure/duplicate-branch` in Java and Kotlin.
- **Threshold:** two arms of an `if`/`else if` chain, a ternary, a `switch`, a `select` or a `when` in a production function whose bodies have the same canonical tree (the near-duplicate engine's rewrites, renamed locals of the arm count as equal, other names and literals must match; a `switch` case that falls through, or that a non-empty case falls into, and an arm picked by a type test are not compared); report-only: the same statements at the start or end of every arm of a complete `if` chain or `when`, when moving them keeps behaviour; adjacent `if` guards without `else` that share one body ending in `return`, `throw`, `break` or `continue`, when the later conditions only read (merged into `if (a || b)`); an `if (a)` whose only statement is an `if`/`else` that repeats the outer `else` (as `if (a && b)` or `if (a && !b)`). Error Prone `DuplicateBranches` keeps the Java two-arm `if`/`else` and ternary, Ruff `SIM114` the adjacent Python `if`/`elif` arms, and revive `identical-branches` (go-critic `dupBranchBody`, left out of the preset for it), `identical-ifelseif-branches` and `identical-switch-branches` the Go arms and cases with the same body (Go `select` cases are still compared here)
- **Exception:** If this is intended, add `{"rule":"duplicate-branch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-duplicate-definition"></a>

### `structure/duplicate-definition`

A used literal constant, function or type with the same name and text in two modules of a package.

- **Labels:** maintainability
- **Printed as:** `structure/duplicate-definition` and `facts/duplicate-definition`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** Two copies of one definition drift apart.
- **Allowed form:** Define it once in one module and import it where it is used.
- **Fix:** With `nitpicker --fix --rule structure/duplicate-definition` in TypeScript and JavaScript, none in Java, Kotlin and Python.
- **Exception:** If this is intended, add `{"rule":"duplicate-definition","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-exported-name-collision"></a>

### `structure/exported-name-collision`

Two different exports with one name, imported by the same module, which keeps the name for one of them.

- **Labels:** bug, maintainability
- **Printed as:** `structure/exported-name-collision` and `facts/exported-name-collision`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** Two things with one name make an import ambiguous to read.
- **Allowed form:** Rename one of the exports.
- **Fix:** Automatic in TypeScript and JavaScript, none in Java, Kotlin and Python.
- **Exception:** If this is intended, add `{"rule":"exported-name-collision","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-file-lines-limit"></a>

### `structure/file-lines-limit`

A file longer than the limit (source and test files have separate limits).

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `structure` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Long files collect unrelated responsibilities and are slow to review.
- **Allowed form:** File has \<value> lines (limit \<limit>). ⟦Split it into files by responsibility.⟧
- **Threshold:** more than 300 lines in a source file or 500 in a test file; override with `thresholds.fileLines` and `thresholds.testFileLines`
- **Exception:** If this is intended, add `{"rule":"file-lines-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-folder-depth-limit"></a>

### `structure/folder-depth-limit`

Code nested deeper below its feature folder or root package than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Deep trees hide where code belongs and make imports long.
- **Allowed form:** Flatten the tree: move the code up to the feature or package that owns it.
- **Threshold:** code more than 1 folder below `features/<feature>/<layer>/` (TypeScript), more than 4 packages below the root package (Java, Kotlin), more than 4 packages below the root package (Python) or more than 4 packages below the module root, `internal` not counted (Go); override with `thresholds.folderDepth`
- **Exception:** If this is intended, add `{"rule":"folder-depth-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-folder-files-limit"></a>

### `structure/folder-files-limit`

A folder with more source files, or more test files, directly in it than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `structure` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A flat folder of many files has no structure for a reader to follow.
- **Allowed form:** Folder has \<value> \<kind> files directly in it (limit \<limit>). ⟦Group related files into subfolders (packages in Java).⟧
- **Threshold:** more than 6 source files, or test files, directly in one folder; override with `thresholds.folderFiles`
- **Exception:** If this is intended, add `{"rule":"folder-files-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-foreign-state-decision"></a>

### `structure/foreign-state-decision`

Two or more functions outside a class with behaviour that branch on the same 2 or more of its fields.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** Decisions over the state of a class made outside it spread its rules across the code base.
- **Allowed form:** Give the class a method that answers the question, and call that.
- **Threshold:** report-only: 2 or more functions outside a class with behaviour that branch on the same 2 or more of its fields
- **Exception:** If this is intended, add `{"rule":"foreign-state-decision","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-forwarding-chain"></a>

### `structure/forwarding-chain`

Two or more forwarding hops in a row, each into another module, that pass the same parameters in order and return the result unchanged, with the same parameter and return types.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** Layers that only forward add indirection without hiding anything, so every reader has to follow them to find the code that works.
- **Allowed form:** Call the last function directly, or give the middle layers work of their own.
- **Threshold:** report-only: 2 or more forwarding hops in a row, each into another module, that pass the same parameters in order and return the result unchanged, with the same parameter and return types
- **Exception:** If this is intended, add `{"rule":"forwarding-chain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-function-complexity-limit"></a>

### `structure/function-complexity-limit`

A function with more independent paths than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** Java, Kotlin and Python
- **Analyzers:** `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Each branch is a path to read and test; past the limit a function hides several decisions.
- **Allowed form:** \<name> has cyclomatic complexity \<value>; limit is \<limit>. ⟦Move each group of branches into a function named for the decision it makes, or replace a branch chain with a lookup.⟧
- **Threshold:** cyclomatic complexity above 15
- **Exception:** If this is intended, add `{"rule":"function-complexity-limit","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-function-control-nesting-limit"></a>

### `structure/function-control-nesting-limit`

A function that nests control flow deeper than the limit.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Deep nesting makes the paths through a function hard to follow and to test.
- **Allowed form:** \<name> nests control flow \<value> deep (limit \<limit>). ⟦Return early instead of nesting.⟧
- **Threshold:** control nesting deeper than 2
- **Exception:** If this is intended, add `{"rule":"function-control-nesting-limit","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-function-lines-limit"></a>

### `structure/function-lines-limit`

A function longer than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Long functions hide several jobs in one place; agents grow them instead of splitting them.
- **Allowed form:** Split it into functions named for what each part does and put new code in a new function. A function, file or class already over its limit may be edited as long as the change does not make it worse.
- **Threshold:** more than 50 lines
- **Exception:** If this is intended, add `{"rule":"function-lines-limit","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-function-parameters-limit"></a>

### `structure/function-parameters-limit`

A function with more parameters than the limit, except a Java @Override method, whose parameters its supertype fixes.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Long parameter lists are easy to call in the wrong order and tend to grow.
- **Allowed form:** Group related parameters into one object (an options object, a record or a data class) instead of adding another.
- **Threshold:** more than 3 parameters (not on a Java `@Override` method)
- **Exception:** If this is intended, add `{"rule":"function-parameters-limit","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-function-statements-limit"></a>

### `structure/function-statements-limit`

A function with more statements than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Many statements usually mean several responsibilities in one function.
- **Allowed form:** \<name> has \<value> statements; limit is \<limit>. ⟦Split by responsibility and name each part for what it checks or does.⟧
- **Threshold:** more than 15 statements
- **Exception:** If this is intended, add `{"rule":"function-statements-limit","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-inheritance-depth-limit"></a>

### `structure/inheritance-depth-limit`

A class that extends more superclasses than the limit.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Deep inheritance spreads behaviour over many classes and couples them.
- **Allowed form:** \<name> extends \<value> classes deep (limit \<limit>). ⟦Hold the shared part as a field and delegate to it instead of extending.⟧
- **Threshold:** a class more than 3 superclasses deep in the main Java sources, the Python source roots or the TypeScript and JavaScript sources (Go has no inheritance); override with `thresholds.inheritanceDepth`
- **Exception:** If this is intended, add `{"rule":"inheritance-depth-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-integer-slip"></a>

### `structure/integer-slip`

Integer arithmetic that gives the wrong answer for some inputs a solver can name: a difference compared with 0 or returned from a comparator (it overflows), `Math.abs` of a value that can be the smallest integer used as an index or bucket, and a remainder compared with a positive value on a value that can be negative (Kotlin).

- **Labels:** bug
- **Printed as:** `structure/integer-slip` and `facts/integer-slip`
- **Presets:** Java and Kotlin
- **Analyzers:** `java` (Java); `kotlin` (Kotlin)
- **Why it is on:** These pass tests on small numbers and fail on a large or negative input, with a wrong order, a negative index or a missed match.
- **Allowed form:** Compare the operands (`Integer.compare`), use `Math.floorMod`, or compare the remainder with 0.
- **Threshold:** Java, Kotlin and Go integer arithmetic that a solver shows wrong for some input, with the guards before it known (`int`/`long` are fixed-width and overflow, sizes are bounded): a difference compared with 0 by order (never `==`/`!=`, which wrapping cannot change; Go unsigned integers wrap too) or returned from `compareTo`/`compare` (it overflows, use `Integer.compare`), `Math.abs` of an `int` or `long` (`byte`, `short` and `char` promote) used as an index or a `%` bucket (the smallest value stays negative; Go `math.Abs` is a float function and has no such slip), and in Kotlin and Go a `%` result compared with a positive value for a parameter that can be negative (Java keeps SpotBugs `IM_BAD_CHECK_FOR_ODD`); only operands that are parameters never reassigned, fields and calls are probed, a local has no known range and is skipped; the message names the inputs; Go integers are read at their declared width (`int` is 64 bits)
- **Exception:** If this is intended, add `{"rule":"integer-slip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-javascript-in-typescript-project"></a>

### `structure/javascript-in-typescript-project`

A `.js`, `.mjs`, `.cjs` or `.jsx` file in a project that has a `tsconfig.json`.

- **Labels:** maintainability
- **Presets:** TypeScript
- **Analyzers:** `structure`
- **Why it is on:** JavaScript in a TypeScript project has no type checking.
- **Allowed form:** \<path> is JavaScript in a TypeScript project, so its values are not type-checked. ⟦Write it as a .ts or .tsx file: \<typescript>.⟧
- **Exception:** If this is intended, add `{"rule":"javascript-in-typescript-project","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-line-length-limit"></a>

### `structure/line-length-limit`

A line longer than the limit, except imports, URLs, the text of string literals, the leading comment block (a license header), lint and formatter directive comments and files with a generated-file header.

- **Labels:** style
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `structure` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Long lines are hard to review in a diff and hide complexity.
- **Allowed form:** Line is \<value> characters (limit \<limit>). ⟦Break it up or extract a named value.⟧
- **Threshold:** a line longer than 120 characters, except imports, URLs, string literal text, the leading comment block, lint directive comments and generated files; override with `thresholds.lineLength` (Java files: the width of the formatter, 100 for google-java-format and 120 for palantir-java-format, or the `java.lineLength` convention (a Checkstyle `LineLength` max, a pin, or measured when no formatter runs); Kotlin files: detekt's)
- **Exception:** If this is intended, add `{"rule":"line-length-limit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-mutable-state-escape"></a>

### `structure/mutable-state-escape`

A caller in another module that changes (push, add, put, an element assignment) a private mutable field of a class through the value an exported member of that class returned.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** An owner that hands out its own mutable state no longer controls it, so its rules can be broken from anywhere.
- **Allowed form:** Return a copy or a read-only view, or add an operation to the owner that makes the change.
- **Exception:** If this is intended, add `{"rule":"mutable-state-escape","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-near-duplicate"></a>

### `structure/near-duplicate`

Two functions proved to be copies from their syntax trees: the same apart from renamed locals, apart from up to four values, sharing a run of statements, or the same logic written another way.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Printed as:** `structure/near-duplicate` and `facts/near-duplicate`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A copy keeps a second place to fix every bug and grows apart from the first; agents copy a function and change one literal more often than they extract one.
- **Allowed form:** Extract one function, with the differing values as parameters, and call it from both places. Java and Kotlin overloads that differ only in primitive, boxed or generic types, and Go functions that differ only in the number type, are a type-specialized family and are not reported.
- **Fix:** Automatic in TypeScript and JavaScript, with `nitpicker --fix --rule structure/near-duplicate` in Java, Kotlin and Python.
- **Threshold:** two production functions whose syntax trees are proved copies: the same apart from renamed locals, or apart from at most 4 values, literals or types, or sharing a run of at least 3 statements (30 tree nodes) that leaves at most one value for the code after it; or the same logic written another way: a loop and the `any`/`all`/stream call that replaces it, a call to a same-file helper that cannot be overridden and the body of that helper, or guards and local values that a solver (Z3, fixed resource limit) proves equal for every input (arithmetic is an opaque value: integers overflow and floats round); both need at least 30 shared tree nodes, 80% of each function. Each pair is one finding, at the copy that sorts last. Copies that differ only in names and string or number literals, both large enough for `duplicate-clone` (5 lines, and 100 tokens, or 50 when only the function name differs), are left to it. Java, Kotlin and Go copies that differ only in primitive, boxed, number or generic types (`int`/`long`, `Integer`, `float32`/`float64`, `Object`, `any`, `T`), the helpers named after those types and sizes, in one file or in sibling files named after the types (`Ints`, `Longs`), are a type-specialized family and are left out, and so are the platform variants of one Kotlin Multiplatform declaration in different `src/<platform>Main/` source sets, and a Go file with a build constraint (a `//go:build` line or a `_linux.go` suffix) is not compared with another file
- **Exception:** If this is intended, add `{"rule":"near-duplicate","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-new-icon-asset"></a>

### `structure/new-icon-asset`

A new icon-sized `.svg` file while an icon package is a dependency.

- **Labels:** maintainability
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `structure`
- **Why it is on:** Icons from one package look consistent; one-off files pile up.
- **Allowed form:** ⟦Use an icon from \<package> instead of adding \<path>.⟧
- **Exception:** If this is intended, add `{"rule":"new-icon-asset","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-protocol-contract"></a>

### `structure/protocol-contract`

A call that breaks a lifecycle the project lists in `protocols`: an `open` member without a `close` member on every exit, or a listed step before `open`.

- **Labels:** reliability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** A resource used out of order or left open leaks or fails at run time.
- **Allowed form:** Call the steps in the listed order and close on every exit, for example in a `finally` block.
- **Exception:** If this is intended, add `{"rule":"protocol-contract","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-redefined-library-component"></a>

### `structure/redefined-library-component`

A component named like one the project already renders from a dependency.

- **Labels:** maintainability
- **Presets:** TypeScript and JavaScript
- **Analyzers:** `structure`
- **Why it is on:** A second copy of a library component diverges from the real one.
- **Allowed form:** \<name> is already rendered from \<package> in \<count>. ⟦Use that one.⟧
- **Exception:** If this is intended, add `{"rule":"redefined-library-component","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-repeated-policy-decision"></a>

### `structure/repeated-policy-decision`

Two decisions in different modules over the same enum or field that group its constants the same way, with an arm covering 2 or more constants.

- **Labels:** maintainability
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Scope:** The JavaScript preset enforces this check only in part.
- **Why it is on:** A grouping repeated in several places is a rule of its own; a new constant has to be added to every copy.
- **Allowed form:** Give the type one function that answers the question, and call it from each place.
- **Threshold:** report-only: two decisions in different modules over the same enum or field that group its constants the same way, with an arm covering 2 or more constants
- **Exception:** If this is intended, add `{"rule":"repeated-policy-decision","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-result-slip"></a>

### `structure/result-slip`

A comparison that cannot test what it was written for: a sign-only result (`compareTo`, `localeCompare`) compared with a value other than 0, or an index search tested with `> 0`.

- **Labels:** bug
- **Printed as:** `structure/result-slip` and `facts/result-slip`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A comparator may return any positive or negative number, and `indexOf(x) > 0` skips a match at position 0; both pass most tests and fail on the first unlucky input.
- **Allowed form:** Compare the result with 0, or test `>= 0` (or use a containment check).
- **Threshold:** a comparison in a production function that cannot test what it was written for: the result of a sign-only comparison (Kotlin `compareTo`, `compareValues` and `compare` on a declared `Comparator`, never a project function named `compare`; TypeScript and JavaScript `localeCompare`, `Intl.Collator#compare` and a declared `(a, b) => number` comparator named like `compare`, `comparator` or `cmp`) compared with a value other than 0 (`== 1`, `== -1`, `> 1`; Java keeps Error Prone `CompareToZero`), and an index search (`indexOf`/`lastIndexOf`, Python `find`/`rfind`, Go `strings`/`bytes`/`slices` `Index`, `IndexByte`, `IndexRune`, `IndexAny`, `IndexFunc` and the `Last` forms; the Go `Compare` functions return exactly -1, 0 or 1) tested with `> 0`, `>= 1`, `<= 0` or `< 1`, which misses a match at position 0 (Java reports it for lists and sets whose declared type is known, SpotBugs `RV_CHECK_FOR_POSITIVE_INDEXOF` keeps `String`; the other presets also report strings; none reports it when the function reads the first element or tests the same search `== 0`)
- **Exception:** If this is intended, add `{"rule":"result-slip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-shorter-condition"></a>

### `structure/shorter-condition`

A condition with an exactly equivalent form that has fewer operands: an operand that a later one implies, two operands that merge (complement, absorption, adjacent or overlapping ranges).

- **Labels:** simplification
- **Printed as:** `structure/shorter-condition` and `facts/shorter-condition`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** The longer condition says the same thing twice; agents repeat range checks and guards more than people do.
- **Allowed form:** Write the printed shorter form. The message prints it from the original operands, in order, and names the operand that makes the other redundant.
- **Fix:** None in TypeScript, JavaScript and Python, with `nitpicker --fix --rule structure/shorter-condition` in Java and Kotlin.
- **Threshold:** an `&&`/`||` condition in a production function with at most 6 distinct operands, all without effects and unable to fail, that has an equivalent form with fewer operands, proved by a truth table or a solver (Z3, fixed resource limit): an operand that a later operand of the same `&&` implies (or that implies a later one of an `||`), two operands that merge (complement, absorption, adjacent or overlapping ranges on one value); printed from the original operands in their order; an operand that guards a later one (a null check before a member read, bounds before an index), a float comparison is never rewritten into its opposite, an operand that the operands before it decide (`decided-condition`) and a non-boolean operand outside a condition are left alone; TypeScript and JavaScript report it as `nitpicker/shorter-boolean-logic`. PMD, detekt and Ruff have no equivalent: PMD `SimplifyBooleanExpressions` and Ruff `SIM222`/`SIM223` only see boolean literals, Ruff `PLR1714` merges repeated equality tests
- **Exception:** If this is intended, add `{"rule":"shorter-condition","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-sibling-copy-edit"></a>

### `structure/sibling-copy-edit`

A function or class edited so that it drifts from its same-named copy in another module while that copy is left unedited.

- **Labels:** maintainability, bug
- **Printed as:** `structure/sibling-copy-edit` and `facts/sibling-copy-edit`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Editing one of two near-identical copies leaves the other with the old bug.
- **Allowed form:** \<name> is edited here but not in \<others>, where it has almost the same code. ⟦Edit it there too, or merge the copies.⟧
- **Threshold:** a function or class edited so that it drifts from its same-named copy in another module of the package, at least 80% the same tokens before and after, while that copy is left unedited (Java and Kotlin: top-level classes and static, `object` and top-level functions; Go: top-level functions outside build-constrained files, across the packages of a Go module)
- **Exception:** If this is intended, add `{"rule":"sibling-copy-edit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-unused-option"></a>

### `structure/unused-option`

A property of the options parameter of an exported function that no call sets; in Kotlin, a defaulted parameter of a private or internal function that no call names or fills.

- **Labels:** simplification
- **Presets:** TypeScript, JavaScript, Kotlin and Python
- **Analyzers:** `structure` (TypeScript and JavaScript); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** An option nobody sets is dead surface that every reader has to understand.
- **Allowed form:** Option \<name> is never set. ⟦Remove it, or set it from a real call (\<scope>).⟧
- **Fix:** With `nitpicker --fix --rule structure/unused-option` in TypeScript and JavaScript, none in Kotlin and Python.
- **Exception:** If this is intended, add `{"rule":"unused-option","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="structure-unused-prop"></a>

### `structure/unused-prop`

A prop the project declares that no caller passes (a spread of a non-literal passes all).

- **Labels:** simplification
- **Presets:** TypeScript
- **Analyzers:** `structure`
- **Why it is on:** An option or prop nobody sets is dead surface that every reader has to understand.
- **Allowed form:** Prop \<name> is never passed. ⟦Remove it, or pass it from a real caller (\<scope>).⟧
- **Fix:** With `nitpicker --fix --rule structure/unused-prop`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"unused-prop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="test-console-test-console-output"></a>

### `test-console/test-console-output`

A test file that prints console error or warn output the base run did not print.

- **Labels:** tests
- **Printed as:** `test-console/test-console-output` and `test-runtime/test-console-output`
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `test-console` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Console noise hides real warnings and usually points at a leaked timer or an unhandled error.
- **Allowed form:** Tests print new console output: \<output>. ⟦Fix the cause (for example a timer that outlives the test), or allow a third-party message in "testConsole.allow" of nitpicker.config.json.⟧
- **Exception:** If this is intended, add `{"rule":"test-console-output","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="test-runtime-no-production-runtime"></a>

### `test-runtime/no-production-runtime`

A test that runs no production runtime code.

- **Labels:** tests
- **Presets:** TypeScript, JavaScript, Java, Kotlin and Python
- **Analyzers:** `test-runtime` (TypeScript and JavaScript); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** A test that never runs the code it is named for cannot fail when that code breaks.
- **Allowed form:** Import and run the production code the test is about.
- **Exception:** If this is intended, add `{"rule":"no-production-runtime","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"no-production-runtime","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="test-runtime-slow-test"></a>

### `test-runtime/slow-test`

A test the change adds or edits that takes longer than the limit for its kind (unit or integration).

- **Labels:** tests
- **Presets:** TypeScript, JavaScript, Java, Kotlin, Python and Rust
- **Analyzers:** `test-runtime` (TypeScript, JavaScript and Rust); `java` (Java); `kotlin` (Kotlin); `python` (Python)
- **Why it is on:** Slow tests slow every run and are the first to be skipped; most tests should be fast unit tests.
- **Allowed form:** Make the test fast: inject a clock or a fake instead of waiting, or move it to the integration tests, which have a higher limit.
- **Threshold:** a test the change adds or edits taking more than 5 s (unit) or 30 s (integration); override with `thresholds.unitTestSeconds` and `thresholds.integrationTestSeconds`
- **Exception:** If this is intended, add `{"rule":"slow-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="test-runtime-type-only-production-dependency"></a>

### `test-runtime/type-only-production-dependency`

A test whose only link to production code is a type-only import.

- **Labels:** tests
- **Presets:** TypeScript, JavaScript and Python
- **Analyzers:** `test-runtime` (TypeScript and JavaScript); `python` (Python)
- **Why it is on:** A type import proves nothing at runtime, so the test cannot fail when the code breaks.
- **Allowed form:** Import and run the production code the test is about.
- **Exception:** If this is intended, add `{"rule":"type-only-production-dependency","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. With the Python preset: If this is intended, add `{"rule":"type-only-production-dependency","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
