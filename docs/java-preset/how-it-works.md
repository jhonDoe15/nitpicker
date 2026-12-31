# How it works

Part of the [Java preset guide](../java-preset.md).

```
gradle -I languages/java/gradle/nitpicker.init.gradle nitpickerJava   (per snapshot: base, head; Maven builds: see below)
  -> <report dir>/modules.json and, per Gradle project that applies java, <report dir>/<key>/{pmd.sarif, spotbugs.sarif, errorprone.json, format.txt, jacoco.xml, checkstyle.xml, checkstyle-<source set>.xml, archunit/*.xml, spring-arch.json, structure.json, classes.json, pit/mutations.xml, jdeps.txt, jdeps-classes.txt, forbidden-apis.txt, cpd.xml, dependencies.json, guards-plan.json, javac-lint.txt, permits.txt, manifest.json}
     (nitpickerLint runs node languages/java/adapters/gradle-reports/gradle-guards.mjs on its guards-plan.json)
  -> languages/java/adapters/reporting/java-reports.mts       (readJavaFindings, via the ingesters)
  -> languages/java/adapters/spring/java-spring.mts    (spring findings read straight from application*.properties/yml, no Gradle report; only when manifest.json says spring: true)
  -> compareFindings(base, head, renames)               (languages/java/adapters/java-diff.mjs)
```

- **Gradle side: `languages/java/gradle/nitpicker.init.gradle`.** (It lives inside the npm package
  directory so that `files` can ship it; slice 1 had it at `java/` in the repository root.)
- **Gradle side, continued.** An init script, not a plugin: the consumer build is
  not edited, and the base snapshot (a git worktree of the merge base) is analyzed with exactly the
  same tools and versions as head, even if the base predates any adoption. It registers
  `nitpickerJava` in every project that applies the `java` plugin. Every tool version is pinned
  exactly in one map at the top of the file (PMD 7.16.0, SpotBugs 4.9.8 with the find-sec-bugs plugin 1.14.0, google-java-format 1.35.0,
  JaCoCo 0.8.16, PIT 1.22.1, Checkstyle 13.5.0, Error Prone 2.50.0, NullAway 0.14.2). Tools run from their own configurations (`nitpickerPmd` and so on), so they never
  touch the consumer's compile classpath. Nitpicker passes `-Pnitpicker.reportDir=<dir>`, a
  temporary directory outside the project, and the task writes only below it, one subdirectory per
  Gradle project (layout in [internals.md](../internals/presets/java.md#java-report-directory)). A build script
  that writes to `build/nitpicker` therefore changes nothing nitpicker reads. Run by hand without the property, the task
  writes to `build/nitpicker/` of each project. The tools resolve from Maven Central, which the init script adds to each
  project, unless `settings.gradle(.kts)` sets `repositoriesMode` to `FAIL_ON_PROJECT_REPOS` (Gradle then refuses a
  project repository): the repositories the settings declare are used, and they must include Maven Central or a mirror.
- **SpotBugs classpath.** SpotBugs analyzes a module's own classes and reads the classes of the build's
  other modules from `spotbugs-aux-classpath.txt` in its report directory: on Gradle the entries of the
  main compile classpath inside the root project directory, on Maven the entries of the
  module's compile classpath inside the reactor root. Detectors that need a supertype declared in
  another module see it: `EQ_DOESNT_OVERRIDE_EQUALS` reports a subclass that adds fields to a value
  class of another module and inherits its `equals`. Library jars stay off it, as before: with them,
  `EI_EXPOSE_REP2` would report every injected framework object (an `EntityManager`, a `JdbcTemplate`)
  as stored mutable state. The Kotlin preset passes the whole classpath in modules that apply the Kotlin
  plugin.
- **Multi-project builds.** Every project that applies the `java` plugin is analyzed, the root
  included when it applies it; paths in findings are relative to the directory Gradle runs in, so a
  subproject's findings carry its folder (`lib/src/main/java/...`). A build where no project applies
  the plugin, or a project whose reports are missing, is a tool error, never a pass. Projects of
  an `includeBuild` composite build (in `settings.gradle` or in `pluginManagement`, such as a
  `build-logic` convention-plugin build) and `buildSrc` are separate builds: they are neither
  analyzed nor configured, so Gradle builds their plugins as it would without nitpicker, except that a
  quick run starts none of their tests (see "Tests of the build logic" below). A top build
  that only includes builds with Java or Kotlin code is a monorepo: each included build is gated as
  a project of its own (see [Monorepos](../usage.md#monorepos)), and a run inside a build where no
  project applies the plugin names the included builds and the `projects` list that gates them. Each project
  runs every tool (tests, JaCoCo, PIT included) in the one Gradle invocation, so a build of several
  projects costs about the sum of single-project runs; Gradle's own `--parallel` setting applies. A
  comparison narrows this to the affected projects, see
  [affected modules](multi-module-scope.md).
  File limits, coupling (with the stability direction) and package cycles are evaluated once over
  all projects, as for Maven modules, so a package dependency from one project to another counts
  and a cycle through two projects is one cycle. Packages and classes of a project other than the
  root are named with its folder (`lib/demo.lib`), so two projects that share a package or class
  name stay apart, and a dependency goes to the project that declares the class (its own first).
  A project's names depend only on its own folder, never on how many projects there are: a lone
  subproject is named with its folder too. The `permits.txt` of every project is merged with the
  same names, so a sealed type's `permits` edge is left out whichever project declares it. The
  root's names and identities are as in a one-project build, which reads its own jdeps reports
  unmerged.
- **Test retries.** A test that fails once is a failing test, whatever retry the build configures.
  On Gradle, after the projects are evaluated and again when the task graph is ready, the init
  script sets `maxRetries` to 0 (and `failOnPassedAfterRetry` to true) on the `retry` extension of
  every `Test` task (the `org.gradle.test-retry` plugin) and on Develocity's `develocity.testRetry`
  when it has one; a project without them is untouched. The JUnit XML is also read after a build
  that succeeded, so a failing test still fails the run when the build ignores test failures
  (`ignoreFailures = true`) or retries in some other way. A test case that failed an attempt and
  passed a later one is listed as failing, as `failed, then passed on a rerun` with a hint to fix
  the flaky test. With `tools.tests.precedence` listing `"project"`, the `maxRetries` the build sets
  is kept (see [Test retries](../usage.md#test-retries-in-the-python-java-and-kotlin-presets)) and a
  test that passed on such a retry is not listed. Maven is below.
- **Spring AOT.** With the GraalVM native plugin, Spring Boot adds the `aot` and `aotTest` source
  sets, whose sources `processAot` and `processTestAot` generate, and puts the `aotTest` output on
  the `test` classpath, so `test` would run `processTestAot` (a Spring context start per test
  context) and compile what it generates. Nitpicker skips both tasks (`onlyIf`), as it skips Spring
  AOT processing on Maven (`-Dspring-boot.aot.skip=true`), so the tests run on the JVM as usual.
  The processing still runs when the tests may run in AOT mode: on Gradle, when a `Test` task has
  `-Dspring.aot.enabled=true` among its JVM arguments (from `systemProperty`, `jvmArgs` or an
  argument provider) or in its environment, or when any build script, `gradle.properties` or
  `spring.properties` of the build mentions `spring.aot.enabled` (a setting made in `doFirst` is
  only visible that way); on Maven, when the effective `argLine` or system properties of Surefire
  or Failsafe set it. A source set with at least one source directory under the build directory and
  no existing one outside it is generated code (unless the build directory holds the project
  itself): it is never a test source set unless a `Test` task runs its classes, so no tool
  compiles, lints or counts it.
- **Integration tests on Gradle.** As on Maven (Surefire and Failsafe in `verify`), a project's
  integration tests are run and counted, following what the project's own build runs: Nitpicker runs
  `test` and every `Test` task that `check` depends on. A test suite of the `jvm-test-suite` plugin
  (`integrationTest` and so on) is one of them only when the project wires it with
  `check.dependsOn testing.suites.integrationTest`, because the plugin wires `test` alone, just as
  Failsafe runs only when it is bound to a phase. A task `check` does not run is not run and not
  counted. A checked task that the build skips (`enabled = false`, `onlyIf`) adds nothing: the JaCoCo
  data and the JUnit XML an earlier run left behind are ignored (Maven deletes stale reports before
  it builds) and PIT leaves its tests out. The JaCoCo data of the checked tasks is merged into one
  report (coverage, CRAP and `changed-branch-coverage` count what an integration test covers), and
  their JUnit XML goes to `test-results/<task>/` with the integration budget of the
  [slow test](slow-tests.md) rule (any task but `test`). Every checked task also has its own PIT run
  and, when the task holds ArchUnit classes, its own ArchUnit run (see
  [Slice 4](slice-4-archunit.md) and [Slice 7](slice-7-mutation-with-pit.md)).
- **Nitpicker side: `languages/java/adapters/`.** `runJavaPreset` runs the task,
  `readJavaFindings` converts the reports, `runJavaDiff` does worktrees, rename map, comparison.
  `languages/java/adapters/java-analyzer.mjs` wraps all of it as one analyzer named `java` for the CLI (slice
  2, below).
- **Base snapshot dependencies.** Gradle resolves from its own cache, so unlike npm no install step
  is needed, and the X7 dependency hook (`dependency-hooks.mjs`) is not used by slice 1. If a
  project vendors dependencies in the tree, a `gradleDependencyHook` with the manifests
  `build.gradle(.kts)`, `settings.gradle(.kts)`, `gradle/libs.versions.toml` and `gradle.lockfile`
  fits the X7 interface.
- **Failure policy.** If Gradle fails on either snapshot (does not compile, tests fail, tool
  crashes, no `gradle` on the PATH, unreadable reports), nothing is silently skipped. `runJavaDiff`
  (the library entry) throws; the CLI path maps the failure to a `tool-error` finding, see slice 2:
  `gradle-failure` (exit 2), or `internal-error` when nitpicker's own code fails (a `TypeError`,
  `RangeError`, `ReferenceError` or `SyntaxError`, such as an unreadable report). Failing tests are
  not a Gradle failure: when the test reports name them, the build runs again without the tests of
  those projects, and each one gets a `tests-failed` tool error (exit 1 on the head, a red-base note
  on the base) while the other checks keep their findings.
  A head that does not compile is not a tool failure: each compiler error (javac, Error Prone,
  kotlinc; on Maven the compiler plugin's `[ERROR] file:[line,column]` lines) becomes a
  `build/compile-error` finding at its file and line (exit 1), and one `compile-failed-skipped`
  notice says the other checks did not run. The comparison then reports no base finding as
  resolved. A base that does not compile stays a `gradle-failure` (or `maven-failure`).
  The one exception is a base snapshot whose test reports name failing tests while the head passes:
  that is a note and the run goes on (see [A base whose tests fail](../usage.md#a-base-whose-tests-fail)).
  A base that fails for another reason, or whose tests fail without a named failing test, still
  fails.

## Build cache and side-by-side tools

- **Gradle build cache.** Every Gradle run, quick or full, passes `--build-cache` for Java and
  Kotlin, so tasks whose inputs did not change between the base and the head snapshot (an unchanged
  module, a repeated run) are restored from the build cache (the local one in the Gradle user home,
  and a remote one only as the build's own `settings.gradle` configures it). The project's `Test`
  tasks, the ArchUnit ones included, are never served from the cache (`outputs.doNotCacheIf` in the init script): a test can read
  inputs Gradle does not track (a file read by a relative path, the environment), so the head
  snapshot runs its own tests. Checkstyle tasks are not cached either, since their report names
  files by absolute path and the guard rules are written while they run. An ArchUnit run can read
  inputs Gradle does not track (a freeze store, `archunit.properties`), and a cache hit would skip
  the check that it ran. Compilation and the JaCoCo report stay cacheable; the other nitpicker
  tasks (PMD, SpotBugs, Error Prone, PIT, the report tasks) are not cacheable. Measured on the
  multi-project fixture, a second run after a one-file edit took 20.8 s with the cache against
  21.7 s without (median of 3): most of that time is in the analyzers, so the gain grows with the
  number of unchanged modules and with compile time, Kotlin in particular.
- **Quick Gradle runs.** For Java and Kotlin, `--quick` puts `-XX:TieredStopAtLevel=1` and the
  usual 240 MB of code cache first in `JAVA_TOOL_OPTIONS` for Gradle, including daemon pre-start and child JVMs. HotSpot spends less
  time optimizing code that runs briefly. For long builds, set `-XX:TieredStopAtLevel=4` in
  `JAVA_TOOL_OPTIONS` to restore all tiers. Full runs add no flag. A reused daemon keeps its
  original compiler settings, even for later builds outside nitpicker. Run `./gradlew --stop`
  before switching if you need the new setting to take effect immediately.
- **Tests of the build logic.** Gradle builds `buildSrc` and the included builds before it configures the
  first project, and a build whose `buildSrc` jar depends on `check` runs their tests there. In a `--quick`
  run the `Test` tasks of these nested builds finish without starting a test, so a task that reads their
  output finds empty folders; a full run runs them. A nested build does not get the run's `-P` properties,
  so `gradle/state/build-logic-tests.gradle` reads `nitpicker.quick` from the root build. Gradle does not
  pass init scripts of the command line to a build that a `GradleBuild` task starts, so its tests still run.
- **Gradle task state.** In a temporary checkout nitpicker's own tasks and the Checkstyle tasks do
  not track state: the checkout is new on every run, so Gradle would fingerprint their inputs,
  keep the file records in the daemon's memory and never read them again. Compilation and the
  JaCoCo report keep their state and stay cacheable.
- **Short Maven runs.** The runs that read the effective POM and resolve the tools' jars, and the build
  of a `--quick` run and of Error Prone's fixes in a `--fix` run, start with `-XX:TieredStopAtLevel=1` (the JVM's fast compiler alone) and the code
  cache it would otherwise shrink to 48 MB, ahead of your `MAVEN_OPTS`. An option you set there wins:
  `-XX:TieredStopAtLevel=4` restores all tiers for a long build. Maven reads `.mvn/jvm.config` before
  `MAVEN_OPTS`, so the same option in that file does not. The build of a full run keeps the JVM's
  defaults, except when it is repeated without its tests because they ran out of time.
- **Maven modules side by side.** A `--quick` run that starts no tests builds the modules with
  `--threads`, one per module up to one per CPU, or fewer when memory is short or the heap set in
  `MAVEN_OPTS` or `.mvn/jvm.config` holds less than 512 MB for each. It keeps building one module at a
  time when:
  - the project sets its own threads (`.mvn/maven.config` or `MAVEN_ARGS`);
  - a module has a plugin that runs before the tests and is not known to be safe in parallel;
  - a module reads or writes a folder outside itself, or its annotation processor is another module it
    does not depend on. Maven does not know that order, so a parallel build could use an old file. A single
    file outside every module that builds classes is fine;
  - a module that builds classes holds another module in its folder.

  When a parallel build fails, it runs again one module at a time, and only that build is reported. A build
  that ran out of time or was interrupted (Ctrl-C) does not run again.
  Code that does not compile is therefore built twice: 17 s instead of 14 s on a project of seven
  modules (one run each). A full run always builds one module at a time, because tests may share ports
  and files. A `--fix` run compiles the modules for Error Prone's fixes by the same rules.

- **Maven tools side by side.** The per-module tools (PMD, SpotBugs, Error Prone, the format
  check, Checkstyle, structure metrics, jdeps) run side by side in every Maven run, through the
  process supervisor in `languages/java/maven/parallel/`, at most one per CPU. Measured against
  running the same tools one after another (full runs, findings identical): 14.1 s against 17.0 s
  on the single-module fixture (median of 4) and 23.0 s against 28.7 s on the three-module fixture
  (median of 3). A `--quick` run puts these tools of all modules into one queue, so a large module does
  not leave cores idle while the next ones wait: 42.8 s against 44.7 s on a project of seven modules
  (mean of 4 pairs, findings identical). Error Prone's JVM, for source sets the engine leaves to it,
  then gets the memory of one tool slot instead of two. The Kotlin tools (detekt, the formatter) still
  run module by module before that queue. A full run checks one module after the other, because PIT
  already uses every CPU inside its module. With an injected process runner (tests) the tools run one after another in the
  calling process.

## Large Gradle builds

- **Projects without sources.** `nitpickerPmd` is skipped, with an empty `pmd.sarif`, in a project
  that has no main or test source folder, such as the root or an aggregate parent of a
  multi-project build. PMD reads an empty `--dir` as its working folder, the project folder, so it
  used to scan the sources of every subproject again: on a 436-subproject build that was about 68%
  of all PMD time.
- **Memory.** Gradle runs size the tool JVMs from the machine's memory, as Maven runs do: every JVM
  that sets no heap of its own (PMD, SpotBugs, Error Prone, the structure program)
  gets `-XX:MaxRAMPercentage` of 75% divided by the tool slots, through `JDK_JAVA_OPTIONS`
  (a heap the user already set there is kept), and `-XX:GCTimeRatio=4`, so each JVM collects
  before it grows its heap toward that ceiling. Gradle starts its Checkstyle workers with a 512 MB
  heap of its own, so the Checkstyle tasks get the same share as their `maxHeapSize` (the `-Xmx`
  in `JDK_JAVA_OPTIONS`, or without one its `-XX:MaxRAMPercentage` as a size: an `-Xmx` wins, as in
  the JVM); a `maxHeapSize` the build sets stays. When memory allows fewer slots than there are
  CPUs, `--max-workers` drops to the slot count (or to the build's own lower
  `org.gradle.workers.max`). When the daemon or a JVM runs out of memory, the tool error names
  the machine's memory and the number of tool JVMs.
  When Gradle loses its daemon or a tool JVM is killed (exit 137), nitpicker runs that build once
  more with one worker and without engine sessions, which is slower, and the report says so.
- **SpotBugs off by default.** When nitpicker's engine covers a module, no SpotBugs JVM starts: the
  engine's rebuilt patterns are the SpotBugs findings, and the patterns of the detectors not rebuilt
  yet are not reported (#4499). Set `NITPICKER_SPOTBUGS_JVM=1` to keep SpotBugs running beside the
  engine for them. A module the engine does not cover (the Kotlin plugin under the Kotlin preset, annotation processors other than
  Lombok, project SpotBugs settings, no classes of `compileJava`, Java files that the Groovy or
  Scala compiler compiled) still runs SpotBugs, with a run note that says why, and so does a module
  the engine hands back. A Maven module without Java sources whose output folder holds no class file
  (tests only, with resources or bundled jars) starts neither. In a module with Kotlin or another
  language next to Java, the engine checks the Java classes; the classes of the other language get
  no SpotBugs rows without the Kotlin preset. With `NITPICKER_SPOTBUGS_JVM=1` SpotBugs reads all
  classes of such a Gradle module with every pattern (#6865); a Maven module has one class folder,
  so there it runs beside the engine as in any other module. An engine that is off, missing or fails
  leaves its notice and starts no SpotBugs.
- **SpotBugs beside the engine.** With `NITPICKER_SPOTBUGS_JVM` set, SpotBugs starts while
  nitpicker's engine still checks the patterns it has rebuilt, with those patterns left out. When
  the engine is off, cannot read the JDK or fails, SpotBugs still runs only with those
  patterns left out: the engine's report stays empty and the run carries one notice for it, so no
  second SpotBugs JVM starts. Only when the engine hands the module back (a class file it cannot
  read, or one that does not match its source) does SpotBugs run again, with only nitpicker's
  deliberate drops left out.
- **Checks without Gradle (trial).** With `NITPICKER_JAVA_RUNNER=own`, a run of the Java preset starts Gradle
  once, to compile what is not compiled yet and to write down what each Java project is made of: its source sets,
  class paths, processors, compiler settings and dependencies. In that one start Gradle also runs the test tasks
  that `check` reaches, with the JaCoCo agent, and the ArchUnit classes; a quick run (`--quick`) runs only the
  latter. Gradle then exits, and the runner that checks Maven modules checks the projects, coverage and mutation
  testing included, so both build tools share one scheduler. PIT runs once for each test task, and the reports
  are merged. The findings are
  meant to be the same as those of the Gradle tasks. The Gradle tasks still check the project, with a run note that
  says why, when it does not compile or when Gradle cannot answer for another reason. In a quick run, classes of
  Kotlin, Groovy or Scala next to the Java ones are analyzed as the tasks analyze them; a full run of such a project
  still uses the Gradle tasks. A project whose Error Prone plugins need a newer Error Prone than nitpicker's fails
  (#7472). The Kotlin preset always uses the Gradle tasks. While the checks run, their reports are in
  `target/nitpicker` of each project and of the checked folder; the run removes them at the end.
- **Isolated Projects.** When the build's `gradle.properties` or the one in the Gradle user home
  turns Isolated Projects on (`org.gradle.isolated-projects`, or its earlier name
  `org.gradle.unsafe.isolated-projects`), nitpicker turns it off for its own run with the same
  property set to `false` on the command line, since it runs with `--no-configuration-cache`.
- **Dependency verification.** nitpicker's own tool configurations (its `nitpicker*`
  configurations, the JaCoCo agent it pins, and the Error Prone and PIT launcher classpaths) are
  not verified against the build's `gradle/verification-metadata.xml`, which does not list them; the
  project's own configurations are still verified.
- **`check` that depends on `jacocoTestReport`.** The walk over `check`'s dependencies that finds
  the test tasks does not enter JaCoCo report tasks or nitpicker's own tasks, whose dependencies
  are that walk again, and quick runs leave the project's `jacocoTestReport` as it is.
