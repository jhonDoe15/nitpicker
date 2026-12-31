# Error Prone and NullAway

Part of the [Java preset guide](../java-preset.md).

- **What runs.** `nitpickerErrorProne`, a dependency of `nitpickerJava`, compiles the main Java
  sources and those of every test source set (`test`, `integrationTest`, `testFixtures`, the same
  ones Maven compiles as test sources with build-helper's `add-test-source`) a second time with javac and Error Prone 2.50.0 (Apache 2.0) as its
  plugin, plus NullAway 0.14.2 (Uber, MIT), an Error Prone plugin for null safety. The task lives
  in `languages/java/gradle/errorprone/` (`error-prone.gradle`, applied by the init script to
  every `java` project, and the program in `report/`, `nitpicker.errorprone.ErrorProneReport`). It uses the classpath, annotation processors,
  compiler arguments and encoding of `compileJava` and of each test source set's compile task, writes classes only to
  the throwaway `build/nitpicker/errorprone/`, and leaves the regular compile and the consumer
  build alone. javac runs in its own JVM through `ErrorProneReport`, which Gradle and Maven compile once per JDK
  and source text into a cache folder, and which writes every diagnostic to `build/nitpicker/errorprone.json`. Error Prone and
  NullAway resolve from a detached configuration with their versions pinned in the init script's
  map, so a dependency-management plugin of the project cannot move them. A compile error in this
  second compile fails the task with javac's errors (a `tool-error` on the CLI path); it never
  becomes an empty report. Main sources with a `module-info.java` compile as that module on both
  builds: jars and class directories that are modules (`module-info.class`, also under
  `META-INF/versions/`, or an `Automatic-Module-Name`) go on `--module-path`, the rest on the class
  path, and when that compile fails it is retried with every library on `--module-path`, so a sealed
  type may permit classes in another package. Test sources compile on the class path, without the
  descriptor. Kotlin preset: Java sources only, like PMD and SpotBugs.
- **With the engine.** When nitpicker's engine runs, this compile starts only for the source sets and
  files where a check the engine does not run may report; see [When Error Prone starts](#when-error-prone-starts).
- **Why it is a separate compile.** Error Prone runs as its own javac pass on both build tools, not
  inside the project's compile. The pass uses `-XDcompilePolicy=simple` and
  `--should-stop=ifError=FLOW`, so javac goes on through flow analysis (where Error Prone's checks
  run) even when an earlier phase reported an error, and the diagnostics come back as a structured
  report. Its classes go to a throwaway directory and are never used. Attaching Error Prone to the
  project's own compile instead would need the findings to come from compiler diagnostics, the
  project's Error Prone arguments to keep their precedence, error-level checks not to fail the
  project's own build, and, on Maven, which has no user property for `compilerArgs` or
  `annotationProcessorPaths`, a build extension or a POM rewrite. That is a redesign for the few
  seconds the pass costs per module (5.8 to 6.0 s in total over the three modules of the Maven
  multi-module fixture, in a run of about 29 s), and Error Prone's own analysis would run either
  way. Gradle and Maven therefore behave the same: one compile for the build, one analysis pass for
  Error Prone. On Maven the pass runs side by side with the module's other tools (PMD, SpotBugs,
  Checkstyle, the format check, structure metrics, jdeps), so it adds little to the wall time.
- **Report and arguments files.** `ErrorProneReport <report.json> <checks.json> <arguments file>...`
  reads one arguments file per source set: javac arguments, then `--sources` and the sources, one
  per line, plus the lines that are not javac's (`--test-only`, `--own-classes=`, `--release=`,
  `--source=`, `--target=`, `--project-arg=`, `--errorprone-flag=`). The report is a JSON array of
  `{file, line, column, position, kind, message, classAnnotations}`: `position` is the one offset
  Error Prone reports, `classAnnotations` the annotations (meta-annotations included) of every
  class around it, innermost first.
- **Fix runs.** `--fix` runs the same task and the same runner with two more `--errorprone-flag=`
  lines, `-XepPatchChecks:<checks>` and `-XepPatchLocation:<folder>`. Error Prone then runs only
  the named checks and writes `error-prone.patch` into the folder. The runner appends a folder per
  compile (one per arguments file, and one more for the Lombok pass) so that the compiles of the
  main and test sources do not overwrite each other's patch. See
  [Error Prone fixes](../usage.md#error-prone-fixes).
- **A check that crashes.** When a check throws, Error Prone reports an unhandled exception with
  the `BugPattern: <Check>` it came from; the runner then turns that check off with
  `-Xep:<Check>:OFF` and compiles the source set again, for as many checks as crash, so the other
  checks' findings are kept. It then compiles the source set once more with only the crashed
  checks on and the files they crashed on in `-XepExcludedPaths`, so a crashed check still checks
  every other file; a file it crashes on in that compile is excluded too. Each file a check
  crashed on is one more report entry, `{crash, cause, file, line, ...}`, and each crashed check
  one `errorprone/check-crashed` tool error that names the check, the files and lines it crashed
  on (and so did not check) and the exception, and says that it is an Error Prone bug.
  A crash nitpicker knows as an Error Prone bug is a descriptive notice instead, so it does not
  change the exit code of a clean project: `UnnecessarilyFullyQualified` throwing a
  `ClassCastException` (`JCIdent` cannot be cast to `MemberSelectTree`), seen on classes with fully
  qualified Lombok annotations, and `IdentifierName` throwing a `SourcePositionException` while it
  builds the rename of a private enum whose name is not UpperCamelCase and that has a constant.
  For the latter nitpicker reports the `IdentifierName` finding itself, on the nearest enum
  declaration above the line of the crash. Any other crash of those checks stays a tool error.
  The two checks seen crashing on real projects, `ForEachIterable` and `FieldCanBeStatic`, are
  off (see below); a project that turns one back on gets this tool error where it crashes.
- **Which JDK.** Error Prone needs JDK 21 or newer. On Gradle the runner uses the JVM that runs
  Gradle when it is at least 21 and at least the JDK of every compile task's toolchain; otherwise
  it asks Gradle's toolchain service for a launcher of the version it needs (found locally or
  downloaded, like the project's own toolchains), and when there is none it fails with a message
  that says which JDK to install or how to let Gradle download it. With `--enable-preview` it runs
  on exactly the project's JDK, since only that JDK compiles its preview features. On Maven the
  runner uses the JDK Maven runs on (`JAVA_HOME`, else `java` on the PATH) when it is 21 or newer
  (with `--enable-preview`, always that JDK); otherwise it takes the installed JDK closest to 21
  from the `JAVA_HOME_<N>_X64`/`_ARM64` variables of hosted CI, the `jdkHome` entries of
  `~/.m2/toolchains.xml`, SDKMAN, `/usr/lib/jvm` and `/Library/Java/JavaVirtualMachines`, so a
  project on JDK 17 keeps working wherever a JDK 21 is installed. With none Error Prone is skipped
  alone, with a `tool-skipped` tool error that names the JDK it needs and where it looked; a
  missing `java` is reported as
  `java not found`.
- **Language level and options.** The runner mirrors the project's own form: `--release <n>` when
  the build uses `release`, `-source <n> -target <n>` when it uses source and target compatibility
  (a project on `-source 8` stays on 8). A `--release` next to an `--add-exports` of a JDK module
  (`java.*`, `jdk.*`) becomes `-source`/`-target`, which javac requires. Of the build's compiler
  arguments it keeps `--enable-preview`, the `-A` processor options and the module options javac
  takes (`--add-exports`, `--add-modules`, `--add-reads`); `--add-opens`, a runtime option, is
  dropped and so never changes the level. Argument files are
  written as UTF-8.
- **Maven.** Maven builds run the same `ErrorProneReport` from `languages/java/maven/errorprone/`
  after `mvn test`. The compiler settings come from the effective POM (`help:effective-pom`), so
  parents, `pluginManagement`, imported BOMs (Spring Boot's parent among them) and `${...}`
  properties are already resolved; the `default-compile` execution's configuration wins over the
  plugin's, and the test pass reads `default-testCompile` and `testRelease`, `testSource` and
  `testTarget` the same way. `compilerArgs`, `compilerArgument` (split at spaces) and
  `enablePreview` give the compiler arguments; an empty element such as `<release/>` counts as
  missing. With no level at all, `maven-compiler-plugin` 3.x compiles for its own default (1.5 to
  1.8, by version), which the runner gives javac as `-source 8 -target 8`, the oldest level JDK
  21's javac takes; plugin 4.x has no such default and javac's own applies. An `annotationProcessorPaths` entry without a version takes it from the effective
  `dependencyManagement`, as `maven-compiler-plugin` does; one with no version there, or an
  unresolved one, is a tool error that names the module and the coordinate, never a guessed
  version. Only modules that compile are read: an aggregator (packaging `pom`) compiles nothing,
  so its unresolved entries do not matter, as in Maven. Without
  `annotationProcessorPaths` the processors come from the classpath, as javac finds them. The main
  classpath ends with `target/classes`, so classes that code generators (protobuf, JAXB, OpenAPI,
  jOOQ, ANTLR) compiled there resolve; the module's own sources are compiled from source and take
  precedence over those classes. The runner turns `checks.json` into Error Prone flags, finds the
  project's packages from its classes, and decides the language level and kept options, so the two
  builds cannot drift apart; the Maven e2e test checks that both give the same findings.
- **Findings.** `languages/java/ingest/errorprone/errorprone.mjs`, through
  `languages/java/adapters/errorprone/java-errorprone.mts`: tool `errorprone`, rule the check
  name (`errorprone/FutureReturnValueIgnored`, `errorprone/NullAway`), every finding enforceable.
  The message is the diagnostic's first line plus Error Prone's `Did you mean ...` fix when it has
  one, rewritten by `ingest/errorprone/messages.mjs`: NullAway gets the allowed form (annotate with
  the `@Nullable` the project already uses, JSpecify's only when it uses none, and check before
  use, or give a non-null value), so no skill line is needed for it; `CheckReturnValue` says to use
  the result or make the method return void, without Error Prone's `@CanIgnoreReturnValue`,
  `verify(...)` and `var unused` alternatives; `JavaTimeDefaultTimeZone` says to inject a `Clock`
  or `ZoneId`; `DefaultCharset` says the result depends on the runtime and the JDK version (JDK 18
  made UTF-8 the default) and asks for the charset explicitly; a suggestion of punctuation alone
  (`'{'`, `'*'`) is dropped; and where the source set's compile classpath has no Guava
  (`guava`/`testGuava` in `manifest.json`), Guava suggestions are given in their JDK form
  (`IllegalStateException` for `VerifyException`, `List.of` for `ImmutableList.of`) or dropped,
  with the summary's Guava advice too. In the java preset, a finding of a
  check that can flag correct code ends with the exceptions route, in the same words as the other
  tools (`If this is intended, add {"rule":"errorprone/<Check>",...} to "exceptions" ...`, with the
  file as the path). Only findings in main sources of the checks in `certainBugs` in `checks.json` go without it: a
  curated list of ERROR checks whose finding in main code is a bug, not a severity filter (the
  ERROR checks left out, and why, are listed below). Findings in test sources always keep the
  route, since a test can build the broken case on purpose. `applyRuleMessages` adds the route
  after the identity is computed, so it does not change it. Diagnostics outside the main and test source roots (annotation-processor
  output) are dropped. Diagnostics with the same check, file, line, column and message are one
  finding, and the `class is an internal JDK API` diagnostic `SunApi` adds at the `.class` of a
  literal it already reported is dropped; different columns or messages on a line stay apart. Identity: a hash of the check and the
  message's first line, with
  every line reference (`line 18`, `line(s): 1193, 1211`, `lines 1052 and 1060`) reduced to `line`
  (`withoutLineReferences`, which PMD's subjects use too), and `#2`, `#3` for repeats in one file in source order; no line, no path and
  no `Did you mean` text, so moved or reformatted code stays baselined and a renamed file follows
  the rename map.
- **Policy: every check that catches a bug class or names one allowed form.** All 641 checks of
  2.50.0 were reviewed, including the off-by-default, experimental and suggestion-level ones
  (`reviewedChecks` in `checks.json`, with the reviewed Error Prone and NullAway versions under
  `reviewed`; a unit test fails when the init script or the Maven path pins other versions, and
  the e2e test fails when the jar's checks differ from the reviewed ones). On: every ERROR and
  WARNING check Error Prone enables by default except 10, plus 106 of its off-by-default checks (for
  example `FieldCanBeLocal`, `IdentifierName`,
  `PrivateConstructorForUtilityClass`, `RedundantThrows`, `CheckedExceptionNotThrown`,
  `ThrowSpecificExceptions`, `NonFinalStaticField`, `BanSerializableRead`,
  `UseCorrectAssertInTests`): 592 checks. A check is off only when another check that is always on
  reports every case it does at the same place, it fights another tool, needs an annotation library a project would add only for it (Error Prone's own
  annotations, Guava, auto-common), flags legitimate code with no allowed form, or picks one of two
  forms that are both valid conventions (`var` or the explicit type, `final` on parameters and
  locals or not, `getClass()` or `instanceof` in `equals`, an if-chain or a `switch`): those are
  never flagged. One-way rules stay on, such as `StatementSwitchToExpressionSwitch`,
  `UnnecessarilyFullyQualified`, `NegativeBoolean`, `UnnecessaryTestMethodPrefix` and
  `UnnecessaryStaticImport`. Checks for libraries a project does not use (Guice, Dagger,
  AutoValue, Flogger, Truth, protobuf, Android) stay on: they cost nothing and fire only where the
  library is used. Error Prone's severities do not matter: everything is reported as a warning
  (`-XepAllErrorsAsWarnings`) and every finding is enforceable. The checks that are off are below.
- **Results of the project's own methods.** `CheckReturnValue` runs with `Packages` set to the
  project's top-level packages (the shortest packages holding its main or test classes; Error
  Prone matches subpackages too), so ignoring the result of any of the project's own methods
  fails, in main and test code, test-only packages included. The message asks to use the result
  or make the method return void; a value dropped on purpose can still be assigned to
  `var unused = ...` (PMD's unused-variable rules skip names starting with `unused`). A fluent
  method is the exception, as with Error Prone's `@CanIgnoreReturnValue`: when every declaration
  with the called name and parameter count, in the compiled sources of every module of the
  project (main, test and generated, such as OpenAPI DTOs), returns only `this`, `(T) this` or a
  `self()` that does, calling it as a statement is not reported
  (`adapters/errorprone/fluent/fluent-returns.mts`). A record component counts as a zero-argument
  declaration that returns a value. A method with another return, an overload with the same name
  and count that returns something else, or one without compiled source (a library or a class
  file, and Lombok-generated chain setters and `@Builder` methods) keeps Error Prone's own
  decision.
  In test sources, a method whose result is ignored at 20 or more call sites is reported once, at
  the first site in path order, with the number of other sites: a call repeated that often in tests
  is made for its effect, as in a recorded (golden-file) suite where the call is the checked action,
  so the finding asks to declare that once with `@CanIgnoreReturnValue` or to use the results
  (`adapters/errorprone/floods/ignored-result-floods.mts`). The sites are counted by the call text
  of the message (`get(...)`), over all test source sets of the project; main sources keep one
  finding per call.
- **NullAway.** Main sources only: a test that passes `null` on purpose to check the failure is
  legitimate. `AnnotatedPackages` is the project's main packages: its code is non-null unless
  marked, and a field, parameter or return value that may be null carries a `@Nullable` (NullAway
  accepts any annotation of that simple name, so whichever one the project uses is right and never
  flagged; JSpecify's `org.jspecify.annotations.Nullable` is the one to add when it has none, and
  Spring Framework 7 already depends on it). Libraries without nullness annotations are trusted.
  Fields a framework sets are not reported as uninitialized (the `nullAway` options in
  `checks.json`): `@Autowired`, `@Value`, `@Inject` (javax, jakarta, Guice), `@PersistenceContext`,
  Mockito's `@Mock`, `@InjectMocks`, `@Spy` and `@Captor`, Spring Boot's `@MockBean`, `@SpyBean`,
  `@MockitoBean` and `@MockitoSpyBean`, the fields of a JPA `@Entity`, `@Embeddable` or
  `@MappedSuperclass` class (NullAway's `ExternalInitAnnotations`: its methods are still checked),
  and fields a `@PostConstruct` method sets. A plain bean whose field
  only a setter assigns keeps the finding. Without main classes in a named package,
  `CheckReturnValue` keeps its defaults and NullAway is off.
- **RequireExplicitNullMarking.** NullAway's check that each top-level class is `@NullMarked` or `@NullUnmarked` itself, in its
  package or in its module. It is silent at its default suggestion level, so it exists only in a project that turns it on
  (`-Xep:RequireExplicitNullMarking:WARN` or `-XepAllSuggestionsAsWarnings`); the engine then runs it, reading a
  `module-info.java` among the sources.
- **JSpecifyUnrecognizedAnnotationLocation.** NullAway's check that a JSpecify `@Nullable` or `@NonNull` stands where
  JSpecify gives it meaning (not on a primitive, a local variable's root type, a cast, a class declaration, and so
  on). It is also silent at its default suggestion level, so it runs only in a project that turns it on, and then on
  the engine; a project that sets its `CheckLocalVariableRootType` option keeps it on Error Prone.
- **Annotated classes.** The runner records, for every diagnostic, the annotations of every
  class around it (so a nested or anonymous class of an exempt class is exempt too),
  meta-annotations included (`classAnnotations` in `errorprone.json`,
  so `@SpringBootApplication` also lists `@SpringBootConfiguration` and `@Configuration`).
  `classExemptions` in `checks.json` names the checks a class annotation rules out, and those
  diagnostics are dropped; the table below gives the reason for each. `IdentifierName` also spares
  a class named the way Maven's Failsafe plugin finds integration tests (`AdderIT`, `ITAdder`,
  `AdderITCase`; `exemptions/test-class-names.mts`).
- **No inline escape.** Error Prone honors `@SuppressWarnings`, because Lombok marks the members
  it generates with `@SuppressWarnings("all")` and Error Prone must skip them. The inline
  suppression scan reads the source the project wrote, where Lombok's annotations are not, and
  reports as `errorprone/InlineSuppression`: every `@SuppressWarnings` value that would silence a
  check nitpicker runs (its name or an alternative name such as `"dep-ann"`, the `suppressible`
  list in `checks.json`) or NullAway (`"NullAway"`, `"NullAway.Init"`); `@NullUnmarked`, which
  turns NullAway off for the code under it; and a `@CanIgnoreReturnValue` annotation the project
  declares itself (any one not from `com.google.errorprone.annotations`), which Error Prone honors
  by simple name. `"all"` and `"unused"` are already `pmd/InlineSuppression`. So a suppression
  still fails the gate, as with PMD. Code that is right despite a check takes an exception:
  `{ "rule": "errorprone/<Check>", "paths": [...], "reason": "..." }`.
  `SuppressWarningsWithoutExplanation` stays on, with a message that asks to explain an existing
  suppression in a comment and says it is not a reason to add one.
- **Lombok.** Lombok runs as an annotation processor of the second compile (Gradle's
  `annotationProcessor` path, Maven's `annotationProcessorPaths` or classpath), so `@Data`,
  `@Builder`, `@RequiredArgsConstructor`, `@Slf4j` and the rest compile. Lombok gives generated
  members the position of the annotation or field that asked for them. With Lombok on the processor path,
  `ErrorProneReport` parses each file once more without processors and leaves out every Error Prone
  finding whose position only trees the plain parse does not give hold (the trees Lombok added); a
  position a written tree shares, such as a class annotation, keeps its findings. While Error Prone checks a
  file, each member Lombok added and marked (`@lombok.Generated` or `@SuppressWarnings("all")`) sits at a
  whitespace offset of its own, so a finding on it is left out even where it shares a position with a
  written field (NullAway's stay, at the member's own position). Over Lombok 1.18.46's
  own transformation tests this drops 536 findings of 10 checks and none on written code: the 533 the
  parity runner marks generated, and 3 `ReturnValueIgnored` on the calls `@Cleanup` and `@ExtensionMethod`
  write.
  NullAway's findings stay, since a field a generated constructor leaves uninitialized is fixed in the
  written code; `languages/java/adapters/errorprone/lombok/` drops only NullAway's passed or returned
  `@Nullable` exactly at the `@` of an annotation Lombok processes (an explicit list of Lombok's
  annotations, resolved as javac does: a single-type import, then a type of that name declared in the
  file or its package, then `import lombok.*;`, so a project's own `Data` annotation is not Lombok's;
  never inside a comment; the offset is counted in the source decoded with the compile's `-encoding`).
  The sources whose nearest `lombok.config` (walking up from each source's directory until
  `config.stopBubbling = true`) sets `lombok.addSuppressWarnings = false` are compiled in a pass of
  their own, against the build's classes, with the checks listed under `lombokUnsuppressedOff` in
  `checks.json` off: `StringConcatToTextBlock` and `StatementSwitchToExpressionSwitch`, which crash
  on Lombok's generated code, and `UnnecessarilyFullyQualified`, `UnrecognisedJavadocTag`,
  `MissingBraces`, `MissingSummary` and `MultiVariableDeclaration`, which then report generated
  code at the annotation or field. The other sources keep every check, and the run does not fail.
- **Reactor `using`.** `StreamResourceLeak` looks only for try-with-resources.
  `adapters/errorprone/reactive/` drops its diagnostic when the flagged call is the resource
  supplier of `Flux.using` or `Mono.using` (a lambda whose body is that expression, or a block that
  only returns it) and the cleanup argument closes the stream: `BaseStream::close`,
  `Stream::close`, `AutoCloseable::close` or another type's `::close`, or a lambda that calls
  `close()` on its parameter. For `usingWhen` the resource is any publisher built around the call
  and one of the async cleanups must close. A cleanup that does not close, a bound reference
  such as `holder::close`, a stream opened in the mapper or outside `using`, and a source that
  does not use Reactor's `Flux` or `Mono` keep the finding.
- **Overlaps.** Where Error Prone, PMD, SpotBugs or Checkstyle report the same issue, it is
  reported once: every tool stays on, and after policy a finding is dropped only while the finding
  that stands for it (its primary, in the same line, member, Javadoc comment, class, field or
  file) is reported, so an exception for the primary or a primary tool that did not run brings it
  back. The pairs, the
  scopes and what "once" covers are under "Overlaps between the tools" below.
- **Measured** (findings on the whole project, main and test code): 130 on a 57-file Maven
  calculator project built with Gradle and 46 on Spring PetClinic, against 68 and 41 before the
  overlap checks were turned back on. The rise is checks that now stand for another tool's finding
  on the same code: on the calculator `LongLiteralLowerCaseSuffix` 37, `SystemOut` 17,
  `WildcardImport` 7 and `MissingOverride` 3 in place of Checkstyle's `UpperEll` 37 and
  `AvoidStarImport` 10 and PMD's `SystemPrintln` 14 and `MissingOverride` 3; on PetClinic
  `SystemOut` 5, `EmptyBlockTag` 4, `WildcardImport` 2, `InterruptedExceptionSwallowed` 1,
  `MissingOverride` 1 and `MissingSummary` 1 in place of their PMD and Checkstyle twins, plus
  `AnnotationPosition` 1. `MethodCanBeStatic` (2 and 7) and `ThrowsUncheckedException` (0 and 3)
  are off. Over all tools the enforceable findings went from 2875 to 2871 on the calculator and
  from 4037 to 4028 on PetClinic. The `gradle-project` fixture has 1 (`UnnecessarilyFullyQualified`)
  and the `spring-project` fixture 1 (`MissingOverride`) before it held the Spring rule examples. NullAway alone: 6, 4, 0 and 0, nearly all
  `@Nullable` values returned or passed where a non-null one is declared.
- **Cost.** A second compile of main and test sources: about 6 s on the fixtures and 30 s on the
  calculator and PetClinic, most of it JVM start-up and Error Prone's own class loading.
- **Limits.** A project whose own build already runs Error Prone gets nitpicker's run in
  addition; its Error Prone jars are taken off the processor path of the second compile.
- **Tests.** `ingest/errorprone/errorprone.test.mjs` (sample report, schema validity, line-shift and
  suggested-fix stability, one finding with a stable identity for a repeated diagnostic),
  `adapters/errorprone/java-errorprone.test.mts` (paths, source roots, missing report, the
  exceptions route on test findings of certain bugs too, JDK forms without Guava, Lombok-generated
  diagnostics, streams closed by `Flux.using`),
  `adapters/errorprone/reactive/closed-supplier.test.mts` (which suppliers and cleanups count),
  `adapters/errorprone/exemptions/class-exemptions.test.mts` (which class annotations spare which
  checks), `adapters/overlaps/static-overlaps.test.mts` (each pair drops its secondary in its scope
  and not outside it, and the table has no cycle), `resolved-overlaps.test.mts` (the cross-tool
  lines left on the probe, the partial-coverage cases kept, the order with policy, the docs list),
  `java-spans.test.mts` (classes, members and fields at a line), `ingest/errorprone/messages.test.mjs`
  (message rewrites, Guava suggestions without Guava), `adapters/errorprone/lombok/lombok-generated.test.mts`
  (which NullAway findings count as generated),
  `adapters/errorprone/checks/checks-policy.test.mts` (reviewed versions equal the pinned ones on
  Gradle and Maven, every list names reviewed checks, sorted, and every check turned off, kept on
  the exceptions route or spared in annotated classes is documented below),
  `maven/errorprone/maven-compiler.test.mjs` and `maven/jdk/maven-jdk.test.mjs` (Maven compiler settings,
  processor-path errors, the JDK check), `suppressions/errorprone/errorprone-escapes.test.mts` and
  the inline suppression cases in `suppressions/java-suppressions.test.mts`, and, in
  `npm run test:java`: `adapters/errorprone/error-prone.e2e.test.mts` (an ignored `Future`, ignored results
  of the project's methods in test code, a test-only package included, a returned `null` and a
  setter bean's field in main code, and no NullAway finding for `@Autowired`, `@Value`, a JPA
  entity's fields or a `null` passed in a test, while the entity's `null` return is reported; a
  utility class is reported and a `@SpringBootApplication` or `@Configuration` class is not; a
  `@SuppressWarnings` in main code is honored; the regular classes are byte-identical; a source that
  only the second compile sees fails the build with javac's error and no report; projects on
  `--enable-preview` with `--release`, an `--add-exports` of `java.base`, and `-source`/`-target 8`
  compile), `adapters/errorprone/lombok.e2e.test.mts` (a Lombok project on Gradle, on Gradle with
  `lombok.addSuppressWarnings = false`, and on Maven runs the whole preset with no tool error and
  only the findings in written code, `import lombok.*;` with a `@Deprecated` method included),
  `adapters/errorprone/checks/checks-catalog.e2e.test.mts` (loads the pinned jar's checks: the
  reviewed set is the jar's, `enable` names off-by-default checks and `disable` on-by-default ones,
  `certainBugs` plus the documented ERROR checks are exactly the enabled ERROR checks,
  `suppressible` is every name of every enabled check),
  `maven/errorprone/maven-errorprone.e2e.test.mts` (a Spring Initializr style build with a local
  parent under `spring-boot-starter-parent`, MapStruct's processor configured in the parent's
  `pluginManagement` with a property version, Lombok's appended in the child with no version, and a
  class compiled into `target/classes` before the regular compile), and
  `maven/preset/maven-preset-parity.e2e.test.mjs` (the same findings, Error Prone's included, from a Maven and a
  Gradle build of the same sources). The JDK choice on Gradle was checked by hand: Gradle on JDK 17
  runs Error Prone on a JDK 21 launcher, and a project with a JDK 25 toolchain on a JDK 21 Gradle
  runs it on JDK 25.
- **Updates across a suspension.** The TypeScript, Python and Kotlin presets report shared state
  updated from a read made before an `await` or a suspend call (see
  [the matrix](../../spec/checks.md#updates-across-a-suspension)). A Java expression cannot suspend, so
  that rule has no Java form. The related lost update between threads is covered where one
  statement shows it: `errorprone/NonAtomicVolatileUpdate` (on, as Error Prone enables it by
  default) reports `++`, `--` and compound assignments of a `volatile` field, and SpotBugs, which
  runs at `-effort:default -medium` with no detector excluded, adds `IS2_INCONSISTENT_SYNC` (a field
  read or written both with and without its lock) and `AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE`;
  its `VO_VOLATILE_INCREMENT` gives way to the Error Prone finding on the same line. A plain field
  updated from a blocking call (`this.total += future.join()`) is reported by none of them.

## Large projects

- **Slices.** `ErrorProneReport` splits the sources of each compile into up to
  `-Dnitpicker.errorprone.workers` slices of about equal size (at least 40 files each) and compiles
  them on that many threads of its one JVM. A slice sees the other slices through the project's
  own compiled classes on its class path, as the Lombok split already does, and keeps its own
  patch directory. Maven passes the size of the tool pool and gives the runner's JVM the heap of two
  pool slots (`-XX:MaxRAMPercentage` and `-XX:GCTimeRatio=4`, ahead of the slot share in `JDK_JAVA_OPTIONS`); Gradle passes
  the number of cores and its JVM gets the slot share in `JDK_JAVA_OPTIONS`.
- **The build's own compiler arguments.** On Gradle the runner gets `options.allCompilerArgs`, so
  arguments a `CommandLineArgumentProvider` adds count too, and a `--module-path` (or `-p`) the build
  passes that way is merged into the module path the runner builds from the classpath. When Error
  Prone still cannot compile sources the build's own compile compiled, the module gets a
  `tool-skipped` note for Error Prone with the first lines of the cause, and the other tools'
  findings are kept. On commons-lang (646 files) the run took 71 s on 4 workers instead of 116 s,
  with the same 8027 diagnostics.
- **`Immutable` only when it can match.** The check walks every supertype of every class, which
  takes minutes on deep interface hierarchies (javaparser-core: over 15 minutes). It reports only
  types annotated with `com.google.errorprone.annotations.Immutable` and their subtypes, so the
  runner turns it off (`-Xep:Immutable:OFF`, before the project's own flags, which can turn it back
  on) when that annotation class is on neither the class path nor the module path and no source
  names it. A library that uses the annotation brings its jar (`error_prone_annotations`) along, as
  Guava does.
- **Time limit.** `-Dnitpicker.errorprone.deadline=<epoch ms>` (Maven: the command limit less half a
  minute; Gradle: the run's deadline) stops the compile when it is not done in time. The runner
  then writes an empty report and `errorprone-skipped.txt` with the reason, so only Error Prone's
  findings are lost, as an `Error Prone did not run` tool error, and the other tools of the Java
  analyzer still report.

## When Error Prone starts

With nitpicker's engine binary for the platform (`engine/README.md`, "In a Java run"), the Error Prone step asks the
engine first, per source set (one arguments file each), and starts Error Prone only where a check the engine does not
run may still report. The sets of a module that share the engine's build-wide settings are answered by one engine
process (`java-module`), each set with its own settings, class path and findings, exactly as its own call would give
them. The engine runs:

- NullAway, on main sources only, with `AnnotatedPackages` set to the packages of the module's own classes, as the
  Error Prone run sets it.
- Every check of `languages/java/gradle/errorprone/engine-checks.json` that the runner turns on for the source set,
  unless the project raises it to `ERROR` with `-Xep:<Check>:ERROR` (the runner passes `-XepAllErrorsAsWarnings`, so
  only a project flag does that; a check Error Prone does not let a project turn off stays on the engine at `ERROR`)
  or sets a `-XepOpt` key the check reads. NullAway's companion checks run only when the project raises them above
  their default suggestion level. Check levels, `-XepOpt` keys with known readers, `-XepExcludedPaths`,
  `-XepDisableWarningsInGeneratedCode` and `-XepCompilingTestOnlyCode` on test sources are followed on the engine.

On Gradle the step is two tasks: `nitpickerErrorProneEngine` reads the build model and runs the engine on a worker,
then `nitpickerErrorProne` resolves Error Prone's jars only when a source set is left for Error Prone, and runs it. A
build's own `dependsOn`, `mustRunAfter` and `shouldRunAfter` on `nitpickerErrorProne` apply to the engine step too,
`-x nitpickerErrorProne` leaves both out, and turning `nitpickerErrorProne` off (`enabled = false`) skips both. An
`onlyIf` or a `doFirst` on `nitpickerErrorProne` takes effect after the engine step has read the sources; one that
must change what Error Prone compiles goes on `nitpickerErrorProneEngine`. An `onlyIf` on `nitpickerErrorProne` alone
does not stop the engine step, which still runs and rewrites the report files in `build/nitpicker`; to skip Error
Prone, put it on `nitpickerErrorProneEngine`. When the engine step is skipped, `nitpickerErrorProne`
runs no checks and writes an empty report, so the build goes on with no Error Prone findings.

For every other check that is on, the engine says for each file whether the check can report there, and it hands a
file back for one of its own checks when it cannot answer for that file exactly. The step then gives each source set
one of three plans:

- **none**: Error Prone does not start for the source set. Its findings are the engine's. The reason is
  `the engine ran every check that can report there`, or, when the engine handed files back and nothing else would
  start Error Prone, `the engine cannot check these files exactly for the checks named, and Error Prone does not start
  for them`, with the files and checks it handed back (see below).
- **narrowed**: Error Prone compiles only the files where a remaining check may report (one the engine does not run,
  or one the project turns on under a name Error Prone does not know), with only those checks on, and the handed-back
  files and checks with them, against the build's own classes. A file the engine cannot read (a syntax error its
  parser does not accept, an engine pass that panics on it, nesting past its depth limit) is handed back with every
  check, and the engine's findings in the other files are kept. If that compile reports an error, the runner compiles the whole source
  set with the same checks. Every file is compiled when the processor path brings an Error Prone check plugin other
  than NullAway. A check the project turns on under a name Error Prone does not know (a plugin may own it) stays with
  Error Prone and may report in every file. Turning a check off by name also turns off the checks that carry that
  name (`CheckReturnValue` and `ReturnValueIgnored` carry each other's), so when no level flags keep only the planned
  checks, the narrowed compile also runs the checks of the whole run that share a name with them, at the whole run's
  levels. If even that cannot settle, it runs every check of the whole run on the narrowed files (with Immutable off
  when the whole run has it off, since a narrowed compile leaves it on). Either way the
  engine's findings for those checks in the compiled files are dropped and Error Prone reports them, so the findings
  stay those of a whole run.
- **whole**: Error Prone compiles every file with every check, and the engine reports nothing for the source set.
  The reasons, as the step writes them:
  - `no engine`: `NITPICKER_ENGINE=off`.
  - `no jmods or lib/modules`: the JDK Error Prone runs on has neither, so the engine cannot read the JDK's classes.
  - `the project sets the Error Prone option <flag>`: a `-XepOpt` key no check is known to read, an
    `-XepExcludedPaths` pattern that is not a plain regular expression, or another flag the engine does not follow.
  - `Error Prone refuses the project check levels`.
  - `it runs Lombok <version>, outside the versions compared with Error Prone (<lowest> to <highest>)`: the range is
    `TESTED_LOMBOK` in `languages/java/builds/spotbugs/processors/processor-whole.mts`.
  - `it runs Lombok next to an annotation processor that may rewrite classes`, and
    `it runs Lombok under a lombok.config that does not mark what Lombok writes`.
  - `it runs annotation processors and ...`: the project compiles with `-proc:none` or `-proc:only`, the build names
    no class folders to compare the classes with, or the folder the processors write sources to is missing.
  - `a class file does not match its source (<class>)`: a processor changed a class it did not only add.
  - Any error of the engine on the source set, with its text, for example the engine stopping on a source encoding
    it cannot decode as the JDK does.

**Handed-back files do not start Error Prone (#4500).** A file the engine hands back (it cannot answer a check there
exactly, cannot read the file, knows Error Prone crashes on it, cannot model a Lombok rewrite in it, or a `-Werror`
recompile decides a suggestion) no longer starts a narrowed Error Prone compile on its own. The source set's plan is
`none`, and the engine's rows of each handed-back check in each handed-back file are dropped, since the engine cannot
answer them exactly: those findings are lost, not moved, so a file with a `_LombokRewrite` row gets no Error Prone
findings at all. The record lists the files and checks under `handedBack`, and the run note names them (the first 10,
then a count): `Not checked: some Error Prone checks in 2 files of main of module core, because the engine cannot
check them exactly and Error Prone did not start: core/src/main/java/A.java (MissingFail), ...`. Starting with
`Not checked: ` puts the note in the run's summary as well as in the report's notes. A check that Error
Prone crashes on keeps the engine's rows in every other file, as Error Prone's own rerun without the crashing file does.
When a remaining check starts Error Prone for the source set anyway, the handed-back files and checks go to that compile
as before. `NITPICKER_ERRORPRONE_HAND_BACKS=compile` brings back the narrowed compile for handed-back files; it is meant
for parity work, and `scripts/errorprone-skip/skip-compare.mts` sets it. On the rc.5 Spring Boot run these compiles took
67 of 1,129 files in 30 source sets, about 290 CPU-s.

The plan of every source set is written to `errorprone-plan.json` beside `errorprone.json` in the module's report
folder, as `{set, plan, reason, files, of, checks}` (plus `handedBack: [{file, checks}]` for handed-back files that did
not start Error Prone): `files` of `of` sources go to Error Prone, `checks` are the ones it runs (`*` for all), and for
a narrowed plan `reason` lists those checks. A narrowed plan that runs more checks than the engine planned also has
`planned`, the planned ones, and its note names them. The Java analyzer turns each record into one note of the run,
listed under `Notes:` in `report.txt` and in `notes` of the `--json` output, on Gradle and Maven alike, for example
`errorprone (head): Error Prone compiled 73 of 267 files of main of module core for 5 checks the engine does not run:
...`, `Error Prone did not start for test of the project: the engine ran every check that can report there.` or `Error
Prone compiled all 40 files of main of module app: no engine.` Source sets with no files get no note, and notes never
fail the run. The engine's findings go to `errorprone-engine.json`, in the shape of `errorprone.json`, and both are read
together.

`languages/java/adapters/java-e2e/errorprone-start/` keeps this honest: a default run of the in-repo Spring fixture
(Gradle) and of the legacy parser fixture (Maven) must plan `none` for every source set, leave `errorprone.json`
empty, and report the same Error Prone rows as a run with `NITPICKER_ENGINE=off`. A new check or hand-back on those
fixtures fails it: a hand-back no longer starts Error Prone, but it drops the engine's rows there.

Measured on 2026-12-09, before #4500 (the narrowed plans below were hand-backs and remaining checks), with
`nitpicker --all --quick --analyzer java` on 4 cores, where the step runs beside the module's other Java tools (engine
built from the same commit):

| Project (Maven) | Plan with the engine                                                     | Error Prone step, engine off | Engine on: engine + Error Prone | Whole run, off / on |
| --------------- | ------------------------------------------------------------------------ | ---------------------------- | ------------------------------- | ------------------- |
| jsoup           | main 8 of 102 files, test 20 of 111 files narrowed                       | 98 s                         | 74 s + 8 s                      | 150 s / 129 s       |
| commons-lang    | main 73 of 267 files narrowed; test whole (`-proc:none` with processors) | 164 s                        | 41 s + 74 s                     | 243 s / 201 s       |

On these two projects the findings are not yet the same either way (#3312). With `NITPICKER_ENGINE=off`
every source set compiles whole on Error Prone, as described above.

## Checks that are off

`Default` is Error Prone's own default for the check.

| Check                            | Default | Why it is off                                                                                                                                                                                                                             |
| -------------------------------- | ------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `AddNullMarkedToClass`           | off     | NullAway already treats the project's packages as null-marked, so the annotation (and a JSpecify dependency) adds nothing                                                                                                                 |
| `AddNullMarkedToPackageInfo`     | off     | Same as AddNullMarkedToClass: NullAway's AnnotatedPackages already covers the project's packages                                                                                                                                          |
| `AnnotateFormatMethod`           | on      | Its allowed form is Error Prone's @FormatMethod, a dependency nitpicker does not ask for                                                                                                                                                  |
| `AnnotationMirrorToString`       | off     | Its allowed form is auto-common's AnnotationMirrors, a dependency nitpicker does not ask for                                                                                                                                              |
| `AnnotationValueToString`        | off     | Its allowed form is auto-common's AnnotationValues, a dependency nitpicker does not ask for                                                                                                                                               |
| `AvoidObjectArrays`              | off     | Its allowed form for returned arrays is Guava's ImmutableList, and pmd/UseVarargs already proposes another form for array parameters                                                                                                      |
| `BooleanParameter`               | off     | Asks for /* name= */ comments on literal arguments; the clearer fix (an enum or a named method) is outside its message                                                                                                                    |
| `CanIgnoreReturnValueSuggester`  | off     | Its allowed form is Error Prone's @CanIgnoreReturnValue, a dependency nitpicker does not ask for                                                                                                                                          |
| `CannotMockFinalClass`           | off     | Mockito 5's default inline mock maker mocks final classes, so it flags working tests                                                                                                                                                      |
| `CannotMockMethod`               | off     | Mockito 5's default inline mock maker mocks final methods, so it flags working tests                                                                                                                                                      |
| `CatchingUnchecked`              | off     | pmd/AvoidCatchingGenericException already flags catch (Exception), and this check's fix (catch RuntimeException) is forbidden there too                                                                                                   |
| `ConstantField`                  | off     | Static final fields that are not deep constants (mutable collections, loggers) may be named in CONSTANT_CASE or lowerCamelCase, Google style's choice that IdentifierName accepts; this check forces CONSTANT_CASE                        |
| `DoNotCallSuggester`             | on      | Its allowed form is Error Prone's @DoNotCall, a dependency nitpicker does not ask for                                                                                                                                                     |
| `EmptyIf`                        | off     | errorprone/UnnecessarySemicolon, which is always on, reports every if (c); at the same position with a clearer fix                                                                                                                        |
| `EqualsGetClass`                 | on      | getClass() and instanceof in equals are both valid conventions, with different semantics for subclasses                                                                                                                                   |
| `EqualsMissingNullable`          | off     | Nullness is NullAway's job here; this check only asks for an annotation                                                                                                                                                                   |
| `FieldCanBeFinal`                | off     | pmd/FieldCanBeFinal reports the same fields from the parse PMD already does; this check alone cost about 85% of Error Prone's time on a 100k-line module. It still runs when `--fix` applies its fix                                      |
| `FieldCanBeStatic`               | off     | Crashes Error Prone (2.26 to 2.52) when it rewrites a Lombok @Getter field initialized from a constant; spotbugs/SS_SHOULD_BE_STATIC reports such a field when its initializer is a compile-time constant                                 |
| `FieldMissingNullable`           | off     | Nullness is NullAway's job here; this check only asks for an annotation                                                                                                                                                                   |
| `IfChainToSwitch`                | on      | An if-chain and a switch are both valid forms                                                                                                                                                                                             |
| `ForEachIterable`                | off     | Crashes Error Prone (2.26 to 2.52) on a record pattern with var bindings; pmd/ForLoopCanBeForeach reports the same loops                                                                                                                  |
| `ImmutableMemberCollection`      | off     | Its allowed form is a Guava immutable type, even in projects without Guava                                                                                                                                                                |
| `ImmutableRefactoring`           | off     | A migration to Error Prone's @Immutable annotation, a dependency nitpicker does not ask for                                                                                                                                               |
| `InlineFormatString`             | on      | A format string inline or in a named constant are both valid forms                                                                                                                                                                        |
| `InlineMeSuggester`              | on      | Its allowed form is Error Prone's @InlineMe, a dependency nitpicker does not ask for                                                                                                                                                      |
| `InterfaceWithOnlyStatics`       | off     | Duplicates pmd/ConstantsInInterface for constant interfaces, and an interface of static methods is a valid form                                                                                                                           |
| `Java8ApiChecker`                | off     | Checks compatibility with JDK 8 (Android); every Java preset project targets a newer JDK                                                                                                                                                  |
| `MethodCanBeStatic`              | off     | An instance method that uses no instance state is a valid style (it can be overridden or mocked, and reads the same as its neighbours)                                                                                                    |
| `NonApiType`                     | on      | Its collection advice duplicates pmd/LooseCoupling and its primitive-array advice needs Guava                                                                                                                                             |
| `ParameterMissingNullable`       | off     | Nullness is NullAway's job here; this check only asks for an annotation                                                                                                                                                                   |
| `PreferredInterfaceType`         | off     | Fights pmd/LooseCoupling: it asks for the concrete type that rule forbids                                                                                                                                                                 |
| `RemoveUnusedImports`            | off     | A formatter removes unused imports, so the file is already reported as unformatted; with no formatter, Checkstyle's UnusedImports reports them                                                                                            |
| `ReturnMissingNullable`          | off     | Only asks for a @Nullable annotation; NullAway reports the returned null where it matters, and the fix is often a non-null value                                                                                                          |
| `StaticOrDefaultInterfaceMethod` | off     | Forbids static and default interface methods for old Android; they are the normal form in modern Java                                                                                                                                     |
| `StringFormatWithLiteral`        | off     | Crashes Error Prone 2.50.0 (IllegalFormatConversionException) on a format string that does not match its literal arguments, failing the whole run                                                                                         |
| `ThrowsUncheckedException`       | off     | Declaring an unchecked exception in throws documents it to callers, a valid style                                                                                                                                                         |
| `TooManyParameters`              | off     | The parameter limit is the project's choice; the structure rule function-parameters-limit sets it in nitpicker.config.json                                                                                                                |
| `UnnamedVariable`                | on      | An unused variable named _ or a name are both valid forms, and its fix fights the var unused = ... form other checks ask for                                                                                                              |
| `UnnecessaryDefaultInEnumSwitch` | off     | Fights checkstyle/MissingSwitchDefault, which wants the default this check removes                                                                                                                                                        |
| `UnnecessaryFinal`               | off     | final on parameters and locals, or none, are both valid conventions; nitpicker never flags either                                                                                                                                         |
| `UnnecessaryLambda`              | on      | A lambda in a constant or helper and a method are both valid forms                                                                                                                                                                        |
| `UnusedVariable`                 | on      | Flags fields a framework reads or sets (JPA relations, @Autowired and @Value fields) with no allowed form but a suppression; PMD's UnusedPrivateField, UnusedLocalVariable, UnusedFormalParameter and UnusedAssignment cover written code |
| `UseEnumSwitch`                  | off     | An if-chain over an enum and a switch are both valid forms                                                                                                                                                                                |
| `UsingJsr305CheckReturnValue`    | off     | A migration to Error Prone's @CheckReturnValue annotation, a dependency nitpicker does not ask for                                                                                                                                        |
| `Var`                            | off     | Requires Error Prone's @Var annotation on every reassigned variable, a dependency nitpicker does not ask for                                                                                                                              |
| `VarWithPrimitive`               | off     | Fights the fix Error Prone itself suggests for an ignored primitive result (var unused = ...); int unused = ... satisfies both, but agents follow the suggestion                                                                          |
| `Varifier`                       | off     | var and the explicit type are both valid conventions; nitpicker never flags either                                                                                                                                                        |
| `VoidMissingNullable`            | off     | Nullness is NullAway's job here; this check only asks for an annotation                                                                                                                                                                   |
| `YodaCondition`                  | off     | Fights pmd/LiteralsFirstInComparisons, which wants the constant first                                                                                                                                                                     |

`pmd/FieldCanBeFinal` (a rule of `pmd-ruleset.xml`, so main and test sources) replaces the finding of
`FieldCanBeFinal` without Error Prone's attribution pass. It reports a private, non-volatile field that
is written once in its declaration, once in the one instance initializer, once in each constructor that
does not call `this(...)`, or (static) once in the one static initializer, and nowhere else, as plain
`=` statements of that block. It leaves out a field with an annotation other than `@Deprecated` and
`@SuppressWarnings` (so a Lombok-annotated field such as `@Getter` or `@NonNull` is never reported),
and every field of a class annotated `@Entity`,
`@Embeddable`, `@MappedSuperclass` or with Lombok's `@Data`, `@Setter`, `@Builder`, `@SuperBuilder` and
constructor annotations. A field that a constructor or an instance initializer of its class reads
(a static field: a static initializer), also inside a lambda or an anonymous class there, is left
alone, because `final` would need the write to come first; only the plain assignment target is not a
read. A field a test source sets by name with `ReflectionTestUtils.setField`,
`FieldUtils.writeField` or `Whitebox.setInternalState` is left alone too, since `final` would break that test
(engine only; the name is matched across the run's sources, so a same-named field of another class is left
alone too). A write in a lambda, a loop, a branch, a `try`, a nested
class or through another reference leaves the field alone, and a field written by an inner class of the
same name is matched by name, not by symbol. `--fix` selects the Error Prone fix of
`FieldCanBeFinal` for it, so `pmd/FieldCanBeFinal` is the rule to select, and a baseline or exception
for `errorprone/FieldCanBeFinal` no longer applies.

## ERROR checks that keep the exceptions route

ERROR-severity checks that are on but not in `certainBugs`, because they can flag correct code.
Their findings end with the exceptions route.

| Check                                   | Why it keeps the route                                                                                                                                 |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `AutoValueBuilderDefaultsInConstructor` | A style rule for where AutoValue builder defaults go; defaults in the constructor work                                                                 |
| `AutoValueConstructorOrderChecker`      | Matches argument names to parameter names, a heuristic that flags deliberate orders                                                                    |
| `BanClassLoader`                        | Security policy: plugin loaders and frameworks load classes on purpose                                                                                 |
| `BanJNDI`                               | Security policy: JNDI lookups are legitimate in application servers                                                                                    |
| `BanSerializableRead`                   | Security policy: reading serialized data from a trusted source is legitimate                                                                           |
| `ChainingConstructorIgnoresParameter`   | Matches parameter names, a heuristic that flags a deliberately different value                                                                         |
| `CheckReturnValue`                      | Ignoring a result on purpose is legitimate; the allowed form is var unused = ...                                                                       |
| `ClassName`                             | A file named after its first class when another top-level class is public compiles in some layouts; Checkstyle OuterTypeFilename reports the same case |
| `ComparableType`                        | Comparable over a supertype or another type can be deliberate and consistent                                                                           |
| `ConditionalExpressionNumericPromotion` | The promotion is often the intended result                                                                                                             |
| `ConstantOverflow`                      | Intended wrap-around in hash and checksum constants is correct code                                                                                    |
| `DeduplicateConstants`                  | A style suggestion: repeating a literal is correct code                                                                                                |
| `DepAnn`                                | A documentation mismatch, not a bug: the code behaves the same                                                                                         |
| `DoNotMock`                             | A library's advice against mocking a type; the mock works                                                                                              |
| `DoubleBraceInitialization`             | An anonymous subclass is sometimes intended (a serializable or overriding instance), not only a collection initializer                                 |
| `EqualsHashCode`                        | A hashCode-less equals is correct for objects never put in a hash structure (for example in a test double)                                             |
| `EqualsWrongThing`                      | Compares field names; equals over differently named but matching fields is correct                                                                     |
| `FloggerLogString`                      | A Flogger usage policy; a non-constant message logs correctly                                                                                          |
| `FunctionalInterfaceMethodChanged`      | A behavior change that can be intended                                                                                                                 |
| `GuardedBy`                             | Its lock analysis cannot follow every correct locking scheme                                                                                           |
| `GuiceInjectOnFinalField`               | Guice injects final fields; visibility is a policy concern                                                                                             |
| `HashtableContains`                     | Hashtable.contains is a correct, if old, name for containsValue                                                                                        |
| `IdentityBinaryExpression`              | x != x is the standard NaN test                                                                                                                        |
| `IdentityHashMapBoxing`                 | Boxed keys in an IdentityHashMap can be intended (cached values, identity on purpose)                                                                  |
| `Immutable`                             | Its immutability analysis rejects some correct immutable types                                                                                         |
| `ImpossibleNullComparison`              | A defensive null check on a value that cannot be null is redundant, not wrong                                                                          |
| `InsecureCryptoUsage`                   | Security policy: interoperating with an existing protocol can need the flagged algorithm                                                               |
| `IterablePathParameter`                 | A style rule about parameter types                                                                                                                     |
| `JUnit3TestNotRun`                      | Matches method names; a helper named test... is correct                                                                                                |
| `JUnit4TestNotRun`                      | Matches method names and shapes, a heuristic that flags helper methods named like tests                                                                |
| `JodaToSelf`                            | A redundant call, not a wrong one                                                                                                                      |
| `LabelledBreakTarget`                   | A style rule; a labelled block works                                                                                                                   |
| `LockOnBoxedPrimitive`                  | A risky but correct lock when the instance is private and never shared                                                                                 |
| `LoopConditionChecker`                  | Another thread can change the condition, which the check cannot see                                                                                    |
| `MisleadingEscapedSpace`                | A readability rule; the text is what the author meant                                                                                                  |
| `ModifyingCollectionWithItself`         | list.addAll(list) and similar calls can be intended                                                                                                    |
| `MustBeClosedChecker`                   | Ownership can pass to a caller or a framework that closes the resource                                                                                 |
| `NoCanIgnoreReturnValueOnClasses`       | A style rule about where the annotation goes                                                                                                           |
| `NonCanonicalStaticImport`              | A style rule; the import compiles to the same member                                                                                                   |
| `NullArgumentForNonNullParameter`       | A negative test passes null on purpose to check the failure                                                                                            |
| `NullTernary`                           | Fires on conditionals the code never unboxes on the null branch                                                                                        |
| `OptionalMapUnusedValue`                | A style rule: map with an unused value works                                                                                                           |
| `OptionalOfRedundantMethod`             | A redundant call, not a wrong one                                                                                                                      |
| `PackageInfo`                           | A style rule about package-info.java contents                                                                                                          |
| `ProtoBuilderReturnValueIgnored`        | build() for its validation alone is intended                                                                                                           |
| `ProtocolBufferOrdinal`                 | ordinal() is correct where the enum order is what the code wants                                                                                       |
| `RefersToDaggerCodegen`                 | A Dagger policy; tests and wiring code refer to generated code on purpose                                                                              |
| `RestrictedApi`                         | An API owner's allowlist; an allowed caller outside it is a review question, not a bug                                                                 |
| `ReturnValueIgnored`                    | Ignoring a result on purpose is legitimate; the allowed form is var unused = ...                                                                       |
| `SelfComparison`                        | Tests of compareTo reflexivity compare an object with itself on purpose                                                                                |
| `SelfEquals`                            | Tests of equals reflexivity compare an object with itself on purpose                                                                                   |
| `StaticQualifiedUsingExpression`        | A style rule; the static member is the same                                                                                                            |
| `SubstringOfZero`                       | A redundant call, not a wrong one                                                                                                                      |
| `SystemExitOutsideMain`                 | Command-line tools and launchers exit outside main on purpose                                                                                          |
| `TestExceptionChecker`                  | A style rule; @Test(expected = ...) works                                                                                                              |
| `UnicodeInCode`                         | Non-ASCII identifiers and literals are legal Java                                                                                                      |
| `UnnecessaryCheckNotNull`               | A redundant check, not a wrong one                                                                                                                     |
| `UnnecessaryTypeArgument`               | A redundant type argument, not a wrong one                                                                                                             |
| `UnsafeWildcard`                        | Flags wildcard types that are correct in the code at hand                                                                                              |
| `UnusedAnonymousClass`                  | An anonymous class created for its constructor's side effect is intended                                                                               |
| `UseCorrectAssertInTests`               | A style rule; assert in a test runs with -ea, which build tools set                                                                                    |
| `ZoneIdOfZ`                             | ZoneId.of("Z") is correct, only less direct than ZoneOffset.UTC                                                                                        |

## Overlaps between the tools

No Error Prone, PMD, SpotBugs or Checkstyle rule is turned off because one of the others reports
the same code: there is no SpotBugs exclude file, and the PMD ruleset leaves out only the
test-style rules named in its header. (Two Error Prone checks are still off as repeats:
`RemoveUnusedImports`, whose unused import google-java-format already reports as an unformatted
file (with no formatter, Checkstyle's `UnusedImports` reports it), and `EmptyIf`, whose `if (c);` Error Prone's own `UnnecessarySemicolon` reports at the same
position.) Instead, `languages/java/adapters/overlaps/overlap-pairs.json` lists pairs of a
primary rule and the secondary rules it stands for, with a scope:

- `line`: the same file and line.
- `member`: the same method, constructor or field initializer, from a scan of the source that skips
  braces in comments, strings, characters and text blocks (`java-spans.mjs`).
- `javadoc`: the same Javadoc comment, whichever of its lines each tool names (Checkstyle's
  `SummaryJavadoc` reports the comment's first line, Error Prone's `MissingSummary` can name a
  later one, such as the line of an `@author` tag).
- `catch`: the same `catch` clause, named by the line of its `catch` keyword, so a finding on the
  line of the parameter or the brace of a clause laid out over several lines still meets one on
  the keyword's line (Checkstyle's `EmptyCatchBlock` names the line of the block's brace).
- `variable`: the same file, line and variable, the variable being the first quoted name in the
  messages (PMD's `UnusedLocalVariable` and `UnusedAssignment` both quote it), so two variables
  declared on one line stay separate findings.
- `class`: the same class; a nested class is its own class.
- `field`: the same class and field name. SpotBugs names a field `pkg.Class.field` and often gives
  it no line, or the line of a write.
- `file`: the same file. Error Prone's `WildcardImport` reports a file once, at its first wildcard
  import, and its fix replaces them all, so it stands for every Checkstyle `AvoidStarImport` in
  the file.

`withoutOverlaps` (`static-overlaps.mjs`) runs in `collectJavaFindings`, on the base and the head
alike, after the policy's `exclude` and `exceptions` and before the legacy inventory. A secondary
finding is dropped only when a primary finding in the same scope is itself reported. So an
exception for the primary, a primary tool that did not run (NullAway without packages) or a primary dropped for its own
primary brings the secondary back, while a baselined primary still stands for its secondary, so a
baselined issue does not come back under another tool's name. The primary is the finding with the
clearest message: usually the Error Prone check with its fix over a SpotBugs pattern, the specific
check over the general one (`OptionalEquality` or `BoxedPrimitiveEquality` over
`ReferenceEquality`, over PMD's `CompareObjectsWithEquals` and SpotBugs `ES_COMPARING_*`), and the fullest switch check over the
rest (`MissingCasesInEnumSwitch` over `NonExhaustiveSwitch`, `MissingDefault`, Checkstyle's
`MissingSwitchDefault` and `SF_SWITCH_NO_DEFAULT`). A forbiddenapis signature stands over the
Error Prone check on the same call: its message names the allowed form at least as clearly
(`legacy-date-time` lists the java.time classes and the `toInstant()` conversion, where
`JavaUtilDate` names only `Instant` or `LocalDate`), and its fix also settles the check, which the
check's own fix does not (`LocalDate.now(zone)` for `JavaTimeDefaultTimeZone` is still a
`clock-now` call, `Thread.sleep(Duration)` for `PreferJavaTimeOverload` still a `thread-sleep`).

Where the primary covers only some of the secondary's cases, both stay on and the secondary is
dropped only in the scope the two share: `RV_RETURN_VALUE_IGNORED` on a method Error Prone's
`ReturnValueIgnored` does not know, `DM_DEFAULT_ENCODING` where `DefaultCharset` is silent,
`SS_SHOULD_BE_STATIC`, `RE_POSSIBLE_UNINTENDED_PATTERN`, `DMI_COLLECTION_OF_URLS`, `HE_*`,
`SR_NOT_CHECKED`, `NP_TOSTRING_COULD_RETURN_NULL`, PMD's `ReturnEmptyCollectionRatherThanNull` on a
method NullAway does not check, and `StringCharset` on a call `JdkObsolete` does not flag. `NM_BAD_EQUAL` (an `equal` method) is in no pair and stays on. The kotlin preset runs the same
step; with no Error Prone, PMD or Checkstyle on Kotlin sources, SpotBugs findings in Kotlin files
always stay.

"Reported once" is per pair. Two tools can still report one line when they name different issues;
on the probe project those are, among others, `LooseCoupling` and `JdkObsolete` on a `Vector`
field, `HidingField` and `URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD`, `RandomModInteger` and
`DMI_RANDOM_USED_ONLY_ONCE`, `ClassNewInstance` and `REFLC_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_CLASS`,
`SelfAssignment` and `AvoidReassigningParameters`. `adapters/overlaps/resolved-overlaps.test.mts` pins every cross-tool line left
on the probe's findings (`fixtures/probe-findings.json`, every enabled check with nothing turned off
for overlap), the pairs that drop a secondary on those findings (every pair of the table must have probe
evidence, so a new pair comes with a probe source that makes both rules report the same site),
the partial-coverage cases kept,
and the policy order; `static-overlaps.test.mts` checks each pair in its scope; a unit test checks
that this list is the table.

`fixtures/probe-findings.json` holds the probe sources (`sources`) and the findings of a full Java
preset run over them with overlap resolution off (`findings`: tool, rule, path, line, and the symbol
of a SpotBugs finding), sorted so a run is reproducible. Do not edit the findings by hand after a
tool upgrade or a new pair: `npm run gen:overlap-probe` copies the sources into a throwaway Gradle
project (`adapters/fixtures/gradle-project` with JUnit 4 and JSpecify added), runs the Java preset
with the engine and `NITPICKER_SPOTBUGS_JVM=1` on it (`collectJavaFindings` with `resolveOverlaps` set to
the identity; this needs a JDK 21, Gradle and the engine binary, and takes several minutes) and rewrites the
file. The SpotBugs rows the engine does not report yet (#4420) are listed in
`adapters/overlaps/test-support/engine-gaps.mts` and kept from the committed file; once the engine reports
one, `--check` fails and names it, so it can leave that list. `-- --build=maven`
runs the same sources as a Maven project (`maven/fixtures/single/pom.xml` with the same two
dependencies) instead, and `--gradle=<command>` or `--maven=<command>` names another Gradle or Maven.
The overlap table serves both builds, so both must report the same findings. The sources that show
`DefaultCharset` and `spotbugs/DM_DEFAULT_ENCODING` (`CHARSET_SOURCES` in `probe-run.mts`) run as a project of their own
for Java 17, because neither is reported for a target release of 18 or later. All others compile for Java 21, because
`PreferJavaTimeOverload` needs `Thread.sleep(Duration)`, which came with Java 19. To probe a new case,
add the source file to `sources` first and run the command. `node scripts/gen-overlap-probe.mts
--check` writes nothing and exits 1 with the added and removed findings when the committed file
differs from a fresh run; `adapters/java-e2e/overlap-probe.e2e.test.mts` runs the same check for
Gradle and for Maven in the Java end-to-end suite (`npm run test:java`), so the Java CI job fails on
drift and on a finding one build reports and the other does not. After a regeneration, review the
diff: a disappearing finding is a rule turned off or changed in the preset, and every pair must
still match (the pair test above).

Two pairs were dropped and one changed because the two rules could never report one site with the
preset's configuration, found by probing each pair. `errorprone/AnnotationPosition` over
Checkstyle's `AnnotationLocation` is gone: both suppression files turn `AnnotationLocation` off,
so Checkstyle never reports it. `errorprone/HardCodedSdCardPath` over PMD `DoNotHardCodeSDCard`
is gone: the Error Prone check reports only under the javac option `-XDandroidCompatible=true`,
which the runner does not set itself (a project that sets it gets the engine's Android mode, `--android-compatible`), so only PMD reports a hard-coded `/sdcard` path.
`errorprone/ClassName` over `checkstyle/OuterTypeFilename` has the `file` scope: Error Prone names
the first line of the file and Checkstyle the class line. SpotBugs reports `MS_MUTABLE_ARRAY` and
`MS_PKGPROTECT` for a public static final array only when something reads the field (outside its
package for the first, inside it for the second), so the probe has a class that reads them.
`pmd/ClassLoadEffect` over `spotbugs/SC_START_IN_CTOR` is matched by a constructor that starts a
thread and runs for a static field: both name the `start()` line.

The pairs:

- line: `errorprone/ArrayHashCode` over `spotbugs/DMI_INVOKING_HASHCODE_ON_ARRAY`
- line: `errorprone/ArrayEquals` over `spotbugs/EC_BAD_ARRAY_COMPARE`, `spotbugs/EC_INCOMPATIBLE_ARRAY_COMPARE`
- line: `errorprone/ArrayToString` over `spotbugs/DMI_INVOKING_TOSTRING_ON_ARRAY`
- line: `errorprone/EqualsUnsafeCast` over `spotbugs/BC_EQUALS_METHOD_SHOULD_WORK_FOR_ALL_OBJECTS`, `spotbugs/NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT`
- line: `errorprone/DoubleCheckedLocking` over `spotbugs/DC_DOUBLECHECK`, `spotbugs/IS2_INCONSISTENT_SYNC`
- line: `errorprone/DefaultCharset` over `spotbugs/DM_DEFAULT_ENCODING`
- line: `errorprone/EqualsIncompatibleType` over `spotbugs/EC_UNRELATED_TYPES`, `spotbugs/EC_UNRELATED_CLASS_AND_INTERFACE`, `spotbugs/EC_UNRELATED_INTERFACES`, `spotbugs/EC_ARRAY_AND_NONARRAY`, `spotbugs/EC_INCOMPATIBLE_ARRAY_COMPARE`
- line: `errorprone/CollectionIncompatibleType` over `spotbugs/GC_UNRELATED_TYPES`
- line: `errorprone/ModifyingCollectionWithItself` over `spotbugs/DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION`, `spotbugs/DMI_VACUOUS_SELF_COLLECTION_CALL`
- line: `errorprone/BadShiftAmount` over `spotbugs/ICAST_BAD_SHIFT_AMOUNT`
- line: `errorprone/NarrowCalculation` over `spotbugs/ICAST_IDIV_CAST_TO_DOUBLE`
- line: `errorprone/IntLongMath`, `errorprone/NarrowCalculation` over `spotbugs/ICAST_INTEGER_MULTIPLY_CAST_TO_LONG`
- line: `errorprone/IntLongMath` over `errorprone/NarrowCalculation`
- line: `errorprone/InfiniteRecursion` over `spotbugs/IL_INFINITE_RECURSIVE_LOOP`
- line: `errorprone/ComparisonOutOfRange` over `spotbugs/INT_BAD_COMPARISON_WITH_SIGNED_BYTE`
- line: `errorprone/NonFinalStaticField` over `spotbugs/MS_FINAL_PKGPROTECT`, `spotbugs/MS_SHOULD_BE_FINAL`, `pmd/FieldCanBeFinal`
- line: `errorprone/MutablePublicArray` over `spotbugs/MS_MUTABLE_ARRAY`, `spotbugs/MS_PKGPROTECT`
- line: `errorprone/NullAway` over `pmd/NullAssignment`, `pmd/ReturnEmptyCollectionRatherThanNull`
- line: `errorprone/InvalidPatternSyntax` over `spotbugs/RE_BAD_SYNTAX_FOR_REGULAR_EXPRESSION`
- line: `errorprone/BareDotMetacharacter` over `spotbugs/RE_POSSIBLE_UNINTENDED_PATTERN`
- line: `pmd/RegexPartDefect` over `spotbugs/RE_POSSIBLE_UNINTENDED_PATTERN`
- line: `errorprone/RandomCast` over `spotbugs/RV_01_TO_INT`
- line: `errorprone/MathAbsoluteNegative` over `spotbugs/RV_ABSOLUTE_VALUE_OF_RANDOM_INT`
- line: `errorprone/DeadException` over `spotbugs/RV_EXCEPTION_NOT_THROWN`
- line: `errorprone/CheckReturnValue`, `errorprone/ReturnValueIgnored` over `spotbugs/RV_RETURN_VALUE_IGNORED`, `pmd/UselessOperationOnImmutable`
- line: `errorprone/SelfAssignment` over `spotbugs/SA_FIELD_SELF_ASSIGNMENT`, `spotbugs/SA_LOCAL_SELF_ASSIGNMENT`, `pmd/IdempotentOperations`
- line: `pmd/CheckSkipResult` over `spotbugs/SR_NOT_CHECKED`
- line: `errorprone/UnnecessarySemicolon` over `spotbugs/UCF_USELESS_CONTROL_FLOW_NEXT_LINE`, `checkstyle/NeedBraces`, `errorprone/MissingBraces`
- line: `checkstyle/NeedBraces` over `errorprone/MissingBraces`
- line: `errorprone/LockNotBeforeTry` over `spotbugs/UL_UNRELEASED_LOCK`, `spotbugs/UL_UNRELEASED_LOCK_EXCEPTION_PATH`
- line: `errorprone/WaitNotInLoop` over `spotbugs/UW_UNCOND_WAIT`, `spotbugs/WA_NOT_IN_LOOP`
- line: `errorprone/NonAtomicVolatileUpdate` over `spotbugs/VO_VOLATILE_INCREMENT`
- line: `pmd/InconsistentFieldLocking` over `spotbugs/IS2_INCONSISTENT_SYNC`, `spotbugs/AT_STALE_THREAD_WRITE_OF_PRIMITIVE`, `spotbugs/AT_NONATOMIC_64BIT_PRIMITIVE`, `errorprone/NonAtomicVolatileUpdate`
- line: `errorprone/SubstringOfZero` over `spotbugs/DMI_USELESS_SUBSTRING`
- line: `errorprone/IdentityBinaryExpression`, `errorprone/SelfComparison`, `errorprone/SelfEquals` over `spotbugs/SA_FIELD_SELF_COMPARISON`, `spotbugs/SA_LOCAL_SELF_COMPARISON`
- line: `errorprone/LockOnBoxedPrimitive` over `spotbugs/DL_SYNCHRONIZATION_ON_*`
- line: `errorprone/BoxedPrimitiveConstructor` over `spotbugs/DM_FP_NUMBER_CTOR`, `spotbugs/DM_NUMBER_CTOR`, `pmd/PrimitiveWrapperInstantiation`
- line: `errorprone/DoNotCall` over `spotbugs/RU_INVOKE_RUN`, `pmd/DontCallThreadRun`
- line: `errorprone/EqualsNaN` over `spotbugs/FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER`, `pmd/ComparisonWithNaN`
- line: `errorprone/BoxedPrimitiveEquality`, `errorprone/MemorySegmentReferenceEquality`, `errorprone/OptionalEquality`, `errorprone/ProtoStringFieldReferenceEquality` over `errorprone/ReferenceEquality`
- line: `errorprone/BoxedPrimitiveEquality`, `errorprone/MemorySegmentReferenceEquality`, `errorprone/OptionalEquality`, `errorprone/ProtoStringFieldReferenceEquality`, `errorprone/ReferenceEquality` over `spotbugs/ES_COMPARING_*`, `spotbugs/RC_REF_COMPARISON*`, `pmd/CompareObjectsWithEquals`, `pmd/UseEqualsToCompareStrings`
- line: `pmd/UseEqualsToCompareStrings` over `pmd/CompareObjectsWithEquals`, `spotbugs/ES_COMPARING_*`
- line: `pmd/InstantiationToGetClass` over `spotbugs/DM_NEW_FOR_GETCLASS`
- line: `pmd/MethodReturnsInternalArray` over `spotbugs/EI_EXPOSE_REP`
- line: `pmd/ArrayIsStoredDirectly` over `spotbugs/EI_EXPOSE_REP2`
- line: `errorprone/MissingCasesInEnumSwitch` over `pmd/NonExhaustiveSwitch`, `errorprone/MissingDefault`, `checkstyle/MissingSwitchDefault`, `spotbugs/SF_SWITCH_NO_DEFAULT`
- line: `pmd/NonExhaustiveSwitch` over `errorprone/MissingDefault`, `checkstyle/MissingSwitchDefault`, `spotbugs/SF_SWITCH_NO_DEFAULT`
- line: `errorprone/MissingDefault` over `checkstyle/MissingSwitchDefault`, `spotbugs/SF_SWITCH_NO_DEFAULT`
- line: `checkstyle/MissingSwitchDefault` over `spotbugs/SF_SWITCH_NO_DEFAULT`
- line: `errorprone/FallThrough` over `pmd/ImplicitSwitchFallThrough`, `checkstyle/FallThrough`
- line: `pmd/ImplicitSwitchFallThrough` over `checkstyle/FallThrough`
- member: `errorprone/FallThrough`, `pmd/ImplicitSwitchFallThrough`, `checkstyle/FallThrough` over `spotbugs/SF_SWITCH_FALLTHROUGH`
- catch: `pmd/SwallowedInterrupt` over `errorprone/EmptyCatch`, `pmd/EmptyCatchBlock`, `checkstyle/EmptyCatchBlock`
- catch: `errorprone/EmptyCatch` over `pmd/EmptyCatchBlock`, `checkstyle/EmptyCatchBlock`
- catch: `pmd/EmptyCatchBlock` over `checkstyle/EmptyCatchBlock`
- catch: `pmd/CatchOnlyLogsOrReturnsDefault` over `pmd/CatchLogWithoutException`
- line: `errorprone/MultiVariableDeclaration` over `pmd/OneDeclarationPerLine`, `checkstyle/MultipleVariableDeclarations`
- line: `pmd/OneDeclarationPerLine` over `checkstyle/MultipleVariableDeclarations`
- line: `errorprone/InterruptedExceptionSwallowed` over `pmd/AvoidCatchingGenericException`
- line: `errorprone/IdentifierName` over `checkstyle/CatchParameterName`, `checkstyle/GoogleNonConstantFieldName`, `checkstyle/LambdaParameterName`, `checkstyle/LocalVariableName`, `checkstyle/MethodName`, `checkstyle/ParameterName`, `checkstyle/PatternVariableName`, `checkstyle/RecordComponentName`
- line: `errorprone/TypeParameterNaming` over `checkstyle/ClassTypeParameterName`, `checkstyle/InterfaceTypeParameterName`, `checkstyle/MethodTypeParameterName`, `checkstyle/RecordTypeParameterName`
- file: `errorprone/WildcardImport` over `checkstyle/AvoidStarImport`
- line: `errorprone/LongLiteralLowerCaseSuffix` over `checkstyle/UpperEll`
- line: `errorprone/MixedArrayDimensions` over `checkstyle/ArrayTypeStyle`
- line: `errorprone/BigDecimalLiteralDouble` over `pmd/AvoidDecimalLiteralsInBigDecimalConstructor`, `spotbugs/DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE`
- line: `errorprone/StringBuilderInitWithChar` over `pmd/StringBufferInstantiationWithChar`
- line: `pmd/EqualsNull` over `errorprone/EqualsNull`, `spotbugs/EC_NULL_ARG`
- line: `errorprone/EqualsNull` over `spotbugs/EC_NULL_ARG`
- line: `errorprone/ExplicitArrayForVarargs` over `pmd/UnnecessaryVarargsArrayCreation`
- line: `errorprone/SystemExitOutsideMain` over `pmd/DoNotTerminateVM`, `spotbugs/DM_EXIT`
- line: `pmd/DoNotTerminateVM` over `spotbugs/DM_EXIT`
- line: `pmd/ClassLoadEffect` over `spotbugs/SC_START_IN_CTOR`
- line: `errorprone/CatchAndPrintStackTrace` over `pmd/AvoidPrintStackTrace`, `errorprone/SystemOut`
- line: `errorprone/SystemOut` over `pmd/SystemPrintln`
- line: `errorprone/StreamResourceLeak` over `pmd/StreamResourceNotClosed`
- line: `errorprone/PatternMatchingInstanceof` over `pmd/InstanceofThenCast`
- line: `errorprone/ThrowSpecificExceptions` over `pmd/AvoidThrowingRawExceptionTypes`, `spotbugs/THROWS_METHOD_THROWS_RUNTIMEEXCEPTION`
- line: `forbiddenapis/legacy-date-time` over `errorprone/JavaUtilDate`
- line: `forbiddenapis/clock-now` over `errorprone/JavaTimeDefaultTimeZone`
- line: `forbiddenapis/thread-sleep` over `errorprone/PreferJavaTimeOverload`
- line: `forbiddenapis/java-deserialization` over `errorprone/BanSerializableRead`
- line: `errorprone/MissingOverride` over `pmd/MissingOverride`
- line: `pmd/DefaultLabelNotLastInSwitch` over `errorprone/SwitchDefault`
- line: `checkstyle/JavadocMethod` over `errorprone/InvalidParam`
- line: `errorprone/ReturnFromVoid` over `checkstyle/JavadocMethod`
- line: `errorprone/NotJavadoc` over `checkstyle/InvalidJavadocPosition`
- line: `errorprone/EmptyBlockTag` over `checkstyle/NonEmptyAtclauseDescription`
- javadoc: `errorprone/MissingSummary` over `checkstyle/SummaryJavadoc`
- file: `errorprone/ClassName` over `checkstyle/OuterTypeFilename`
- line: `errorprone/AssignmentExpression` over `pmd/AssignmentInOperand`
- line: `errorprone/Finally` over `pmd/DoNotThrowExceptionInFinally`, `pmd/ReturnFromFinallyBlock`
- member: `errorprone/DoubleBraceInitialization` over `pmd/DoubleBraceInitialization`
- line: `errorprone/JdkObsolete` over `pmd/ReplaceEnumerationWithIterator`, `pmd/ReplaceHashtableWithMap`, `pmd/ReplaceVectorWithList`, `pmd/UseArrayListInsteadOfVector`
- line: `errorprone/JdkObsolete` over `errorprone/StringCharset`
- line: `errorprone/NonOverridingEquals` over `pmd/SuspiciousEqualsMethodName`
- line: `errorprone/DefaultLocale` over `pmd/SimpleDateFormatNeedsLocale`
- line: `pmd/MixedTimeUnits` over `errorprone/TimeUnitMismatch`
- line: `pmd/LegacyCalendarApi` over `pmd/AvoidCalendarDateCreation`, `pmd/CostlyObjectPerStep`, `pmd/SimpleDateFormatNeedsLocale`, `errorprone/DefaultLocale`, `errorprone/DateFormatConstant`, `forbiddenapis/legacy-date-time`
- line: `pmd/DefaultTimeZone` over `forbiddenapis/legacy-date-time`
- line: `pmd/UnclosedInlineResource` over `spotbugs/OS_OPEN_STREAM`, `spotbugs/ODR_OPEN_DATABASE_RESOURCE`, `spotbugs/OBL_UNSATISFIED_OBLIGATION`
- line: `pmd/UseLocaleWithCaseConversions` over `errorprone/StringCaseLocaleUsage`
- line: `spotbugs/ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD` over `errorprone/StaticAssignmentInConstructor`, `pmd/AssignmentToNonFinalStatic`
- line: `errorprone/StaticAssignmentInConstructor` over `pmd/AssignmentToNonFinalStatic`
- line: `pmd/UnitTestShouldUseBeforeAnnotation` over `errorprone/JUnit4SetUpNotRun`, `errorprone/JUnit4TestNotRun`, `pmd/DetachedTestCase`
- line: `pmd/UnitTestShouldUseAfterAnnotation` over `errorprone/JUnit4TearDownNotRun`, `errorprone/JUnit4TestNotRun`, `pmd/DetachedTestCase`
- line: `pmd/DetachedTestCase`, `errorprone/JUnit4SetUpNotRun`, `errorprone/JUnit4TearDownNotRun` over `errorprone/JUnit4TestNotRun`
- line: `errorprone/EqualsHashCode` over `pmd/OverrideBothEqualsAndHashcode`
- line: `pmd/UnusedPrivateMethod` over `errorprone/UnusedMethod`
- member: `pmd/PreserveStackTrace` over `errorprone/UnusedException`
- member: `pmd/AvoidReassigningLoopVariables` over `errorprone/IncrementInForLoopAndHeader`
- line: `errorprone/Finalize` over `pmd/EmptyFinalizer`, `spotbugs/FI_EMPTY`
- member: `errorprone/Finalize` over `checkstyle/NoFinalizer`
- class: `errorprone/UngroupedOverloads` over `checkstyle/OverloadMethodsDeclarationOrder`
- file: `checkstyle/OneTopLevelClass` over `errorprone/MultipleTopLevelClasses`
- file: `errorprone/SunApi` over `pmd/DontImportSun`
- member: `errorprone/EqualsHashCode`, `pmd/OverrideBothEqualsAndHashcode` over `spotbugs/HE_*`
- member: `errorprone/NullAway`, `errorprone/ToStringReturnsNull` over `spotbugs/NP_TOSTRING_COULD_RETURN_NULL`
- member: `errorprone/NullAway` over `errorprone/ToStringReturnsNull`
- member: `errorprone/NonOverridingEquals` over `spotbugs/EQ_SELF_NO_OBJECT`, `spotbugs/EQ_SELF_USE_OBJECT`, `spotbugs/EQ_OTHER_NO_OBJECT`, `spotbugs/EQ_OTHER_USE_OBJECT`, `spotbugs/EQ_DONT_DEFINE_EQUALS_FOR_ENUM`
- member: `errorprone/SynchronizeOnNonFinalField` over `spotbugs/ML_SYNC_ON_FIELD_TO_GUARD_CHANGING_THAT_FIELD`
- field: `errorprone/URLEqualsHashCode` over `spotbugs/DMI_COLLECTION_OF_URLS`
- field: `pmd/UnusedPrivateField` over `spotbugs/URF_UNREAD_FIELD`, `spotbugs/UUF_UNUSED_FIELD`
- field: `errorprone/NullAway` over `spotbugs/NP_UNWRITTEN_FIELD`, `spotbugs/UWF_UNWRITTEN_FIELD`
- member: `errorprone/DoubleCheckedLocking` over `pmd/DoubleCheckedLocking`
- line: `pmd/StringInstantiation` over `spotbugs/DM_STRING_CTOR`, `spotbugs/DM_STRING_VOID_CTOR`
- line: `pmd/UseStringBufferForStringAppends` over `spotbugs/SBSC_USE_STRINGBUFFER_CONCATENATION`
- line: `pmd/UnsynchronizedStaticFormatter` over `spotbugs/STCAL_INVOKE_ON_STATIC_DATE_FORMAT_INSTANCE`
- class: `errorprone/DateFormatConstant` over `pmd/UnsynchronizedStaticFormatter`, `spotbugs/STCAL_INVOKE_ON_STATIC_DATE_FORMAT_INSTANCE`
- field: `errorprone/DateFormatConstant` over `spotbugs/STCAL_STATIC_SIMPLE_DATE_FORMAT_INSTANCE`
- line: `pmd/SharedStatefulHelperField` over `errorprone/DateFormatConstant`
- field: `pmd/SharedStatefulHelperField` over `spotbugs/STCAL_STATIC_SIMPLE_DATE_FORMAT_INSTANCE`, `spotbugs/STCAL_STATIC_CALENDAR_INSTANCE`
- class: `pmd/SharedStatefulHelperField` over `pmd/UnsynchronizedStaticFormatter`, `spotbugs/STCAL_INVOKE_ON_STATIC_DATE_FORMAT_INSTANCE`
- line: `pmd/NonThreadSafeSingleton` over `spotbugs/LI_LAZY_INIT_STATIC`, `spotbugs/SING_SINGLETON_GETTER_NOT_SYNCHRONIZED`
- line: `kotlin-source/ChildCoroutineOutlivesResource` over `pmd/CoroutineEscapesTest`
- line: `pmd/SqlConcatenation` over `spotbugs/SQL_NONCONSTANT_STRING_PASSED_TO_EXECUTE`, `spotbugs/SQL_PREPARED_STATEMENT_GENERATED_FROM_NONCONSTANT_STRING`
- line: `checkstyle/MagicNumber` over `pmd/AvoidLiteralsInIfCondition`
- variable: `pmd/UnusedLocalVariable` over `pmd/UnusedAssignment`
- line: `checkstyle/FileTabCharacter` over `checkstyle/Indentation`
- line: `pmd/InlineSuppression` over `pmd/UnnecessaryWarningSuppression`
- line: `pmd/ParallelStreamSharedMutation` over `pmd/ForEachSideEffect`
- line: `pmd/ScheduledTaskStopsOnFailure` over `errorprone/FutureReturnValueIgnored`

## Standard streams and the `main` method

`SystemOut` (and PMD's `SystemPrintln`, so the rule holds if the overlap above changes) flags every
`System.out` / `System.err` use. The one allowed form is a writer: code outside the entry point takes
a `PrintStream`, `Writer` or `Appendable` parameter and writes to it, and only the body of a
`static void main(String[])` method passes `System.out` / `System.err` (`new Cli(System.out).run(args)`,
`System.out::print`). A finding of either rule on a line inside that body is dropped; the same
method-level scan drops its `mutant-nocoverage` findings; branch coverage still applies. Nothing else
in the class is spared. `SystemOut` also reports `printStackTrace()`, which Error Prone gives the
same message as `System.out`; a line of the body that calls `printStackTrace()` stays a finding.

Both rules check main sources only. Their message is about production code, and printing from a test
or benchmark is not, so test source sets compile with `-Xep:SystemOut:OFF` (`testOff` in
`languages/java/gradle/errorprone/checks.json`) and `SystemPrintln` sits in `pmd-main-ruleset.xml`.
Known difference: Error Prone and PMD report both in any source they read; the maintainers decided in
#3900 to drop false positives even where that departs from the original tool.

## Known differences from Error Prone

The maintainers decided in #3900 to harden checks against false positives even where the result then differs from Error
Prone. Each difference below has a fixture and a still-reported twin in `engine/tests/errorprone_false_positives.rs`,
except `FutureReturnValueIgnored` and `InterruptedExceptionSwallowed`, whose fixtures are in
`engine/tests/fixtures/errorprone-concurrency` and are tested in
`engine/tests/errorprone_concurrency_false_positives.rs`. Those of #4929, #4639, #4208, #4199, #4179 and #4110 are
tested in `engine/tests/errorprone_time_string_false_positives.rs`. The last bullet, on sources that do not compile, has
no fixture.

- `JavaTimeDefaultTimeZone` (#4065): in test code, `ZonedDateTime.now()` and `OffsetDateTime.now()` are not
  reported when the value is only stored: it is the whole argument of a Lombok builder setter or of a record
  component, the class has no method of its own besides accessors, `equals`, `hashCode`, `toString` and builders (a
  constructor body is not read), the test file never reads the property by a call without arguments, a field access
  or a method reference, and the method names no `ZoneId`, `ZoneOffset`, `UTC`, `Instant`, `Clock`, `atZone` or
  `atOffset`. These two types keep the instant, but code under test that takes a date or a clock time out of the
  stored value is not seen. Still reported: every other type, derived values
  (`now().plusDays(1)`), locals, a class with logic of its own, and the same shape in main code (`LocalDate` and
  `LocalDateTime`: see #4929).
- `JavaTimeDefaultTimeZone` (#4929): `LocalDate.now()` and `LocalDateTime.now()` are not reported in the stored shape
  above when, on top of its conditions, the object is kept in a local whose every other mention calls an accessor of
  another property, so that the object is not handed to other code. Constructor and accessor bodies are not read, so
  one that compares the date with a zoned value is not seen. An object that is passed on, compared or returned stays
  reported.
- `DefaultCharset` (#4202): `getBytes()` on a string literal or a compile-time constant whose value is 7-bit ASCII is
  not reported (#4639: nor on a `final` local, a cast to `String` or a concatenation with a `float` or `double`
  constant), wherever the call sits, for example as the argument of `ByteString.copyFrom(...)` or
  `new ByteArrayInputStream(...)`. A constant is a literal, a `final` field whose initializer is one (a `+`
  concatenation of constants, or a conditional on a constant `boolean`, counts too), read by its simple or qualified
  name, and a text block is a literal. `new String(...)` is skipped too when its first argument is such a `getBytes()`,
  as in `new String("plain".getBytes())`. Still reported: `getBytes()` on a variable, on a non-final field, on a
  non-constant expression and on a literal with a non-ASCII character (`"caf\u00e9"`, `"\377"`). Also still reported:
  `new String(bytes)` on bytes that come from elsewhere, and readers, writers and `Scanner` or `PrintWriter` wrappers,
  which are unchanged. The skip assumes an ASCII-compatible default charset: under an EBCDIC default, such as IBM-1047
  on z/OS, the same literal encodes to other bytes, and the skip hides that difference. On the engine,
  `spotbugs/DM_DEFAULT_ENCODING` leaves out the same calls (#5139), so the finding does not come back under SpotBugs'
  name; `--spotbugs-exact` keeps SpotBugs' answer.
- `DefaultCharset` and `spotbugs/DM_DEFAULT_ENCODING` (#6170): not reported for a module whose target release is 18 or
  later. Such a module cannot run on an older JDK, and since JDK 18 the default charset is UTF-8 whatever the locale is.
  A JVM started with another `-Dfile.encoding`, such as `COMPAT` or `ISO-8859-1`, still gets another default; that
  option is not read, so nothing is reported there.
- `FutureReturnValueIgnored` (#4063): a dropped future is not reported when the call submits a task to an executor
  (`submit` or `schedule...` on an `ExecutorService` or `ScheduledExecutorService`) whose body
  (a lambda, or an anonymous class whose every method does the same) is one `try` without `finally`, with a catch of
  `Exception` or `Throwable`, whose catches only call a logger, `System.out`/`System.err`, a `CompletableFuture` or
  the exception; or when the call is handed a lambda or anonymous class with a `Throwable` parameter that its body
  reads (`whenComplete((value, failure) -> log(failure))`, a client callback whose `failed(Exception)` reads it). A
  stage such as `thenAccept` with the same guarded lambda stays reported: its future also carries the failure of the
  stage before, which the lambda never sees. So do a narrower catch, a rethrow, a catch that does other work, work
  outside the `try`, a callback that never reads the failure and other future types completed in the catch. Also not
  reported: `now()` and `in(..)` as Play's `Job` declares them, since `Job.call()` hands every failure to
  `onException`, which logs it. A launch stays reported when the job's class, or a superclass below Play's, declares
  its own `call` or `onException`, and so does the launch of another framework's job: the call does not show that its
  base class catches and logs.
- `InterruptedExceptionSwallowed` (#4050): a method that declares `throws Exception` or `throws Throwable` while its
  body can throw `InterruptedException` is not reported, as nothing is caught there. A catch of `Exception` or
  `Throwable` is not reported where losing the interrupt costs nothing: the catch's first statement after logging
  calls `shutdownNow()` or `cancel(true)` on the very executor or future (same name) the `try` waits on, and no loop
  runs on after it (there is none around the `try`, the catch returns or throws, or it breaks out of the one loop the
  `try` sits in); every call of the `try`, resources included, that can throw the interruption is
  `get()` on the very future a completion callback was handed (its parameter has the receiver's exact type); or the
  interrupt ends the `run()` loop of a `Thread` subclass (the loop inside the `try`, or the catch returning, or
  breaking out of a loop that ends `run()`). These match `pmd/SwallowedInterrupt`, except that the PMD rule cannot
  match a callback's parameter to its future and keeps reporting that case. A catch that stays in a loop says what
  the swallow costs: a loop that stops on the interrupt flag, on a stop flag of its own or never keeps the thread
  running, a loop over items keeps working through them. Flag loops are ranked here rather than skipped, as #4050
  asks, while `pmd/SwallowedInterrupt` skips them per #4069 when another method of the class writes the value that ends the loop and the catch stays in it. Error Prone findings
  carry no severity of their own, so this ranking lives in the message.
- `ReturnValueIgnored` (#3890, #4216): a dropped call is not reported when it is BDDMockito's verification
  (`then(mock).should().m(...)`, like `verify`), the one expression statement of a `try` block that has a `catch`
  and otherwise only `return`, `break`, `continue` or `throw` (a probe such as `type.getDeclaredConstructor()` run
  for what it throws; not a call on a `String`, a stream or an `Optional`), `owner.getItems().size();` where the
  getter of another object returns a collection or a map (which loads a lazy collection), or lexically inside a lambda
  or anonymous class passed to an exception-expecting assertion (`assertThrows`, `assertThatThrownBy`, `assertThatCode`
  when not chained to `doesNotThrowAnyException()`, and similar, including nested lambdas). Dropped results outside
  such assertions (including non-final statements in `assertDoesNotThrow`) stay reported.
- `ExplicitArrayForVarargs` (#3888): not reported where the unrolled call would not compile or would mean another
  call: an element whose own type is wider than a `byte`, `short`, `char` or `float` parameter (`1` for a `byte`,
  `1.0` for a `float`), a sized array of a primitive or of one element (`new int[16]`, `new Item[1]`), a lone
  `null` (unrolled, it passes a null array) and a lone element that is itself an array
  (`invoke(null, new Object[] { args })`).
- `ByteBufferBackingArray` (#3884): a buffer initialized by a call to a `static` or `private` method of the class
  around the call, with as many parameters as the call has arguments, whose every `return` wraps or allocates a
  buffer (not a read-only view) counts as wrapped; one level only.
- `UnusedMethod` (#3874): `readResolve` and `writeReplace` are used in any class (XStream calls them without
  `Serializable`), a method of a class whose name is the whole string value of an annotation on a method or a
  type of that class is used (`@ClusterTemplate("configs")`, a repeated `@MethodSource`; not annotations whose
  strings name something else, such as `@GuardedBy`, `@SuppressWarnings`, Jackson, JPA, qualifier and Spring
  mapping annotations, nor annotations on fields), and Stapler web methods
  (`doXxx` taking a `StaplerRequest`) and `@ConstructorBinding` constructors are kept. A method with any annotation
  of `com.fasterxml.jackson.annotation`, `com.fasterxml.jackson.databind.annotation` or
  `tools.jackson.databind.annotation` (Jackson 3) is used too, since Jackson finds it through the annotation, also a
  private one (#6209); Error Prone keeps only `@JsonCreator`, `@JsonProperty`, `@JsonSetter` and `@JsonValue`.
- `JavaUtilDate` (#3871): `new Date(...)` passed for a parameter of a JDK method declared as `java.util.Date`
  (`SimpleDateFormat.format`, `X509Certificate.checkValidity`), and a call on a `Date` that a JDK method other than
  `Date`'s own returns (`calendar.getTime().getTime()`), are not reported: the caller cannot use `java.time` there.
  A method of the project's own that takes a `Date` stays reported, since its signature can change.
- `DirectInvocationOnMock` (#3857, #4215): a field that some place of the file assigns a real object (anything but
  `mock(...)` or `null`) is not taken as a mock, since the check does not follow which value a call sees. A field
  initializer does not count when a set-up method (`@BeforeEach`, `@Before`, `setUp`) assigns the mock. Calls inside a
  lambda or anonymous-class body passed to Mockito's `thenAnswer`, `then`, `doAnswer`, `willAnswer`, `will`, or
  `AdditionalAnswers.answer`/`answerVoid` are also skipped as answer-time delegation, while direct calls outside the
  callback (including arguments evaluated while building the answer) stay reported.
- `ReferenceEquality` (#3821): `==` on a type outside the JDK, or any type of the run's sources, that declares
  no `equals` and has no known subtype declaring or inheriting one is not reported: `Objects.equals` would compare identities
  too. JDK types (`Number`, `CharSequence`) stay reported, as a subtype the run does not read may compare values.
  A record, and with Lombok a `@Data`, `@Value` or `@EqualsAndHashCode` class, counts as declaring `equals`.
- `EqualsIncompatibleType` (#4077): besides Error Prone's `assertFalse(a.equals(b))`, `assertThat(a.equals(b))`
  (AssertJ, or Truth's `that`) chained to `isFalse()` is not reported: the test checks on purpose that `equals`
  rejects a foreign type. The same call asserted true or used anywhere else stays reported.
- `ReferenceEquality` (#4082): not reported on the two boxes `BoxedPrimitiveEquality` below leaves alone, nor
  when `this` meets each element of a scan (`p != this` on the parameter
  of a lambda handed to `filter`, `anyMatch` and the like, or on an enhanced `for` variable the loop does not
  reassign), when `==` is OR'ed (`!=` AND'ed) with a value test of the same pair (`a.equals(b)`,
  `Objects.equals(a, b)`, `a.compareTo(b) == 0`, also behind null tests of the pair such as `a != null &&`), or in
  the branch an `if` or `?:` takes when `a == null || b == null` for two locals that branch does not reassign. `this`
  against a parameter, field or call, a value test behind any other condition (`a == b || (loose && a.equals(b))`),
  an ordering next to `==` (`a.compareTo(b) < 0 || a == b`), the branch of `a != null || b != null`, strings and
  other types that declare `equals` compared alone, and fields in the null branch, stay reported.
- `BoxedPrimitiveEquality` (#4076): `==` against `Boolean.TRUE` or `Boolean.FALSE` is not reported when the other
  side can only be one of those two instances: one of them written out, `Boolean.valueOf(...)`, an autoboxed
  `boolean`, or a local never reassigned that starts as one of those. Nor is `==` between two values that can only be
  cached boxes: a constant from -128 to 127, `Integer.valueOf` of one, a local never reassigned (also not as
  `(x)++` or `(x) = v`) that starts as one (in an old-style `switch`, never assigned in any case group), or the parameter of the one lambda of `filter`,
  `anyMatch`, `allMatch`, `noneMatch`, `forEach`, `peek`, `takeWhile` or `dropWhile` called on `Stream.of`,
  `List.of`, `Set.of` or `Arrays.asList` of such values. The fast path and the null branch of `ReferenceEquality`
  above are not reported either. A `Boolean` parameter, field, call result, cast or deserialized value against
  `Boolean.TRUE`, `new Boolean(...)` directly or through a local, two `Boolean` variables, boxed ids read from
  objects, constants outside the cache, `reduce` accumulators, an ordering next to `==`, the branch of
  `a != null || b != null` and fields in the null branch stay reported. The same decision (`equality_skipped`)
  holds for `ReferenceEquality` and, in the engine's default hardened mode, for SpotBugs `RC_REF_COMPARISON` and
  `RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN`; `--spotbugs-exact` reports them as SpotBugs does. PMD
  `CompareObjectsWithEquals` has no such skip for boxes and still reports the cached boxes and the null branch.
- PMD `CompareObjectsWithEquals` (#4279): not reported when one side of `==` or `!=` is `this`, or when the comparison
  is the shortcut before a value test of the same two variables (`a == b || a.equals(b)`, `compareTo` or
  `Objects.equals`, behind null tests of the two at most, or `a != b && !a.equals(b)`). PMD already leaves enums and `Class` out. Nor is it reported when the
  type of either side has no `equals` of its own, decided as for `ReferenceEquality` (#3821): `==` and `equals` give
  the same answer there. A `String` or boxed value, another JDK type that can be extended, a record, an unbounded type
  variable, a type with a superclass the run cannot read, and an interface with an implementation in the sources that
  declares or inherits `equals` stay reported. Known limit: a subtype that only a library declares is not seen. PMD
  itself, when it runs the rule for a module the engine hands back, cannot see any of this and still reports them.
- `ThreadLocalUsage` (#4070): an instance `ThreadLocal` field is not reported when the file proves no value outlives
  a call: a private field created as a plain `new ThreadLocal<>()` (not an `InheritableThreadLocal`, whose value a
  thread started meanwhile copies, and no initial value for `get` to store), used only through `get`, `set` and
  `remove` anywhere in its top-level class, whose every `set` sits in a `try` of the same method whose `finally`
  calls `remove()` or `set(null)` on it, preceded in that block only by comments and such clears of other final
  fields of the class made by `new ThreadLocal<>()`, `new InheritableThreadLocal<>()` or `ThreadLocal.withInitial`
  (anything else before the clear may throw and skip it); the field carries no annotation, and its class and the classes around it none beyond `@SuppressWarnings`,
  `@Deprecated` and `@FunctionalInterface` (another one, such as Lombok's `@Getter`, may hand the field out). It is
  also spared when the class owns its only instances: an enum, or a class with only private constructors, no
  annotation on the class, a constructor or a field, not `Serializable` or `Cloneable`, and no subclass,
  constructor reference or class literal in the file, which the file creates exactly once, in a static final field
  of the class itself or of a private static class nested in it (a lazy holder). Everything else keeps the finding
  (`engine/tests/errorprone_thread_local_usage.rs`).
- `ThreadLocalUsage` (#4070, #4446): in a Gradle or Maven run of the whole build, the build index also drops the
  finding on a final instance field when every creation of its class and subclasses is in a static initializer of the
  build, or in a constructor of one of them, and each concrete one is used. It keeps it when a module that could use
  the class is unknown, or the class is published, extends or implements a type from outside the build, carries an
  annotation other than `@Deprecated`, is named in a string or resource, has its class literal or a constructor
  reference taken (also in its own code, so a logger built from `A.class` keeps it), or is created anywhere else,
  also in a lambda of an initializer. Code in tests does not count. Reflection that starts from `getClass()` or from a
  generic type (a JSON mapper given `List<A>`) is not seen.
- `MockitoDoSetup` (#4162): `doReturn(...).when(spy).m()` is not reported when the stubbed variable is a Spring spy,
  declared with `@SpyBean` or `@MockitoSpyBean`, as it already is for `@Spy` and `Mockito.spy(...)`: `when(spy.m())`
  runs the real method first, which is why `doReturn` exists. Still reported: `doReturn(...).when(mock).m()` on
  `@Mock`, `@MockBean` and `@MockitoBean` variables.
- `RecordComponentAccessorAnnotationConflict` (#4204): the constructor check looks at the canonical constructor only,
  the one whose parameters repeat the record components in name and type (types are the same by text or by the
  type they resolve to). A secondary constructor, which delegates
  to the canonical one, never drops the component annotations, and a compact constructor was never reported. Still
  reported: an explicit canonical constructor in the non-compact form whose parameters lack the annotation.
- `UnnecessarilyVisible`, `JavaxInjectOnAbstractMethod` and `InjectOnConstructorOfAbstractClass` (#4242): not
  reported in a class that extends or implements any type of the Gradle API (`org.gradle.*`, for example
  `DefaultTask`, `Plugin` or a `WorkAction`; a class that itself lives in `org.gradle.*` is not one). Gradle generates a subclass of these classes and injects services
  through `@Inject` abstract getters and constructors. The skip keys on the class's supertypes, not on the
  annotation: the three checks still report on Guice, Dagger and JSR-330 classes that are no Gradle types, including
  a class nested in a Gradle type that is no Gradle type itself. The package-private variant of these members is
  skipped too, as the maintainers did not verify which visibility Gradle accepts.
- `UnrecognisedJavadocTag` (#4253): a `{@code}`, `{@link}` or `{@linkplain}` in the doc comment of a field Lombok
  writes accessors from is no longer reported when the comment parser recognised it. Lombok copies the comment to the
  generated accessors with every position at the start of the field, so Error Prone cannot match a recognised tag to
  its place and reports each one. A tag the parser cannot read (a missing closing brace) is still reported, once at
  the field, and so is one in a field that has no accessors written from it
  (`engine/tests/fixtures/errorprone-fp/lombok-javadoc`, with the class files javac and Lombok 1.18.36 wrote in
  `lombok-javadoc-classes`).
- `UnusedNestedClass` (#4254): a nested class carrying `@Conditional`, or an annotation meta-annotated with
  `@Conditional` (every `@ConditionalOn...` of Spring Boot), is not reported, as Spring reads the member classes of
  a nested condition (`AnyNestedCondition`, `AllNestedConditions`, `NoneNestedConditions`) by reflection. An
  unannotated nested class stays reported, also inside a nested condition: such a helper is no condition.
- `CheckReturnValue` (#4275): a one-argument method that Lombok wrote and that returns its own class is a fluent
  method and may be dropped: the setters of a Lombok `@Builder` or `@SuperBuilder` builder class and the setters of
  `@Accessors(chain = true)`. Both are read from the class files of the build (`--classes`) and need the
  `@lombok.Generated` marker Lombok adds by default from 1.18.34 (earlier, `lombok.addLombokGeneratedAnnotation =
  true`). A method whose name is `with` followed by an upper-case letter or `_` is taken for a `@With` method, which
  hands back a copy, and stays reported, as do `build()`, `toBuilder()` and every other method (`engine/tests/fixtures/errorprone-fp/lombok-builders`).
- `IdentifierName` (#4129): a name that is the written form of a value is not reported, as a rename changes that
  form. The constants of an enum are spared when the run turns the enum to or from text: `Shade.valueOf(...)`
  (also `Enum.valueOf(Shade.class, text)` and `Shade::valueOf`) or `name()` on one of its values. The public
  instance fields of a class are spared when a Gson or Jackson mapper binds the class (it, or a class holding it in
  a field, is passed to `fromJson`, `toJson`, `readValue`, `writeValue`, `writeValueAsString`, `convertValue` and the
  like, as an argument, a class literal or a `TypeToken` or `TypeReference`), or when the class or one of its fields
  carries a `com.fasterxml.jackson.annotation` or `com.google.gson.annotations` annotation, unless the field names
  its written form itself with `@SerializedName`, `@JsonProperty` or `@JsonAlias`. The files of the run are read
  again, one after the other, the first time a name asks.
  Still reported: locals, parameters, private fields and methods, static fields, enum constants and public fields
  with no such use or annotation (`engine/tests/fixtures/errorprone-fp/serialized-names`).
- `NullAway` (#4174): a `get(key)` on a map is not taken as `@Nullable` in two closed cases. The map is a private
  final instance field of enum keys, every constructor of the class either calls `this(...)` or fills it, at the top
  level of its body and before any `return`, with `for (K key : K.values()) field.put(key, <not null>)` (a `new`
  expression, an array creation, a string literal, a lambda or a call of a factory of `List`, `Set`, `Map`,
  `Collections`, `EnumSet` or `Arrays`), no `return` comes before the loop, neither the class nor the field carries a
  Lombok annotation, the key read is of type `K`, and every other use of
  the field in the file is `get`, `put`, `putIfAbsent`, `computeIfAbsent`, `containsKey`, `getOrDefault`, `size` or
  `isEmpty` (no `remove`, `clear`, view, assignment outside a constructor, return or argument). Or the call just before
  the read is to a private, final or static method of the same class, picked by the type of its parameter, whose one statement is `field.computeIfAbsent(key,
  ...)`, `field.put(key, <not null>)` or `field.putIfAbsent(key, <not null>)`, possibly behind `if
  (!field.containsKey(key))` or `if (field.get(key) == null)`, with the key as its parameter (any map field of the class, static ones too): that call settles the
  entry for the key it is given, as an inline `put` does in NullAway. Every other `get` on a map stays `@Nullable`,
  among them maps filled from outside the constructor, by a loop that skips a constant, or in a class with a
  constructor that does not fill them (`engine/tests/fixtures/errorprone-fp/map-fills`).
- `CheckReturnValue` (#4185): a call that is the sole body of a lambda (expression or single-statement block), or a
  method reference, passed to `MockedStatic.when` or `MockedStatic.verify` (or `InOrder.verify` with a
  `MockedStatic.Verification`) is not reported, matching Mockito's `when`/`verify`. Ignored calls in other statements
  or in multi-statement lambdas stay reported.
- `DefaultLocale` (#4208): `DateTimeFormatter.ofPattern` is not reported for a constant pattern whose fields all print
  digits or an offset, and a format string is not reported when its only conversions besides the ones Error Prone
  allows are `%x` and `%X`. Still reported: text fields (`MMM`, `EEE`, `a`, `G`, `z`), week fields (`Y`, `w`, `e`),
  a pattern that is no constant, a formatter handed straight to `localizedBy` or `withLocale`, `%d`, `%f`, `%e` and
  `%S`.
- `PreferJavaTimeOverload` and `JavaDurationGetSecondsToToSeconds` (#4199): not reported when the project compiles for
  a release that lacks the suggested method: `Thread.sleep(Duration)` before 19, `TimeUnit.convert(Duration)` before
  11 and `Duration.toSeconds()` before 9. The level is `--release`, else `--source`.
- `NullAway` (#4179): `get(true)` and `get(false)` on a map from `Collectors.partitioningBy` with a predicate alone, in
  place or through a local that is not reassigned, are not `@Nullable`. What an `Optional.filter` lambda proves about
  its value also holds in the `map`, `flatMap` or `ifPresent` lambda right after it, as NullAway already does for
  streams.
- `IdentifierName` (#4110): no new name is suggested or applied when it would start with a digit (`_3Widgets`). The
  finding stays.
- Sources that do not compile (#4421): Error Prone runs no check on such a compile and the run says it was skipped.
  When the engine runs every check that can report there, it still reports on the sources and writes no such note.
  This needs a source that changed between the build's own compile and nitpicker's.

## Checks spared in annotated classes

`classExemptions` in `checks.json`; a unit test checks that this table lists exactly its checks.

| Check                               | Spared in classes annotated                                                                       | Why                                                                                                  |
| ----------------------------------- | ------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `IdentifierName`                    | `@AnalyzeClasses`                                                                                 | ArchUnit names a rule after its `@ArchTest` field, and its convention is a lower_snake_case sentence |
| `PrivateConstructorForUtilityClass` | `@Configuration` (and so `@SpringBootApplication`, `@SpringBootConfiguration`), `@AnalyzeClasses` | Spring's CGLIB proxy and ArchUnit's runner need a non-private constructor                            |
