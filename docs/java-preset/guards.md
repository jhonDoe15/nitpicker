# Guards

Part of the [Java preset guide](../java-preset.md).

Rules for patterns that coding agents often write. Each one stays on; when one flags code that is
right, add an exception for its rule to `nitpicker.config.json` (`rule`, `paths`, `reason`). Every
PMD message ends with that route, and the guard messages from javac, forbiddenapis, Checkstyle and
the dependency and cycle checks end with it too. Inline suppressions are not a route:
`@SuppressWarnings("unchecked")` and the like are blanked before `javac` lints, so they hide
nothing. The rules read base and head the same way, so only a pattern a change adds fails.

| Guard                                                                                                                          | Rule as printed                                                                                                                                                                                                                   | Allowed form                                                                                                                                                                                  |
| ------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Package cycles                                                                                                                 | `coupling/package-cycle`                                                                                                                                                                                                          | Move shared types down, or invert one dependency behind an interface                                                                                                                          |
| `Optional.get()`; `Optional` as field, parameter or record component; `Optional<List<..>>`                                     | `pmd/OptionalGet` (not after an `isPresent()` guard, up to two `filter`, `map` or `flatMap` steps included, on the same field, call or `&&` operand), `pmd/OptionalAsFieldOrParameter`, `pmd/OptionalOfCollection`                | `orElseThrow()`, `orElse`, `map`, `ifPresent`; return an empty collection                                                                                                                     |
| Raw types, unchecked casts, deprecated and removed APIs (`deprecation` in main sources only), redundant casts                  | `javac/rawtypes`, `javac/unchecked`, `javac/deprecation`, `javac/removal`, `javac/cast`                                                                                                                                           | Type arguments, typed APIs, the replacement the Javadoc names                                                                                                                                 |
| `instanceof` followed by a cast                                                                                                | `pmd/InstanceofThenCast`                                                                                                                                                                                                          | Pattern matching (`x instanceof Circle c`) or a `switch` over a sealed type                                                                                                                   |
| Non-private fields, mutable static state, `@SneakyThrows`                                                                      | `checkstyle/VisibilityModifier`, `errorprone/NonFinalStaticField`, `pmd/MutableStaticCollection`, `pmd/SneakyThrows`                                                                                                              | Private fields, a `record`, immutable `List.of` and `Map.of`, a declared exception                                                                                                            |
| Legacy date and time, `now()` without a `Clock`, `Thread.sleep`, `Thread.start()`, `Runtime.exec(String)`, `ObjectInputStream` | `forbiddenapis/legacy-date-time`, `clock-now`, `thread-sleep`, `new-thread`, `runtime-exec`, `java-deserialization`                                                                                                               | `java.time`, an injected `Clock`, an executor, `ProcessBuilder` with a list, JSON                                                                                                             |
| Side effects in `forEach` and `peek`; `collect(Collectors.toList())`; an unclosed `Files.lines/list/walk/find`                 | `pmd/ForEachSideEffect`, `pmd/CollectorsToList`, `pmd/StreamResourceNotClosed`                                                                                                                                                    | `map` and `collect`, `Stream.toList()`, try-with-resources                                                                                                                                    |
| `throws Exception`, raw `RuntimeException`                                                                                     | `pmd/SignatureDeclareThrowsException`, `pmd/AvoidThrowingRawExceptionTypes`                                                                                                                                                       | The checked exceptions the method throws; `IllegalArgumentException`, `IllegalStateException`, a project exception                                                                            |
| SQL built with `+` or `String.format` in JDBC calls; MD5 and SHA-1; nested-quantifier regexes; a path joined from a parameter  | `pmd/SqlConcatenation`, `pmd/WeakHash`, `pmd/NestedQuantifierRegex`, `pmd/PathFromParameter`                                                                                                                                      | `?` parameters, SHA-256 (MD5 or SHA-1 passes where a method that names no secret only derives a cache, shard or name-based id), a regex without `(a+)+`, `normalize()` and `startsWith(base)` |
| Constant names; magic numbers                                                                                                  | `checkstyle/ConstantName`, `checkstyle/MagicNumber`                                                                                                                                                                               | `UPPER_SNAKE_CASE` (a logger may be `log` or `logger`); a named `private static final`                                                                                                        |
| Duplicates with renamed names, and in test sources                                                                             | `duplicates/duplicate-clone`                                                                                                                                                                                                      | One shared method; a helper or `@ParameterizedTest` in tests                                                                                                                                  |
| Declared but unused dependencies                                                                                               | `dependencies/unused-declared-dependency`                                                                                                                                                                                         | Remove it, or declare it `testImplementation`, `runtimeOnly` or `compileOnly` (Maven: `test`, `runtime` or `provided` scope)                                                                  |
| Test honesty                                                                                                                   | `pmd/FixedSleepInTest`, `DisabledTest`, `AssertionInControlFlow`, `TryCatchInTest`, `TautologicalAssertion`, `AlwaysFailingAssertion`, `MockedValueType`, `TestOrderDependence`, `DroppedCallbackInTest`, `MessageAfterAssertion` | See Tests below                                                                                                                                                                               |

A Checkstyle rule prints as its check name, for example `checkstyle/MagicNumber`; see
[Rule messages](rule-messages.md).

- **PMD categories.** `performance`, `multithreading` and `security` run next to `errorprone`
  and `bestpractices`, on main and test sources. Their fixes are in the PMD rule catalog
  (`languages/java/messages/pmd.json`, for example `StringToString`: "Remove the toString()
  call."), appended with the exception route like every catalog rule. Six rules
  are left out because they flag correct code by design, with no general recommendation behind
  them: `AvoidInstantiatingObjectsInLoops` (building result objects in a loop is the normal way
  to fill a list), `UseConcurrentHashMap` (it flags every `HashMap`, and a local map is correct),
  `InsufficientStringBufferDeclaration` (an initial capacity is an optimisation, not a defect),
  `AvoidUsingVolatile` (`volatile` is the correct tool for a flag read by other threads),
  `DoNotUseThreads` (it flags `ExecutorService`, the allowed form; `new Thread` is a
  forbiddenapis finding) and `TooFewBranchesForSwitch` (a pattern `switch` over a sealed type with
  two cases is the preferred form). `AvoidSynchronizedAtMethodLevel` stays, with a message that
  points at a lock, since its stock advice (a `synchronized` block) is what
  `AvoidSynchronizedStatement` forbids. On the engine both skip a lock that guards only the class's
  own memory the same way everywhere, and `AvoidSynchronizedStatement` a `volatile` double-checked
  lazy initialisation (`nitpicker:inMemoryLock` in the engine README; PMD reports them all).
- **Where they run.** `languages/java/gradle/pmd-ruleset.xml` holds the rules for main and test
  sources. `rules/guards-ruleset.xml` runs on main sources only (nitpicker writes a wrapper
  ruleset that excludes the test directories, with the same code on Gradle and Maven: the init
  script hands the source directories and the compiler settings to
  `languages/java/builds/write-rules/write-rules.mjs`), `rules/test-honesty-ruleset.xml` on test
  sources only (its wrapper excludes every file, then includes the test directories back, since
  PMD lets an include pattern override an exclude pattern). A project's own `config/pmd/ruleset.xml`
  replaces all of them unless it opts in as before. `InstanceofThenCast` and `CollectorsToList` are
  left out when the main compile targets a release below 16 (`options.release`, else the last
  `--release` of the compiler arguments, else their last `-target`, else `targetCompatibility`,
  on both builds), since pattern matching and `Stream.toList()` need 16. Maven modules also get
  `pmd-tests.xml` (`TestClassWithoutTestCases` on test sources) and the Checkstyle name formats
  below, as Gradle projects do.
- **Narrowed rules.** `ConstantsInInterface` skips an interface's annotated `@Container` and
  `@ServiceConnection` fields, which are shared test containers and not a constant interface.
  `JUnit5TestShouldBePackagePrivate` skips `@Override` methods, which cannot narrow their access.
  `OptimizableToArrayCall` skips test methods with `toArray` in their name, which test the
  contract of that call itself. `OptionalAsFieldOrParameter` skips parameters bound by Spring web
  annotations (`@RequestParam`, `@RequestHeader`, `@PathVariable`, `@CookieValue`,
  `@RequestAttribute`, `@SessionAttribute`, `@MatrixVariable`, `@RequestPart`), where an optional
  request value is the framework's form, overriding methods, whose signature is fixed, and
  injection points the container fills (an injected field, a parameter of a `@Bean`, `@Autowired`
  or `@Inject` method or constructor, or of a stereotype class's only constructor), where
  `Optional` is how Spring injects a bean that may be missing. On PMD (a module the engine hands back)
  injection points are still reported.
  `OptionalOfCollection` leaves fields, parameters and record components to
  `OptionalAsFieldOrParameter`. `StreamResourceNotClosed` skips a stream, or a chain of calls that
  ends in a stream, that is returned or is the body of a lambda (a `flatMap` closes what it
  flattens), and a stream held in a variable that a `try (lines)` or a `close()` closes.
  `ForEachSideEffect` reports `forEach`, `forEachOrdered` and `peek` on a stream only, not
  `Iterable.forEach` or `Map.forEach`.
  `InstanceofThenCast` reports a cast only inside the branch the test guards (the `if` body, the
  right side of `&&`, the true side of `?:`) and not after a negated test; it skips a cast that adds
  type arguments the `instanceof` cannot test (`o instanceof List`, then `(List<String>) o`). `CollectorsToList` reports `collect(Collectors.toList())` only, not a downstream
  `toList()` inside `groupingBy` or `mapping`. `NestedQuantifierRegex` reports a repeated group
  that holds a repeated item followed only by optional ones (`(a+)+`, `(\w+\s?)+`, `(\w+\s*)+`)
  and a group of an item and its repetition (`(a|aa)+`), not a group with a required item after
  the repeated one, such as `([A-Z][a-z]+)+` or `(\s*,\s*)*`. `PathFromParameter` reports
  non-private methods and constructors only, so a private helper called with fixed names is fine,
  and names a parameter used on its own or in a `+` expression (`resolve(name + ".txt")`); only a
  `normalize()`, a real-path call or a `startsWith` on a `Path` counts as the check, not
  `name.startsWith("x")`. In a Gradle or Maven run that holds every caller, a line is not reported when
  every call outside tests passes a literal, a constant or a system property or environment variable of a literal name
  (`fixedPaths` in the engine README lists the conditions). A published library's callers are not in view, so
  its methods stay reported.
  `SignatureDeclareThrowsException` skips overriding
  methods, a method that takes Spring Security's `HttpSecurity`, `WebSecurity`,
  `AuthenticationConfiguration` or `AuthenticationManagerBuilder` (whose methods declare
  `Exception`), Spring Retry's `@Recover` methods, `@Around` advice that takes a `ProceedingJoinPoint` and calls
  `proceed()`, `getObject()` of a `FactoryBean`, `main(String[])` and the methods of a
  `@FunctionalInterface` (a `Callable`-like type whose lambdas may throw anything).
  `MutableStaticCollection` skips a private static concurrent collection used as a cache, a blocking queue included.
  It also skips a private static collection that only startup code changes and that every other use only
  reads (see "Shared-state findings on startup-only state" in the tools and reports page); on the engine,
  class initialisation (a static initializer or a private helper only it calls) and start-up hooks count
  in every run (`nitpicker:changedOnlyAt('startup')`).
- **Checkstyle.** `rules/checkstyle-all.xml` (`ConstantName`) is added to the `google_checks.xml`
  rules for main and test sources; `rules/checkstyle-main.xml` (`MagicNumber` with `-1`, `0`, `1`
  and `2` allowed and `hashCode` and annotations ignored, `VisibilityModifier` with public final
  fields allowed) for main sources only. `ConstantName` checks constants of primitive, `String`,
  boxed, `BigDecimal`, `BigInteger` and `Duration` type; a `static final` reference to an object
  such as `mapper` keeps its camel-case name. `VisibilityModifier` allows protected fields of a
  `@MappedSuperclass`, and fields without an access modifier in a class annotated with Lombok's
  `@Value` or `@FieldDefaults(level = AccessLevel.PRIVATE)`, which Lombok makes private. These
  scopes are `SuppressionXpathSingleFilter` modules inside the
  generated config, not inline suppressions. The messages are rewritten to name the allowed form.
- **javac lint.** The `nitpickerLint` task writes `guards-plan.json` (the main sources, the
  compile class path, the processor path, the compiler, its release, source, target, encoding and
  arguments, the classes directory and the generated-sources directory, and the same for the test
  sources under `test`) and runs node on it
  (`-Pnitpicker.node`, the head run also passing the base project as `-Pnitpicker.lintBaseline`),
  so the lint of several projects runs in parallel when Gradle does; it compiles the main sources
  once more with
  `-Xlint:rawtypes,unchecked,deprecation,removal,cast` and writes the warnings to
  `javac-lint.txt` in the report directory (tool `javac`, rule = lint category). It then lints the
  test sources the same way, as one more compile of every test source set nitpicker treats as test
  (`test`, `integrationTest`, any set a `Test` task runs) with their combined test compile class path
  (the main classes on it), the processor path and compiler settings of the first of them (filtered
  like the main ones) and `-Xlint:rawtypes,unchecked,removal,cast`, into `javac-lint-test.txt`, so a
  raw type or unchecked cast in a test is reported as in main code; `deprecation` is left out
  there, because tests deliberately exercise deprecated and legacy framework APIs; the
  test lint keeps its own base cache in `nitpicker-lint/test/`, and a test lint compile that fails
  is a `javac/lint-not-run` notice with the identity `test-lint-not-run`, scoped to the test source
  roots. Both reports also keep the warnings javac enables by default, including `javac/dep-ann`
  for missing `@Deprecated` annotations, `javac/strictfp` for redundant modifiers and
  `javac/synchronization` for locking on value-based instances (`javac/identity` when javac 25 or later runs the
  compile, which names the category so).
  The Rust engine answers first, and javac lints only the files the engine hands back. A source set with
  Lombok is answered too, from the class files of the project's own compile. A cast to a raw type that
  the code does not compile without (`List<Integer> x = (List) (f ? raw : names)`) is not reported,
  although javac calls it redundant; when javac lints every file, because the engine did not run, it
  is.
  On Gradle, when the engine does not answer a source set (a javac other than 17, 21 and 25, an
  option it does not model) or hands files back, the lint is read from the project's own compile instead
  of a second javac. While `nitpickerLint` is in the build, each analysed `JavaCompile` task (one whose
  arguments have no `-Werror`, which keeps its own policy and the separate javac) drops
  `-nowarn` and the project's `-Xlint` flags, adds the lint categories, compiles in full (not
  incrementally) and writes what it prints to `build/nitpicker-lint/capture/<task>.log`, then a
  `<task>.executed` file holding the build's stamp; the task's inputs, cache key and options after it are
  unchanged. The runner reads the log only when every stamp matches this build, so a compile that was
  up to date or came from the build cache, a failed compile, a log it cannot read and a project option
  that changes the printed form (`-XD*`, `-Xdiags:*`, `-Xplugin:*`) all send the set to the separate javac.
  The lint compile blanks `@SuppressWarnings` and the project's compile honours it, so a file with a
  `@SuppressWarnings` that names a lint category (or anything that is not a plain string) goes to the
  separate javac on its own. Maven does not capture yet.
  The same runner serves Maven, which passes the module's test sources, test output directory
  and `testCompile` settings. It compiles a copy in which every `@SuppressWarnings(...)` is blanked out (same
  lines and columns), with the project's compiler, release (or `-source`/`-target` from the source
  and target compatibility when no release is set) and compiler arguments (without `-Werror`,
  `-nowarn`, `-Xlint`, `-Xdiags`, `-XD`, `-Xplugin`, processor options and class or module paths),
  and with the main classes on the classpath, so it runs only Lombok of the annotation processors
  (the classes other processors generate are already compiled) and stops after flow analysis
  without writing classes. When javac counts warnings but prints none in the form nitpicker reads,
  the lint counts as not run. The copy
  keeps the sources' paths below the analysis root, with every `lombok.config` on the way from the
  root down to each source folder, so Lombok reads the project's configuration (a package folder's
  `fluent` accessors or log field name included), and those of the folders above the root up to one
  that sets `config.stopBubbling`; a relative `import` in a copied file is pointed at the file it
  names. A warning javac places on a Lombok annotation (`@SuperBuilder` or `@Builder` code that
  Lombok generates) is dropped: it is not in code the project wrote. With a `module-info.java` the
  sources compile as that module, with the modular jars of the class path on `--module-path` (and,
  if that fails, every jar), the sources other annotation processors generated (MapStruct,
  Immutables, Dagger) compiled along without their warnings being reported, and every file is
  linted. On the head, when the base produced a lint report in the same run (kept with a fingerprint
  of its compile inputs in `<build dir>/nitpicker-lint/` of the base checkout, Maven's
  `target/nitpicker-lint/`), the base's warnings are reused for files whose content is the same as
  on the base, so the report matches a full lint. They are reused only when the compile inputs match
  the base's: the javac version, the language level, the encoding, the compiler arguments (the
  checkout's folder left out), every `lombok.config` that applies to the sources and every class
  path and Lombok entry (a jar outside the project by name and size; a jar inside it, or a classes
  directory such as another project's, by its content), so a dependency bump that deprecates an API
  or a changed Lombok setting is reported in unchanged files too. An unchanged file whose classes
  use a class of a changed file, directly or through a subclass (read from the head's class files),
  is compiled again, so a method the change deprecated or a class the change made generic is
  reported where it is called. A constant javac inlined leaves no trace in the class files, so
  deprecating a `static final` constant is reported only in changed files. Without a base report or
  with other compile inputs the head lints every file. When the lint compile fails the run goes on:
  the report says so in a descriptive `javac/lint-not-run` notice that quotes the first error, and
  javac warnings are not checked in that run. When only the base failed, the head's javac findings
  under that module's main source roots (test source roots for the test lint) are reported but do
  not fail the gate: with no base report,
  nothing tells which of them the change added, and each one says so. When only the head failed, the
  run fails with a tool error: the change broke the lint compile. The notice says to fix what the
  lint compile reports, and ends with the exception route for `javac/lint-not-run` with the path
  `**`, for a project that cannot be linted this way.
- **Run time.** Each snapshot runs in a fresh worktree with a fresh report directory, so Gradle's
  up-to-date checks do not skip these tasks; what saves time is the differential lint. Measured on
  a project with 31 main files using Lombok and MapStruct (load about 40), the lint took 22.0 s for
  every file and 13.1 s with a one-file change; on a smaller project, 6.2 s and 3.9 s. Most of what
  is left is starting javac with the processor and class path.
- **forbiddenapis.** [forbiddenapis](https://github.com/policeman-tools/forbidden-apis) 3.10
  (Apache-2.0, one jar from Maven Central, pinned in the init script) reads the main bytecode
  against `rules/forbidden-apis.txt`. Each signature group has a tag that becomes the rule name
  (`thread-sleep`); the report is `forbidden-apis.txt`. The engine's `forbidden-apis` command writes it
  when it can read the signature file and find every class it names, and the jar runs otherwise (same
  findings; the engine scans every class folder where the jar reads only the first, and does not read
  type annotations inside method bodies). Source locations come
  from the class's debug line numbers; a field, parameter, return type, record component or
  supertype of a banned type is placed on its declaration in the source (comments and strings
  do not count); one forbiddenapis cannot tie to a line goes on its class's line, and generated
  members (lambdas, record accessors, Lombok accessors and builders of a reported field) are
  dropped. forbiddenapis reads type descriptors, so a generic argument such as `List<Date>` or
  `Map<String, Date>` is not reported. `new-thread` bans `Thread.start()`,
  `Thread.startVirtualThread` and `Thread.Builder.start`, so a `ThreadFactory` or
  `Runtime.addShutdownHook` may still construct a `Thread`. When the engine runs a module's PMD
  rules it also marks lines the context facts clear (`builds/rulesets/engine/marks/context-marks.json`,
  written to `context-marks.json`), and the finding on a marked line is dropped: `new-thread` for a
  thread started once in a start-up hook (`@PostConstruct`, a runner, `Lifecycle.start`), and
  `thread-sleep` for a sleep that paces a worker's polling loop, waits in a shutdown loop, or backs
  off in the `catch` of a retry loop of at most ten attempts, outside a `synchronized` section, a method that takes a `Lock`, and a
  request handler.
  Without the engine, or for Kotlin, nothing is marked. `legacy-date-time` skips a `Date`
  another API returns when `.toInstant()` follows the call right away, on that line or at the start
  of the next (`certificate.getNotAfter().toInstant()`), or it is converted with
  `map(Date::toInstant)`; any other call on a `Date` in the same line, such as `getTime()`, is
  still reported.
- **Duplicates.** The jscpd check is unchanged. `nitpickerCpd` runs PMD's copy-paste detector
  (BSD-style, already inside the pinned PMD) over main and test sources with identifiers and
  literals ignored and at least 100 tokens, so a copy with renamed variables is found. When jscpd
  (its plain run or its renamed-copies run) and CPD report the same clone (same two files, overlapping lines, jscpd's range ending at its
  start line plus `lines` minus one), only the CPD finding is kept, also when nitpicker then drops
  CPD's clone as boilerplate or as overlapping its own copy; in a module where CPD did not run or
  wrote no usable report, jscpd's clones stay, overlapping
  windows of one file pair are one finding, a block that overlaps its own copy is dropped, and so
  are clones made only of getters, setters, field declarations and field-assigning constructors
  or only of data rows (enum constants, `Arguments.of(...)` rows, literal lists, and constants
  built from literals with `Map.ofEntries`, `Map.of`, `List.of`, `Set.of`, `Stream.of` or
  `Arrays.asList`; any other row needs a number or a literal, so a run of calls such as
  `validate();` is code). The files of a duplication are sorted by path, so the order CPD lists them in
  does not matter, and the identity hashes the clone's token shape (its punctuation and
  operators, without names, literals and comments), so editing a name or a literal in a legacy
  copy keeps its identity. A legacy clone that shrinks (a statement inserted in one copy) or
  that jscpd splits in two is held at its base size, for jscpd and CPD alike, while most of each
  of its two copies is unchanged code that was part of that base clone: a new clone between the
  same two files fails when either copy is mostly added or edited lines, or lines that were not
  in a base clone of the pair (a pasted copy, or code joined by deleting what was between), or
  when it, with the other new clones of that pair, has more tokens than the base clone it came
  from.
  Both tools hold against the same pair (`pair:<a>|<b>:clone`, counted in tokens), so a legacy CPD
  clone that shrinks below CPD's 100 tokens and is then reported by jscpd is held too. Findings use
  the same tool and rule as jscpd (`duplicates/duplicate-clone`), with identities starting `cpd:` so
  they never match a jscpd finding; renaming one of the two files keeps a clone's identity even when
  the new name sorts the files the other way round; between two test files the message points at a helper or a
  `@ParameterizedTest`. The message ends with the exception route for
  `duplicates/duplicate-clone`. Both builds run CPD through `languages/java/gradle/CpdReport.java`
  (single-file source mode, with the pinned PMD on the class path) instead of `PmdCli cpd`, with
  the same settings and the same XML report, which it writes to the path given as its first
  argument. PMD 7.7.0 to 7.28.0 crash on common code with `Deque.peek().name is null`, and
  `PmdCli` still exits 0 without a report: the Java CPD lexer's constructor detector pushes a type
  on every `class` keyword, a class literal (`String.class`) followed by `}` leaves that type
  without a name, the next declaration without a modifier (a bare `class`, or any `enum`) keeps it
  on the stack, and the next `(` reads its null name. One file is enough
  (`static final Class<?>[] TYPES = { String.class }; enum Kind { X } void register() { }`), and
  the state also carries from one file to the next. The launcher reads each file as CPD would (CRLF and CR line ends become LF,
  a byte order mark is dropped), runs PMD's own Java token manager over that text first and
  overwrites every `class` token that directly follows a `.` token with `const`, at the token's
  place: comments between the two are skipped like PMD skips them, text inside comments, strings,
  text blocks and character literals is never a token, and a Unicode-escaped dot or `class` is
  translated as PMD translates it, so `// values.` followed by a `class` line keeps its `class`.
  `const` is a Java keyword no code uses, so it stays a keyword token like `class` and has the
  same length (an escaped `class` is padded with spaces), and the tokens, lines, columns and paths
  of the report do not move (an identifier such as `c$ass` would be ignored like any identifier
  and match `other.value`). On the PMD 7.7.0 sources of pmd-java and pmd-core the report equals
  `PmdCli`'s apart from the timestamp and the `codefragment` text, which shows the rewrite;
  nitpicker reads clone text from the source files instead. The launcher follows symbolic links
  and reads a file that two source roots reach once; a link loop, an unreadable file or directory,
  a missing directory argument, or a file whose rewrite throws is skipped with a line on stderr and
  listed in `cpd-skipped.txt`. A file PMD cannot lex (a stray `#`, or syntax PMD 7.7 does not know)
  is handed to CPD with the class literals before the error rewritten; CPD skips it and records an
  `<error>` in `cpd.xml`. The module then gets one descriptive `duplicates/cpd-skipped-paths`
  notice naming each of those paths once. Both builds take the launcher, its
  arguments (the report path, then the source roots) and what counts as a run from the `cpd`
  entry of `languages/java/builds/tools/tool-commands.json`: exit code 0 and a `cpd.xml` whose
  root is `<pmd-cpd>`. When CPD exits with another code or writes no XML report, both builds write its exit code (or signal) and stderr to
  `cpd-failed.txt` instead of `cpd.xml`; on Maven a `java` that cannot start or runs past the
  15-minute tool timeout writes the error code (such as `EACCES` or `ETIMEDOUT`) and message there
  instead of failing the run. The module then gets a `duplicates/cpd-not-run` tool-not-run finding
  that names its source roots and says how CPD ended: it exited with a code, was stopped by a
  signal, could not run, or did not finish within the tool timeout (an empty or non-XML `cpd.xml`
  gives the same finding). Its `notRunScope` lists the module's main and test source roots as
  project-relative directories. Maven writes each module's roots relative to the module, so the
  module folder goes in front of each root first; then a root that is the project folder itself
  becomes `.`, and a root that lies outside the project after that (absolute, or above the project
  folder) is left out. A module without source roots is scoped to its folder. When no directory in
  the project is left, the notice keeps its message but is not a tool-not-run finding: the code it
  did not check lies outside the project, and the guards drop every finding on a file outside the
  project (a finding's path must lie in the project, and one that does not would make the whole
  Java report fail to parse), so nothing in the comparison is left to relax. A failure on the base
  makes the head's CPD findings (identity `cpd:...`, from `notRunIdentityPrefix`) in those
  directories descriptive, and those on the exact head paths of the files renamed out of them, as
  long as they match no base finding; jscpd's clones there stay enforced, since jscpd ran. The directories themselves never follow a move: a
  module moved whole into an existing one relaxes only the moved files, and a module renamed whole
  that still fails gives a conservative tool error on the head, while the CPD findings of its
  renamed files stay descriptive. A legacy finding that matches a base finding stays unchanged and
  enforceable, so a failed run never shows it as resolved plus new. A failure on the head is a tool
  error unless a base notice of the tool with the same prefix has the same identity and path or
  those base notices together cover each of its directories. One file moved into a module
  that ran on the base therefore does not excuse that module failing on the head. The
  `javac/lint-not-run` notice is scoped the same way, to the module's main source roots (the test
  lint's, to its test source roots).
- **Cycles.** `java-coupling.mts` already has the class graph from jdeps. Each package in a
  strongly connected set of packages is one `package-cycle` finding, identified by the package
  name and placed on its first file, so growing a legacy cycle adds a finding for the new package
  only and shrinking it resolves findings without re-reporting the rest. The edge from a sealed
  type to the subtypes it `permits` is left out (`permits.txt` in the report directory, read by
  nitpicker from the `PermittedSubclasses` attribute of the main classes; a class file it cannot
  read is skipped), since a sealed hierarchy across packages is
  the intended form. Cycles between classes of one package are not reported: two-way references
  such as a parent and its children or JPA associations are normal.
- **Dependencies.** `nitpickerDependencies` writes `dependencies.json`: each
  `implementation` and `api` dependency with the names of its own artifacts (not those it brings
  in transitively) and whether a main class references a class in them. The references are read
  from the class files' constant pools, which include annotation and generic signature types, so
  a library used only for its annotations counts as used. A dependency with artifacts and no
  reference is `unused-declared-dependency`; starters, BOMs and platforms are never reported, nor
  are Quarkus artifacts (`io.quarkus`, `io.quarkiverse`) that the Quarkus build wires in: every Quarkus artifact of a module whose build writes
  `META-INF/quarkus-extension.yaml`, `quarkus-extension.properties` or `quarkus-build-steps.list`
  (a departure from `maven-dependency-plugin:analyze`, which reports them; the maintainers decided
  this in #3900), and
  `runtimeOnly`, `compileOnly` and test configurations are not checked. The finding sits on the
  build file. On a Maven build see [Maven builds](maven-builds.md) for which dependencies count.
  Versions are not checked: how a project pins its versions is its own choice.
- **Tests.** The test rules run on test sources only. `DisabledTest` (`@Disabled`, `@Ignore`, TestNG `@Test(enabled = false)`,
  `assumeTrue(false)`, `assumeTrue(!true)` and `assumeFalse(true)`, with the literal in any argument position (JUnit 4 takes the message first); JUnit has no focused-test annotation, so there is no
  focus rule), `AssertionInControlFlow` (an
  assertion or `verify` inside an `if`, `switch`, loop, `?:` or iterating callback (`forEach`, `map`,
  `filter`, `peek`, `anyMatch` and the like) of a test method: an empty collection runs no assertion.
  A loop over an enum's `values()` (also through `Arrays.stream` or `Stream.of`) always runs.
  Allowed: assert the whole collection at once, `assertAll(() -> ..., () -> ...)`, a
  `@ParameterizedTest` for a table of cases, and a loop that only builds data before an unconditional
  assertion; an `if` that only calls `fail` is fine). A branch, loop or callback in a helper method of the
  same file that a test calls (directly or through two more helpers) is reported on the helper's
  own construct, since an empty collection or an untaken branch passes silently there too. A loop with a literal count cannot run zero times and is fine
  (`for (int i = 0; i < 3; i++)`, `i <= 3`, a counting-down loop, `IntStream.range(0, 3)` and
  `rangeClosed`, also through `map`, `mapToObj` or `boxed`, but not through `filter`, `limit`, `skip` or
  `takeWhile`, which can leave no element), and so is `do ... while`. A for-each loop or an iterating callback is also
  fine over a literal with at least one element (`List.of("a", "b")`, `Arrays.asList(...)`, `Set.of(...)`,
  `Stream.of(...)`, an array initializer), over a local of the method declared once with such a literal and never
  assigned again (`String[] uris = { "http://a", "https://a" };`; for-each only), over a variable whose size the test asserted before the loop
  (for-each and `forEach` only: `assertEquals(3, rows.size())`, `assertFalse(rows.isEmpty())`, `assertThat(rows).hasSize(3)`, `isNotEmpty()`,
  `containsExactly(...)`), and when a variable the loop writes is asserted after it (a found flag or a counter).
  The guarding assertion must itself be unconditional. An `if` with an `else` in which both branches
  assert always asserts and is fine; an `else if` chain is still reported. A `break` or `return` inside such a loop
  can still skip an assertion; that is a known limit. An assertion is a call named `assert*`, Mockito `verify`,
  `verifyNo*`, `verifyZero*`, `should()` and `shouldHaveNo*`, `andExpect`/`andExpectAll`, or the Reactor
  and WebTestClient `verifyComplete`, `verifyError`, `verifyTimeout`, `expectStatus`, `expectBody`,
  `expectHeader`, `expectNext*`, `expectComplete`, `expectError*`; a call of a project helper such as
  `shouldRetry(x)` or `verifySignature(x)` is not read as an assertion,
  `TryCatchInTest` (use `assertThrows`; a `try` inside a lambda or an anonymous class is fine, and
  so is one whose every `catch` only rethrows, unless it throws a test-skipping exception such as `TestAbortedException`),
  `TautologicalAssertion` (`assertThat(true)`, `assertTrue(true)`,
  `assertEquals(1, 1)`; `assertEquals(a, a)` is a reflexivity test and is fine),
  `AlwaysFailingAssertion` (`assertTrue(false)`, `assertFalse(true)`: use `fail`), `MockedValueType` (a `String`, number,
  date, `Optional`, record or concrete collection such as `ArrayList` mocked or spied with `mock`, `spy` or `@Mock`; an
  interface such as `List` or `Map` may be mocked),
  `DroppedCallbackInTest` (an expression statement, or the body of a lambda handed to `run`,
  `forEach`, `ifPresent`, `execute`, `assertAll` or `assertThrows`, that calls a method whose result is
  a functional interface: a JDK combinator such as `Function.identity()` or `Comparator.comparing(...)`, or
  an unqualified or `this.` call of a method of the same file whose declared return type is `Runnable`,
  `Callable`, a `java.util.function` type, JUnit `Executable`, `ThrowingSupplier`, Spring Boot
  `ContextConsumer` or a `@FunctionalInterface` declared there; `Map.put`, `Thread.startVirtualThread` and
  qualified calls are not followed. A helper such as `assertMaxSessions(123)` that returns
  the assertion as a callback builds it and drops it, so the check never runs: pass it on or call it),
  `MessageAfterAssertion` (AssertJ `as`, `describedAs`, `withFailMessage` or `overridingErrorMessage` on
  the result of an assertion method such as `isTrue()` or `hasSize(1)`, when the message call ends the
  chain: the message only applies to what follows it, so set it first). Both read test sources only; main sources are not scanned, since a
  method returning a callback is normal there. Error Prone's `CheckReturnValue` already reports the other
  half of the same bug class, a bare `assertThat(x)` with no assertion. The Kotlin preset has both rules
  too, and `DroppedCallbackInTest` is the TypeScript `nitpicker/no-dropped-test-callback`; Python does not
  need it, since a dropped callable is legal there),
  `TestOrderDependence` (`@TestMethodOrder` other than
  `MethodOrderer.Random`, `@FixMethodOrder`, `@Order` on a test). A test class with `static`
  non-final fields or a static
  collection it changes is an `errorprone/NonFinalStaticField` or `pmd/MutableStaticCollection` finding
  like production code. A test with no assertion at all is still
  `pmd/UnitTestShouldIncludeAssert`. An assertion inside a lambda of the test counts (a transaction or
  context callback, `dynamicTest(name, () -> assertEquals(...))` in a `@TestFactory`), and so does a snapshot
  call (`toMatchSnapshot`, `matchesSnapshot`). An Awaitility condition and a Spring `MockRestServiceServer`
  `expect(...)` with a request matcher count as assertions too. A test is also taken as verified when it calls a method on an
  unannotated parameter and its class registers an extension (`@ExtendWith` or a `@RegisterExtension` field,
  other than Mockito's and Spring's) that implements `AfterEachCallback` or `AfterTestExecutionCallback`:
  a recorder that such an extension injects and compares after the test, as in golden-file suites. An
  extension registered only through a composed annotation is not seen. `pmd/UnitTestShouldUseTestAnnotation`
  (a public `test...` method without `@Test`) is not reported where a runner finds tests by name: a class that
  extends JUnit 3's `TestCase`, Lucene's `LuceneTestCase` or `RandomizedTest`, or that carries
  `@TestMethodProviders` or `@RunWith` of `RandomizedRunner`, `JUnit38ClassRunner` or `AllTests`. With such a
  runner, `pmd/TestClassWithoutTestCases` counts the public `test...` methods as test cases too. An assumption on a real condition (`assumeTrue(isLinux())`) and a test
  that only `verify`s a call are not reported: environment guards and verifying a `void` collaborator are
  legitimate.
- **Test honesty by preset.** The four checks that keep a test honest exist in every preset that
  has tests: a test with no assertion, a skipped or focused test, a fixed sleep, and an assertion
  that may not run.

  | Check                      | Java (Gradle and Maven)                | Kotlin                                | Python                                   | TypeScript and JavaScript                                         |
  | -------------------------- | -------------------------------------- | ------------------------------------- | ---------------------------------------- | ----------------------------------------------------------------- |
  | No assertion               | `pmd/UnitTestShouldIncludeAssert`      | `test-without-assertion`              | `test-without-assertion`                 | `vitest/expect-expect`                                            |
  | Skipped or focused test    | `pmd/DisabledTest` (no focus in JUnit) | `pmd/DisabledTest`, `pmd/FocusedTest` | `switched-off-test` (no focus in pytest) | `nitpicker/no-switched-off-tests`, `vitest/no-focused-tests`      |
  | Sleep in a test            | `pmd/FixedSleepInTest`                 | `pmd/FixedSleepInTest`                | `sleep-in-test`                          | `nitpicker/no-fixed-sleep-synchronization`                        |
  | Assertion that may not run | `pmd/AssertionInControlFlow`           | `pmd/AssertionInControlFlow`          | `conditional-assertion-in-test`          | `nitpicker/no-assertion-in-loop`, `vitest/no-conditional-in-test` |

- **Fixture.** `languages/java/guards/guards.e2e.test.mts` runs the Gradle tasks on
  `languages/java/adapters/fixtures/guards-project`, whose sources hold one violating and one clean
  sample per rule with a `// violation: <tool>/<rule>` marker, and expects exactly the marked
  findings (part of `npm run test:java`). The clean samples include a `@RequestParam Optional`
  parameter, an `HttpSecurity` bean method that throws `Exception`, a main-code rule in a test and
  a test rule's pattern in main code, the Spring Security methods that throw `Exception`, a generic
  cast after `instanceof`, a `try (lines)` on a variable, a `fail` guard and `assertEquals(a, a)`.
  `TypesTest` holds the javac lint's test-source case: raw types, unchecked operations and a
  redundant cast under a bare `@SuppressWarnings`, all reported (`maven-parity.e2e.test.mjs`
  expects the same five on Maven). The test also checks one message's exception route, and runs `guards-compile-modes`: PMD on its
  `legacy` module, compiled for Java 11 through `options.release`, and its `arguments` module,
  compiled for Java 11 through `--release` in the compiler arguments, where `InstanceofThenCast`
  and `CollectorsToList` must not fire, and the lint on modules with a javac plug-in (`-Xplugin`),
  `--enable-preview`, a module descriptor with a sealed type across packages, a source root
  outside the project and Lombok with a package folder's `lombok.config` and a `@SuperBuilder`
  warning; `maven-preset.e2e.test.mjs` lints the same modules with Maven, Lombok included. The
  `lint-not-run` path is unit-tested only: a source that breaks the lint compile breaks
  `compileJava` first.
- **Left out on purpose.** Lombok `@Data` (a record is the allowed form for data, but `@Data` on a
  JPA entity is common enough that blocking it needs its own decision), `java.util.Random`
  (`SecureRandom` is right for tokens, but a plain `Random` for sampling is legitimate and the
  tool cannot tell), and a path join that is checked after the fact in another method.
