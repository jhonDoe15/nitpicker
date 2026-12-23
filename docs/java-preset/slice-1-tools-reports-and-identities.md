# Slice 1: tools, reports and identities

Part of the [Java preset guide](../java-preset.md).

Identity is how a finding is matched between base and head. It never contains a line number, so a
finding that only moves stays baselined. The comparison key is already
`tool, rule, path, symbol, identity, classification, metric name`; "identity" below is what each
tool adds on top of rule and path.

| Tool                                                                             | Report                     | Ingester                                                    | Classification                                          | Identity                                                                                                            |
| -------------------------------------------------------------------------------- | -------------------------- | ----------------------------------------------------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| PMD (`pmd`)                                                                      | SARIF 2.1.0                | `ingestSarif` (X5), after URI rewriting                     | enforceable: every reported violation                   | The rule's message text (PMD names the offending field, method or variable in it). Repeats get `#2`, `#3` in order. |
| SpotBugs (`spotbugs`)                                                            | SARIF 2.1.0                | `ingestSarif` (X5), after URI rewriting                     | enforceable: every reported bug                         | SpotBugs' message arguments (class, method or field, called method). Repeats get `#2`, `#3` in order.               |
| google-java-format (`google-java-format`; `palantir-java-format` for that style) | file list from `--dry-run` | `ingestFormatCheck` (new, `shared/ingest/format-check.mts`) | enforceable                                             | The constant `format`; the file path is the key. One finding per unformatted file.                                  |
| JaCoCo (`jacoco`)                                                                | XML                        | `ingestJacoco` (X6)                                         | descriptive: `line-coverage` metric, `uncovered-method` | As in X6: class and method name plus descriptor.                                                                    |

Notes on the glue in `java-reports.mts`:

- **Paths.** PMD writes absolute `file://` URIs; SpotBugs writes paths relative to a source root
  (`demo/Bad.java`); JaCoCo writes package-relative paths. All become project-relative
  (`src/main/java/demo/Bad.java`). `manifest.json` lists the project's source roots, and a relative
  report path is attached to the root where the file exists.
- **Files PMD could not process.** PMD still writes a report when it fails on some files (exit code 5)
  and lists each failure in `runs[0].invocations[0].toolExecutionNotifications`, with the file and the
  exception text. Each one becomes a `pmd/processing-error` finding on that file with the first line of
  the exception, so a file with no PMD findings is not read as clean. It is a descriptive notice and not
  a tool error: PMD's own type-resolution bugs fail the same files on every run, and a tool error would
  keep the gate red for a cause the project cannot fix. The finding has the same identity on both sides, so
  a file PMD fails on in both snapshots is listed in a full run and is not a new finding in a comparison;
  a file that fails only on head is new. The findings of that file are not removed from either side.
  Both the Gradle and the Maven build read the report the same way. PMD stops writing its report in the
  middle of a failure whose text holds half of a surrogate pair (a Java string such as `"\uD83D"`). The
  report is then read up to that point: its findings are kept and the cut-off failure keeps its file and
  first line.
- **Rules that crash on a file.** When one rule throws on a file, PMD logs `Exception applying rule X on
file Y, continuing with next rule` and checks the file with the other rules. Both builds keep PMD's
  stderr in `pmd-log.txt` next to `pmd.sarif`, and each crashing rule becomes one descriptive
  `pmd/rule-crashed` note that names the files it skipped. Its identity is the rule name, so the same crash
  on both sides is not new. The report's notification for that file is not also read as a processing error.
- **Keys built from a runtime value.** PMD's `HardCodedCryptoKey` reports any key that contains a string
  literal, so `new SecretKeySpec((timestamp + "\n" + secret).getBytes(), ...)` is reported although the
  secret is configured. `crypto-keys/crypto-key-filter.mjs` reads the source at the finding (PMD points
  at the literal), takes the key expression (the first argument of `new SecretKeySpec(...)`, or the
  initializer of the variable the literal is assigned to) and drops the finding when it holds a method
  parameter, a field or local that is not a constant or only literals, a member of another object, or a
  call other than the conversions that keep a literal a literal (`getBytes`, `toCharArray`, a Base64 or
  hex `decode`, `valueOf`, `substring` and similar). Names in capitals count as constants. A key made only
  of literals and constants is still reported. The Kotlin preset reads the same report for its Java files.
- **Identity injection.** Neither tool emits `partialFingerprints`. The glue sets one
  (`nitpicker/subject`) from the message text (PMD) or message arguments (SpotBugs; for a
  find-sec-bugs pattern also the enclosing class and method name, without its parameter list), so
  the SARIF ingester's `fp:` identity path is used and the line is never involved. The alternative, the
  ingester's default hash of rule, path and symbol, would treat two different unused fields in one
  file as indistinguishable repeats; matching by what the finding is about is more precise.
- **Several projects.** Each Gradle project's reports are read on their own and their findings
  joined. A finding about a whole project (path `.`, such as the mutation summary) gets
  `@<project path>` appended to its identity when the build has more than one project.
- **SpotBugs fields reached from outside.** `URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD` and
  `UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD` are dropped for a public class of a published library, whose consumers
  read and write its fields. An unread field is also dropped for a class a JSON library reads or writes (bound with
  `fromJson` or `readValue`, annotated for Jackson or Gson, or passed to `toJson` or `writeValueAsString`).
  `DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS` is dropped when the private map field is only ever assigned a new
  `HashMap`, `LinkedHashMap`, `TreeMap` or `ConcurrentHashMap`, in a file with no Lombok annotation that writes
  setters or constructors. Only the module's Java sources are read: a Kotlin class, or a model another module
  serialises, stays reported.
- **SpotBugs entity associations.** `EI_EXPOSE_REP` and `EI_EXPOSE_REP2` are dropped for a field
  annotated `@ManyToOne` or `@OneToOne`: an entity hands out its associated entity on purpose.
  Collections and other mutable values still fail, and the message names the copy (`List.copyOf`,
  `Map.copyOf`) or a record, and the exception.
- **SpotBugs constructor throws on Spring beans (#4168).** Known difference from SpotBugs.
  `CT_CONSTRUCTOR_THROW` is dropped for a class annotated with a Spring stereotype
  (`@Component`, `@Service`, `@Repository`, `@Controller`, `@RestController`), a configuration
  annotation (`@Configuration`) or `@ConfigurationProperties`, imported from Spring or written
  fully qualified: the container creates it, so a throwing
  constructor cannot leave a half-built object for a finalizer attack. A nested class is matched by
  its full chain (`Outer$Inner`), so an annotated `A.Cfg` does not hide `B$Cfg`. A custom
  meta-annotation that carries a Spring stereotype is not followed and still reports.
- **SpotBugs throws clauses a contract fixes (#4198).** Known difference from SpotBugs.
  `THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION` and `_THROWABLE` are dropped for an `@Override` method (a
  supertype declares the exception, whether or not SpotBugs can load it, or the override does not compile), for
  Spring Retry's `@Recover`, and for an AspectJ `@Around` advice that calls `proceed()`. An `@Override` of a
  generic `throws E` whose type argument the author chose is dropped too. `--spotbugs-exact` reports them.
- **SpotBugs Kotlin read-only collections (#4231).** Known difference from SpotBugs. For a `.kt`
  file, `EI_EXPOSE_REP` on a getter and `EI_EXPOSE_REP2` on a setter are dropped when the property
  is declared as a Kotlin `List`, `Set` or `Map`, which the compiler exposes read-only, matched by the
  nested class chain. A `MutableList`, an array, or a `List` that the file imports from elsewhere
  (`java.util.List`) still reports. A read-only property backed by a mutable list the caller passes
  in is no longer reported, because the declared type is all nitpicker reads.
- **SpotBugs initialization cycles.** SpotBugs reports a static initialization cycle
  (`IC_INIT_CIRCULARITY`) once per pair of classes in it, all with the same advice. The pairs that
  connect are joined into one finding per cycle, whose message names every class in it
  (`Initialization circularity among 3 classes: ...`). Its identity is the sorted class names, not
  the arguments of one pair, and it sits at the pair whose sorted names come first (a pair reported twice by its file), so a report that
  lists the pairs in another order matches the baseline. A cycle that gains or loses a class is a new
  finding. A pair whose classes cannot be read stays as SpotBugs reported it.
- **SpotBugs level.** SpotBugs marks lower-confidence findings with SARIF level `note`, which the
  SARIF ingester would classify as report-only. The preset instead fixes the threshold in the init
  script (`-low` with `security/low-priority.xml`, which keeps priority 3 only for a chosen list of
  patterns, so the rest of the report matches `-medium`) and treats everything the tool reports as
  enforceable.
- **Sources of weakness.** Identity from message text breaks if a tool version changes a message
  (pinned versions make this a deliberate bump, and the bump shows up as old findings resolved and
  new ones appearing, which the gate then flags: re-baseline on a tool bump). Hashed identities
  (JaCoCo, Checkstyle, SARIF hash fallback) include the path, so the rename map from git cannot
  remap them: a renamed file with such findings shows them as resolved plus new. `format` and
  `fp:` identities carry no path, so they follow renames.

**The project's PMD ruleset.** With `tools.pmd.precedence` listing `"project"`, PMD runs
nitpicker's ruleset and the project's together, on Gradle and Maven alike
(`adapters/tool-config/pmd-layers.mjs`). A rule the project names on its own, or defines inline,
is laid over nitpicker's definition of the rule: nitpicker's copy is excluded and the merged rule goes into
the project's ruleset file (PMD keeps the first reference of a rule, and a ruleset's `exclude-pattern`
applies to the file that holds it), so the project's priority, message and named properties win while the
properties it leaves unset keep nitpicker's values (xpath, `violationSuppressXPath`, `ignore...`). A
whole-category reference enables the rules nitpicker leaves out of that category (as single `<rule ref>`
entries, minus the project's `<exclude>`s) and nothing nitpicker already runs, and an `<exclude>` in the
project's file cannot turn a nitpicker rule off. With `["nitpicker", "project"]` nitpicker's values win
where both set one. A rule nitpicker runs through its test-only ruleset (`TestClassWithoutTestCases`, from
`pmd-test-ruleset.xml`) is never added to the project's file, so a project category reference does not run
it a second time; a project rule that names it is overlaid on that ruleset (`pmd-test-rules.xml`) instead.
The main-only ruleset (`pmd-main-ruleset.xml`, which holds the `security` category) works the same way: a
project reference to `category/java/security.xml` adds nothing, and a project rule that names one of its
rules is overlaid on it (`pmd-main-rules.xml`) and still runs on main sources only.

**Additional PMD categories (7.16.0).** The shared ruleset also runs the `performance` and
`multithreading` categories on main and test Java sources, and `pmd-main-ruleset.xml` runs the
`security` category on main sources only, since a test encrypts with a fixed key and IV to check known
output. Both hold with Gradle and Maven and for the Java sources of the Kotlin preset. Performance
rules cover redundant string allocation and conversion, builder appends, array copies, collection
conversion and `Files` streams instead of `FileInputStream`/`FileOutputStream`. Multithreading rules
cover `synchronized`, thread groups, calling `Thread.run()` directly, unsafe singleton publication,
shared formatters and `wait`/`notify`. `synchronized` is not allowed because the preset has one
locking style, a private final `ReentrantLock` taken right before `try` and released in `finally`
(with a `Condition` in place of `wait`/`notify`), not for performance: since JDK 24 a virtual thread
no longer pins its carrier inside `synchronized` (JEP 491). Security rules find hardcoded
cryptographic keys and IVs in main code; a constant IV that decrypts an existing format takes a path
exception. Each rule's message names the one allowed form and ends with the exception route.

**Rules added by PMD 7.16.0.** The `errorprone` and `bestpractices` categories gained five rules. Two
are on, with Gradle and Maven and for the Java sources of the Kotlin preset alike (one ruleset serves
all of them), and three stay off:

- `ExhaustiveSwitchHasDefault` runs on switch expressions and on switch statements that use a type
  pattern, a record pattern or `case null`. A classic or arrow switch statement keeps its `default`:
  Error Prone's `MissingDefault` and Checkstyle's `MissingSwitchDefault` ask for one there, so the
  rule skips statements with `violationSuppressXPath` and the three never contradict each other. A
  switch expression needs no `default` to compile, so dropping it makes the compiler flag a constant
  or permitted subtype added later. Error Prone's `UnnecessaryDefaultInEnumSwitch` is off, so no
  other tool reports the same switch. A combined `case null, default` label is skipped too: the
  `default` is what handles `null` there.
- `UnnecessaryWarningSuppression` reports a `@SuppressWarnings` value that silences nothing. The one
  accepted marker is `@SuppressWarnings("PMD.SpringDataNativeQuery")`, and this rule finds it left on
  a method that no longer needs native SQL. Any other PMD value is already `pmd/InlineSuppression`,
  which stands for this rule on the same line (an overlap pair). PMD does not see `// NOPMD`,
  because the run uses a suppress marker no code contains. The rule is only right when every rule
  that could fire runs together, which holds because nitpicker passes all its PMD rulesets to one
  run.
- `ImplicitFunctionalInterface` stays off. A port or use-case interface with one method that classes
  implement is a common, valid design, and `@FunctionalInterface` on it would say that lambdas are
  intended; the rule cannot tell the two apart, so it would flag real projects, among them the
  Spring fixtures of this repository.
- `ReplaceJavaUtilDate` and `ReplaceJavaUtilCalendar` stay off. The forbiddenapis `legacy-date-time`
  signature bans `Date`, `Calendar`, `GregorianCalendar`, `TimeZone` and `SimpleDateFormat` in every
  declaration and call, with the `java.time` replacement and the `toInstant()` conversion in its
  message. The PMD rules match only the declared type of a field, parameter or local and `new`: a
  second finding on the declaration line of a local, next to the one forbiddenapis puts on its first
  use (the line overlap rule does not join two lines), and one more on a local that is never used. A
  `Date` kept in a generic argument is missed by both.

Four rules of these categories are narrowed where their default flags code that has no other form
(see "PMD rules tuned by nitpicker" below).

Six rules of these categories are left out, each with its reason next to it in `pmd-ruleset.xml`:

| Category       | Excluded rule                         | Reason                                                                           |
| -------------- | ------------------------------------- | -------------------------------------------------------------------------------- |
| performance    | `AvoidInstantiatingObjectsInLoops`    | A loop that needs a distinct object per item is correct; hoisting changes it.    |
| performance    | `TooFewBranchesForSwitch`             | A small exhaustive switch is valid.                                              |
| performance    | `InsufficientStringBufferDeclaration` | A capacity hint is a micro-optimization; asking for one only adds magic numbers. |
| multithreading | `AvoidUsingVolatile`                  | `volatile` is a valid visibility primitive.                                      |
| multithreading | `DoNotUseThreads`                     | The J2EE container restriction does not apply to most applications.              |
| multithreading | `UseConcurrentHashMap`                | A `Map` declaration does not show concurrent access.                             |

A project that wants one of them back names it in its own ruleset (`tools.pmd.precedence`, above).
The reverse does not work: an `<exclude>` in the project's ruleset cannot turn off a rule nitpicker
runs; keep code a rule flags with a path exception or an entry under `exceptions` in
`nitpicker.config.json`.

**The project's SpotBugs settings.** SpotBugs has no config file of its own: a project sets it up in
its build, with the `com.github.spotbugs` Gradle plugin (`spotbugs { excludeFilter = file(...);
effort = ...; reportLevel = ... }`) or `spotbugs-maven-plugin` (`<excludeFilterFile>`, `<effort>`,
`<threshold>`). With `tools.spotbugs.precedence` listing `"project"`, nitpicker reads those
declarations from the head checkout's build files (`adapters/tool-config/declared/`, see
[Settings the build declares](../usage.md#settings-the-build-declares-java-and-kotlin-presets)) and
runs its own pinned SpotBugs with them, on Gradle and Maven alike and on the Kotlin preset's Java
classes: every exclude filter is passed as `-exclude`, and a higher effort or a lower threshold
replaces `-effort:default` and the default threshold (`-low` with the low-priority filter, which
reports what `-medium` reports plus the chosen priority-3 patterns) unless `"nitpicker"` comes
first. The exclude filter is the project's list of reviewed suppressions, so it applies as the project's Checkstyle
`SuppressionFilter` files do. Settings that would drop findings
of the detectors nitpicker runs are never applied: a lower effort, a higher threshold, an include
filter, `onlyAnalyze`, `visitors`, `omitVisitors` and a baseline file; the run names the ones it left
out. Everything SpotBugs reports stays enforceable, the lower-confidence findings a `low` threshold
adds included.

**The project's Error Prone flags.** A project sets Error Prone up in its build too: the
`net.ltgt.errorprone` Gradle plugin (`options.errorprone { disable(...); option(...) }`, its
`nullaway { }` extension, `errorproneArgs`) or the `-Xplugin:ErrorProne ...` argument of
`maven-compiler-plugin`. With `tools.errorprone.precedence` listing `"project"`, nitpicker reads those
flags from the head checkout and appends them to the plugin argument its runner builds from
`checks.json`, after nitpicker's own flags, on Gradle and Maven alike and for the Kotlin preset's Java
sources (Error Prone takes the last flag for a check or an option, which the e2e test checks). The
flags are normalized first: a check the project turns on runs as a warning like every other check,
under every ordering when nitpicker leaves the check at Error Prone's default, and only with the
project first when `checks.json` turns it off; a check nitpicker already runs is left alone. A
project never turns a check off, sets NullAway's severity (nitpicker runs it on main code and turns it
off in tests), replaces the packages nitpicker measures, or narrows NullAway; NullAway's annotation
lists are joined with nitpicker's, NullAway options that only add findings apply, and `excludedPaths`
(several declarations become one alternation) applies like the SpotBugs exclude filter when it leaves
the `src/main` sources checked. The run names every flag
it left out. Findings of the checks the project adds go through the same messages, exemptions and
`exceptions` as nitpicker's.

**The project's PIT settings.** With `tools.pit.precedence` listing `"project"`, nitpicker reads the
`pitest { }` block of the `info.solidsoft.pitest` Gradle plugin or the configuration of `pitest-maven`
from the head checkout and passes the settings to its own PIT run (`nitpickerPit<Task>` on Gradle,
`runPit` on Maven, and the Kotlin preset's PIT run, whose Kotlin mutants stay descriptive). Excluded
classes, methods and test classes, the calls to avoid (after PIT's own logging classes) and the JVM
arguments are added under every ordering that lists `"project"`, like the SpotBugs exclude filter. A
timeout longer than PIT's default applies under every ordering, a shorter one never (a timed-out
mutant counts as killed). The project's mutators are added to the mutators nitpicker names itself (its `--mutators` list is
always passed), and its `threads` replace nitpicker's 2, only with the project first. The targets, the test classes, `features`, groups,
reports, thresholds and history stay nitpicker's; the run names what it left out.

**PMD rules tuned by nitpicker.** These rules of the rule set differ from PMD's default: some allow a
narrower form, and their messages name it; others skip code PMD reports where there is nothing to change.
Each is a known difference from PMD, kept on purpose ([#3900](https://github.com/jhonDoe15/nitpicker/issues/3900)):

| Rule                                  | What passes                                                                                                                                                                                                                                                                                                          |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `AvoidLiteralsInIfCondition`          | `-1`, `0`, `1` and `2` in any spelling (`0L`, `1L`, `0.0`), and any string or char literal (`"abc".equals(s)`); any other number in a condition is a named constant.                                                                                                                                                 |
| `AvoidDuplicateLiterals`              | Test source sets: the rule runs from `pmd-main-ruleset.xml` on main sources only. In a test the repeated value is the fixture the assertion checks; the repeated-literal checks of the other presets skip tests too.                                                                                                 |
| `TestClassWithoutTestCases`           | A support class in test sources: a `@Configuration` or `@TestConfiguration` class and, on the engine, a class another class of the sources extends or one carrying a configuration meta-annotation (`nitpicker:supportClass()`). PMD already skips abstract classes.                                                 |
| `RedundantFieldInitializer`           | A field under Lombok's `@Builder.Default`: without the initializer the builder has no default.                                                                                                                                                                                                                       |
| `DoNotCallGarbageCollectionExplicitly` | Test source sets: the rule runs from `pmd-main-ruleset.xml` on main sources only. A test calls the collector before it measures heap use.                                                                                                                                                                            |
| `AbstractClassWithoutAbstractMethod`  | Test source sets: the rule runs from `pmd-main-ruleset.xml` on main sources only. In a test base, `abstract` keeps the runner from running the base on its own.                                                                                                                                                      |
| `AvoidFieldNameMatchingMethodName`    | `static final` constants, and a method named exactly like its field with at most one parameter: an accessor (`name()`), a fluent setter or builder step (`name(String)`).                                                                                                                                            |
| `AssignmentInOperand`                 | An assignment in a `while` condition (`while ((line = reader.readLine()) != null)`).                                                                                                                                                                                                                                 |
| `GuardLogStatement`                   | `trace` and `debug` (and JUL `fine` levels) with placeholders whose values are variables, fields, literals or a no-argument call on one (`order.id()`), also inside the `Object[]` of JUL `log(Level, String, Object[])`; a guard only when an argument is computed.                                                 |
| `UnusedFormalParameter`               | Every method and constructor, tests too. Passing: overrides, `main`, annotated methods or parameters, `unused*`/`ignored*` names, and an overridable hook (not private, static or final, in a class that is not final) whose body is empty, only throws, or only returns a literal (`-1` too) or a constant.         |
| `LogStringConcatenation` (new)        | `info`, `warn` and `error` with placeholders, for SLF4J, Log4j 2, commons-logging, JUL and `System.Logger`.                                                                                                                                                                                                          |
| `GeneratedOnHandWrittenCode` (new)    | No annotation whose name contains `Generated` on a class, method or constructor (JaCoCo skips them all, PIT skips `@Generated`); put JPA `@GeneratedValue` on the field.                                                                                                                                             |
| `MutationIgnoreMarker` (new)          | No `@DoNotMutate` or `@CoverageIgnore`: PIT does not mutate what they mark.                                                                                                                                                                                                                                          |
| `DontCallThreadRun`                   | `super.run()` inside a `Thread` subclass's `run()`; any other `run()` call on a `Thread` is `start()`.                                                                                                                                                                                                               |
| `NonThreadSafeSingleton`              | A lazy block that is one assignment of a `String`, boxed or enum field from a literal, an enum constant, an unshadowed `static final` `String`/boxed/enum field, `System.getProperty`/`getenv`, `getProperty`/`getRequiredProperty` of a `Properties` or Spring `PropertyResolver` variable or field, or `valueOf`/`getInteger`/`getLong`/`getBoolean`/`parse*` of those: a race computes an equal value twice.            |
| `AvoidFileStream`                     | A stream, reader or writer over a `FileDescriptor` (`new FileInputStream(FileDescriptor.in)`), which `Files` has no form for.                                                                                                                                                                                        |
| `CloseResource`                       | A local the method does not own, on evidence at a fixed position in the code, and only when the local is never reassigned and nothing else in its block (a nested class or a lambda) declares the same name. Owned elsewhere: a Mockito mock (`Mockito.mock`, or `mock` under a single-static import of `org.mockito.Mockito.mock` when the file declares no method named `mock` and no enclosing class has `extends` or `implements`; `spy` wraps a real object and stays reported), also returned by a helper that is private, static or final, the only method of that name in a top-level class with no `extends` or `implements`, and returns `mock(...)` or its single local of that name initialised by one; a `get` or `peek` on a `ThreadLocal`, map, list, queue or atomic reference held in a field or parameter that the method never reassigns and otherwise only reads (`get`, `peek`, `contains*`, `size`, `isEmpty`); a reflective `Field.get`; a field read; Log4j's `LogManager.getContext`, Hibernate's `Session.getSessionFactory()` or JPA's `EntityManager.getEntityManagerFactory()`; a chain on a parameter where every call returns its receiver (Gson `JsonWriter`, or a method of the receiver's own class in the file, a class with no `extends` that implements only `Closeable` or `AutoCloseable`, that cannot be overridden and only returns `this`). Holding nothing of its own: a JDK wrapper whose only resource is its delegate and whose constructor cannot throw (one-argument `BufferedReader`, `BufferedInputStream`, `InputStreamReader`, `DataInputStream`, `PushbackInputStream`, `PushbackReader`, `LineNumberReader`, `Scanner`, or `InputStreamReader` with a `Charset`) over a resource of the method's own enclosing `try`, or over another such wrapper of a stream the caller passed in. Handed off by the statement right after a single-declarator declaration: put in a map, added to a list or deque, pushed onto a deque or set on a `ThreadLocal`, atomic reference or list held in a field or parameter that the method never reassigns and otherwise only reads, or wrapped by one of those JDK wrappers assigned to a field. Closed by the first statement of the `finally` of the `try` right after that declaration (or after `null` declarations, with the local assigned once directly in the try's block): the class's helper, as above, called unqualified, on `this` or on the class's own name, whose first action on it is `close()` inside an optional null check, or a metric timer's `observeDuration()`. Everything else stays reported, including another class's `close*`/`release*`/`dispose*` helper (no body to check), a project's own factory getter, `ZipInputStream` (its `Inflater` is freed only by its own `close()`), `GZIPInputStream` and charset-name wrappers (their constructors can throw), constructors that only read the stream, output-side wrappers (closing what they wrap neither flushes them nor writes a trailer), stores the method may undo, and closes after another statement or in a nested `try`.|
| `GenericPackageName`                  | A package declared by several files of one module is reported once, at the file whose path sorts first, with the other files named in the message (PMD reports every file).                                                                                                                                          |
| `AvoidArrayLoops`                     | A copy loop that subtracts the loop variable in an index (a reversed copy), which `System.arraycopy` cannot do.                                                                                                                                                                                                      |
| `UseArraysAsList`                     | A loop that filters, steps by more than one or does more than add each element; the loop that only adds is `Collections.addAll(target, array)`.                                                                                                                                                                      |
| `SimplifiedTernary`                   | A ternary whose other branch is not a boolean (`Object o = c ? true : name`), which has no `\|\|` or `&&` form.                                                                                                                                                                                                      |
| `LogicInversion`                      | `!(a < b)` on a `float` or `double`, which differs from `a >= b` when a value is NaN; `!(a == b)` is `a != b` for every type.                                                                                                                                                                                        |
| `ConfusingTernary`                    | Reported only for a negated condition (`if (!c) A else B` is `if (c) B else A`); `if (a != b)` with an else and else-if chains pass.                                                                                                                                                                                 |
| `NegatedOperands` (new)               | An `&&` or `\|\|` chain with at least one operand that is not negated (`!a && b`); `!a && !b` is `!(a \|\| b)`.                                                                                                                                                                                                      |
| `UnusedLocalVariable`                 | A try-with-resources variable kept only for its `close()` (`try (Context ctx = Security.as(system))`).                                                                                                                                                                                                               |
| `UnusedAssignment`                    | A field written, then a call, a `synchronized` block or a lambda, then written again, or written in a loop that makes a call: the call, a callback or another thread can read the first value. Locals and parameters are reported as in PMD.                                                                         |
| `UseStringBufferForStringAppends`     | Reported only for an append inside a loop or lambda to a string declared outside it; straight-line `s = s + x` and `s += x` pass.                                                                                                                                                                                    |
| `UseTryWithResources`                 | Reported only when the finally block closes a local declared before the `try`, or a parameter, unconditionally: as a statement of its own, after a null check of it, or in a `try` of its own. A field, or a resource closed only when owned (`if (a != shared) a.close()`), passes.                                 |
| `LooseCoupling`                       | Reported only for the JDK collections of `java.util` and `java.util.concurrent` (`HashMap`, `ArrayList`, `ConcurrentHashMap`, `EnumSet`); a library or project class that is a `Map` or `Collection` (`RenderingHints`, a JSON object, a generated list), or a type the run cannot resolve, passes.                  |
| `UseProperClassLoader`                | Reported only in a file that imports a servlet, EJB, CDI or JAX-RS type (`javax`/`jakarta`), and never as an operand of `==` or `!=`.                                                                                                                                                                                |
| `ReturnEmptyCollectionRatherThanNull` | A method whose result is marked `@Nullable`, `@CheckForNull` or `@NullableDecl`, where `null` is a meaningful answer.                                                                                                                                                                                                |
| `AvoidUsingOctalValues`               | A file permission mode: three octal digits that are each `0`, `4`, `5`, `6` or `7`, after an optional special-bits digit (`0644`, `0755`, `0600`, `01777`); `010`, `0100` and `0123` stay reported.                                                                                                                  |
| `ConstructorCallsOverridableMethod`   | A call to the class's own abstract `@Inject` method or abstract getter of a Gradle `Provider`, `FileCollection` or container with the same number of arguments, and in a Gradle `Task` a no-argument `get*` call the file does not declare (`getProject()`): Gradle implements them and subclasses the class.        |
| `UnitTestShouldUseTestAnnotation`     | A method named `test*` that has parameters, a return value or another annotation (`@Bean`, `@GET`, a custom test annotation such as `@ClusterTest`); modifier-like annotations (`@Override`, `@Deprecated`, `@SuppressWarnings`, `@Timeout`, `@DisplayName`, `@Tag`, `@Order`, `@Disabled`, `@Ignore`) do not count. |
| `TestClassWithoutTestCases`           | A nested or local class unless it has `@Nested` (a stub, handler or resource), and a class with a method carrying an annotation named `TestTemplate`, `TestFactory` or ending in `Test` or `Tests` but not starting with `Before` or `After` (a custom test annotation).                                             |
| `CheckResultSet`                     | A navigation result passed directly to a boolean or equality assertion, a Hamcrest matcher assertion or an AssertJ boolean or equality check.                                                                                                                                                                         |
| `UnitTestShouldIncludeAssert`         | A Java `assert`, an assertion in a same-class helper matched by name and argument count (up to three calls deep), a nonconstant Awaitility `until` condition, an `untilAsserted` callback that throws, calls an assertion (`assert*`, `verify*`, `check*`, `fail*`, `expect*`, `then`) or calls a method of its class, and a Spring mock server `expect` with a request matcher other than `anything()`. |
| `DetachedTestCase`                    | A `test*` method of a JUnit 3 class (`extends TestCase`), which runs by its name, and a public method that another method of the class calls without arguments (a helper).                                                                                                                                           |
| `AvoidUsingHardCodedIP`               | Every address in test sources (input data for a parser, a fake peer), and the loopback addresses (`127.0.0.1`, `::1`) in main sources.                                                                                                                                                                               |
| `AvoidCatchingGenericException`       | A catch-all that logs the caught exception in a `@Scheduled` or message-listener method (`@KafkaListener`, `@RabbitListener`, `@JmsListener`, `@SqsListener`, an `@EventListener`), where an escaping exception would end the run or make the broker redeliver.                                                      |
| `AvoidCatchingThrowable`              | A `catch (Throwable)` in a health probe (`HealthIndicator.health`, `doHealthCheck`) that returns the throwable in its status or hands it to the status builder (`down(t)`, `withException(t)`): a probe reports every failure as down.                                                                               |

**Shared-state findings on startup-only state.** SpotBugs' `ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD`
and PMD's `AtomicGetThenSet` are not reported on a line that runs only inside a start hook, and
`MutableStaticCollection` is not reported on a private static collection that is filled at startup
(`adapters/reporting/startup-state/`). This needs every caller in view, so it applies only to a run
known to hold the whole build: a Maven run that checks every module of the reactor (none failed,
none left out by a project folder inside the reactor or by the affected-module scope), or a Gradle
build of one project whose settings include no other project or build and that no settings script
above the folder makes part of a larger build. Any other run, every Gradle
multi-project build included, keeps every finding.

A start hook is a Play 1 plugin's `onApplicationStart` or `afterApplicationStart` method, with no parameters, in a
class that directly extends `play.PlayPlugin` and implements nothing, or a `@PostConstruct` method with no other
annotation in a class that extends and
implements nothing and whose only annotations are Spring stereotypes (`@Component`, `@Service`,
`@Repository`, `@Controller`, `@Configuration`, `@RestController`, `@ControllerAdvice`,
`@RestControllerAdvice`, `@SpringBootApplication`) plus `@SuppressWarnings` or `@Deprecated`. No
main source of any module, Kotlin and other languages included, may call the method by name or by
method reference, construct or extend the class, or name it by a class literal outside the class
itself (a bean factory can build a new instance from `Name.class`), and the class never uses `this`
as a value. A source that is not Java counts if it mentions the method or the class at all. A hook
whose body holds a lambda, a method reference, an anonymous or local class, a new `Thread` or
`Timer`, or a `.start(`, `.parallel(`, `submit(`, `execute(`, `schedule…(`, `runAsync(`,
`supplyAsync(`, `invoke(`, `invokeAll(`, `invokeAny(`, `fork(` or `parallelStream(` call is not a
start hook. That guard is best effort: a thread started inside a method the hook calls is not seen.
A plugin hook follows the same rules about callers and hand-offs. Spring Boot runners, `afterPropertiesSet`, CDI and
EJB beans, Play jobs and any other overriding method are not start hooks. A static initializer counts only for the fields of its own
class. Code in a lambda, an anonymous or local class, a constructor, and any other method may run
again on a request thread, so it stays reported.

A collection is filled at startup only when all of these hold. It is declared alone, as the only
variable of its declaration; when another field starts on the reported line, the finding's column
must say which one, and without a column the finding stays. Its initializer is literally `new` of
a JDK `ArrayDeque`, `ArrayList`, `EnumMap`, `HashMap`, `HashSet`, `LinkedHashMap`, `LinkedHashSet`,
`LinkedList`, `TreeMap` or `TreeSet` with no argument or one (a capacity or a collection to copy); a
helper, a factory, a subclass, a `WeakHashMap` or a three-argument `LinkedHashMap` keeps the report.
The field has no annotation but `@SuppressWarnings` or `@Deprecated`, and its class and enclosing
classes carry no Lombok annotation. Startup code changes it. Outside startup code it is only called:
calls that return a primitive (`size`, `isEmpty`, `contains…` and the like) always pass, and calls
that hand out elements (`get`, `getOrDefault`, `forEach`, `stream`, `first`, `toArray`, a for-each
loop and the like) pass only when every declared type argument is a `String`, a boxed primitive or
an enum declared in the same file that holds no state (no field and no constant body). A raw type
or a wildcard keeps the report, as does passing, returning or assigning the field, or any view
(`keySet`, `values`, `entrySet`, `iterator`, `subList` and the like), since a view writes through to
the collection.
