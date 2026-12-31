# Slice 3: Checkstyle

Part of the [Java preset guide](../java-preset.md).

- **Gradle side.** The init script applies the Gradle `checkstyle` plugin (version pinned in the
  map, `checkstyle: 13.5.0`) and makes `nitpickerJava` depend on the Checkstyle task of the
  main source set and of every test source set (see [Coupling and stability](coupling-and-stability-ticket-sh6.md)
  for which source sets are tests; a `jmh` or `benchmark` set is not checked). `ignoreFailures` is on and the XML reports are written to `checkstyle.xml` (main
  sources) and `checkstyle-<source set>.xml` (`checkstyle-test.xml`, `checkstyle-integration.xml`,
  ...) in the report directory; the HTML report is off. Checkstyle 13 needs JDK 21 or newer, so
  `languages/java/gradle/tasks/tool-jdk.gradle` runs the tasks on a toolchain of the higher of 21
  and the JDK Gradle runs on (the project's own toolchain may be older); Gradle finds or provisions
  it like any toolchain. Checkstyle 13.5 is the first release that parses every Java 25 form
  (module imports, statements before `super(...)`); 10.x stops on them with a parse error.
  Each Checkstyle task has an engine step, `nitpicker<Task>Engine` (`nitpickerCheckstyleMainEngine`,
  ...), that writes the task's guards config and runs nitpicker's engine on the modules it has, on a
  Gradle worker, so the project's other tool tasks run meanwhile; the Checkstyle task then runs only
  the files the engine left. A build's own `dependsOn`, `mustRunAfter` and `shouldRunAfter` on the
  Checkstyle task apply to the engine step too, `-x checkstyleMain` leaves both out, and turning the
  Checkstyle task off (`enabled = false`) skips both. When the engine step did not run (its own
  `onlyIf`, or it was up to date), the Checkstyle task does that work itself before it starts, as it
  did before the split. The engine step never fails itself: the Checkstyle task fails with its
  error, so failure reports name the Checkstyle task as before. An `onlyIf` on the Checkstyle task
  alone, or a Checkstyle task skipped for want of a JDK 21 launcher, does not stop the engine step,
  which still runs and writes `checkstyle-guards/<task>/` in the report directory; to skip the engine
  pass too, put the `onlyIf` on `nitpicker<Task>Engine` as well.
- **Configuration.** The preset uses `google_checks.xml` from the pinned
  Checkstyle jar, with the layout checks the formatter owns (see [Style](style.md)) and `MissingJavadocMethod` and
  `MissingJavadocType` suppressed (`languages/java/gradle/checkstyle-suppressions.xml`): Javadoc is
  allowed on public API but not required, the same rule as the TypeScript preset. Member and method
  names may be a single lowercase letter (`x`, `y`), as record components can. Both builds write
  the config with `languages/java/builds/checkstyle/checkstyle-config.mts`, which takes the bundled
  file of the pinned version and changes it the same way for Gradle and Maven: no inline
  suppression filters, no `TextBlockGoogleStyleFormatting` (the formatter owns text block layout),
  a `TODO` tag checked for its case only, and field names checked by `MemberName` and
  `StaticVariableName` under the id `GoogleNonConstantFieldName`, so an underscore between two digits
  (`gradle_8_14`) is still rejected and a one-letter name is allowed. Checkstyle 13 reports a check
  with an id as `Check#id`; the rule is the id (`checkstyle/OperatorWrapNL`). Javadoc that is
  there still has to be well formed. With this bundled config the tasks run on nitpicker's own
  `nitpickerCheckstyle` configuration, so a project that declares its own Checkstyle version in
  `checkstyle` (Spring PetClinic declares 12.3.1) still gets the pinned version and its config.
  A project config chosen by policy (`tools.checkstyle.precedence` lists `"project"`) is merged
  into this one module by module (`adapters/tool-config/checkstyle/checkstyle-layers.mjs`, run by
  the `nitpickerCheckstyleConfig` task for Gradle, which gets the project's file as
  `-Pnitpicker.checkstyle.projectConfig`, and by `writeCheckstyleSetup` for Maven): the project's property
  values win for the modules both configs name, the modules only one names stay, so nitpicker's
  checks are never dropped, and the merged file still runs on the pinned Checkstyle. The engine
  answers the modules the project leaves as nitpicker has them, the layout checks of
  `java.formatter: none`, and twelve modules that projects add often, such as `Regexp` and `JavadocType`, with the
  project's properties (`CheckstyleAdded` in [the engine notes](../internals/engine/java.md)). When a module that
  parses Javadoc or a class of the project's own is left to Checkstyle, the modules that parse Javadoc and `UnusedImports` stay with
  it, as each reports Javadoc it cannot parse. It applies the project's suppression
  files, and Checkstyle runs only the modules that are left. It runs the whole merged file when the
  engine is off or fails, or cannot apply a filter or setting of the project. Decision to review: google_checks is noisy on
  code that was never written for it, but the gate is differential, so existing violations stay
  baselined and only new ones fail.
- **Ingestion.** `ingestCheckstyle` (X6) unchanged, `tool` `checkstyle`, absolute file paths made
  project-relative. Severities `error` and `warning` are enforceable, `info` is descriptive. The
  rule is the check's short name (`checkstyle/Indentation`, not the class
  `com.puppycrawl.tools.checkstyle.checks.indentation.IndentationCheck`), or the `id` the config
  gives the module (`checkstyle/RightCurlySame`); see [Rule messages](rule-messages.md).

| Tool                      | Report         | Ingester           | Classification                                         | Identity                                                                                                                                                                                                                   |
| ------------------------- | -------------- | ------------------ | ------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Checkstyle (`checkstyle`) | Checkstyle XML | `ingestCheckstyle` | enforceable (`error`, `warning`); descriptive (`info`) | Hash of check class (rule), path and message text; repeats of the same message in a file get `#2`, `#3` in order. No line number; the path is part of the hash, so a renamed file shows its findings as resolved plus new. |

Messages that embed a measured value (for example "found 120" in a line-length violation) change
identity when the value changes: editing such a line counts as a resolved plus a new finding. A
count rule is the exception: it carries a ratchet keyed by the message without its count, so a
legacy finding whose count fell or stayed is held and one whose count grew fails with
`Lines grew from 160 to 161. Put the new code in a new function.` before the tool's message. Of the
shipped rules that covers Checkstyle `VariableDeclarationUsageDistance` and PMD
`AvoidDuplicateLiterals`; it also covers the Checkstyle size, metrics and depth checks
(`MethodLength`, `ParameterNumber`, `ExecutableStatementCount`, `CyclomaticComplexity`,
`NPathComplexity`, `JavaNCSS`, `NestedIfDepth` and the rest), `ReturnCount`, `ThrowsCount` and
`MultipleStringLiterals`, and PMD `CognitiveComplexity`, `CyclomaticComplexity`, `NPathComplexity`,
`NcssCount` and `CouplingBetweenObjects`, when the project's own config adds them. Renaming a
method keeps its count findings while its body is unchanged, and an overload added above an edited
legacy method does not take its base.

- **Wildcard imports follow the project.** Wildcard and explicit imports are both valid, so
  the `java.wildcardImports` convention (`explicit` or `wildcard`, default `explicit`) marks a file
  `wildcard` when it has any wildcard import except a static one in a test source set. The project counts
  as `explicit` only when at least 75% of the files with imports are. Below that it mixes both forms, and a
  mix is read as `wildcard`, so a few new files never turn every old wildcard into a finding (#5841). With
  `wildcard`, `checkstyle/AvoidStarImport` and `errorprone/WildcardImport` are
  dropped on Gradle and on Maven alike (the Kotlin preset's Java files too); PMD and google-java-format
  have no such rule. Static wildcards in test sources (`import static org.assertj.core.api.Assertions.*;`)
  are their own convention, `java.testStaticImports`, measured over the test source sets
  (`src/test`, `src/integrationTest`, ...) with the same 75%: with `wildcard`, only star findings on a
  `import static` line of a test file are dropped, and the ban stays everywhere else. Pin either in
  `conventions` (see [Configuration](../usage.md#configuration)).

## Known differences from Checkstyle

The maintainers decided in #3900 that a rule is hardened against false positives even where its result then
differs from the original tool's:

- **A Javadoc parse error is reported once.** Checkstyle reports a comment its Javadoc parser rejects once for
  every check that reads the parsed comment (up to ten rules at the same line). `ingestCheckstyle` turns these
  into one `JavadocParse` finding per file and line, carrying Checkstyle's own detail text. The advice on fixing
  it comes from the rule catalog.
- **Layout checks skip detached doc comments.** A doc comment that is not attached to a declaration is not
  checked by the Javadoc layout checks. This covers a license header before the `package` line, the earlier of two
  consecutive doc comments, and a comment at the end of a file. A `package-info.java` comment, and a comment
  separated from its declaration only by `//` lines, are still checked.
- **Fall-through relief comments in any case.** Checkstyle's FallThrough check excuses a fall-through only for a
  comment that matches its lowercase relief pattern. Nitpicker matches the pattern case-insensitively, so `// FALL THROUGH`
  and `// Fall through` also excuse it (#4241). A comment that names no fall-through still reports.
- **Fall-through relief comments that mean it.** Checkstyle accepts its relief pattern anywhere in the comment. Nitpicker
  takes `fall through`, `falls through`, `fallthru` or `fall-through` only as words of their own, so
  `// Waterfall through the pipe` still reports. So does a comment that denies it (`// NOT fall through`,
  `// must never fall through`, `// no fallthrough`) or that uses the idiom `fall through the cracks` (#4602).
- **An escaped backslash starts no escape sequence.** Checkstyle's IllegalTokenText looks for `\u0009`, `\011` and the
  like anywhere in a literal, so it also reports `"\\u0009"`, which is a backslash followed by the text `u0009`. The engine
  reports a match only when an even number of backslashes stands before it (#5812). Where
  Checkstyle itself still runs, nitpicker narrows its pattern the same way.
- **Columns of hand-written jOOQ tables.** `GoogleNonConstantFieldName` skips an UPPER_CASE instance `TableField`
  of a class that extends `TableImpl` or `CustomTable` in a file that names `org.jooq`, the form jOOQ's generator writes,
  in Checkstyle and on the engine (#4100). Static fields, other types, other classes (a table reached through a
  base class of the project's own included) and mixed-case names are still reported.
- **Serialized test fixtures are not named.** A type declared in a test source set (under `src/`, a set other than `main` whose
  name has the word `it` or a word starting with `test`, such as `test`, `integrationTest` or `testFixtures`) that a
  serializer call takes or returns (`writeValueAsString`, `readValue`, `convertValue`, `toJson` and similar, by the
  type, a `new` of it, a `.class` literal or a variable of it) is a fixture: its member names are the input the test
  checks. The naming checks skip the innermost such type around a finding, so a production type nested in a fixture
  still reports. The match is by name within one file: a serializer call in another file does not make a type a
  fixture, and a `CheckstyleUnparsed` file still gets the Checkstyle run's findings (#4180).
- **Identifier-shaped first words in SummaryJavadoc.** A summary whose first word looks like an identifier
  (`orderId`, `order_id`, or a dotted name such as `app.name` with at least two characters around the dot) is
  not reported by `SummaryJavadoc`, where Checkstyle would flag it. A hyphenated word (`non-null`) and an
  abbreviation (`e.g.`) are prose and are reported; a hyphenated name goes in `{@code ...}` (#4339).
- **Own-line braces in four-space code.** google_checks sets the `Indentation` check's `braceAdjustment` to 2 for
  its two-space layout. When an unformatted project is indented with four spaces, nitpicker scales the offsets to
  4 and sets `braceAdjustment` to 0, so a brace on its own line (`if (x)` then `{` below it) is expected at the
  level of its statement, not two columns further in. A brace at any other column is still reported.
- **Array initializers in four-space code.** google_checks sets `arrayInitIndent` to 2 beside a line-wrapping
  indentation of 4, so the elements of an array initializer (including an annotation array) are expected at
  one of those two offsets. When an unformatted project is indented with four spaces, nitpicker sets
  `arrayInitIndent` to 8, so elements at +4 (the block width) or +8 (the usual continuation indent) pass.
  Elements at any other offset (+2, +6, +12) are still reported.
- **Underscores in test method names.** google_checks lets a method annotated with a test annotation join
  lowerCamelCase parts with underscores, but only parts that start with a lowercase letter and a lowercase letter or
  digit (`parse_rejectsEmpty`). nitpicker keeps that rule for the first part and lets the later parts be any
  letters and digits (`testElection_CleanStart`, `canStart_1_1_Configs`) on a method annotated `@Test`,
  `@ParameterizedTest`, `@RepeatedTest`, `@TestFactory` or `@TestTemplate`, in Checkstyle and on the engine. Any
  other method, `@VisibleForTesting` ones included, keeps google_checks' rule. The first part of such a test
  method may also be a single letter (`aMissingFile_throws`).
- **`@Nested` test classes.** `TypeName` skips a member class annotated `@Nested` (JUnit's, or any annotation of
  that name), which a test names after the method its tests group (`class findByCustomer`), in Checkstyle and on
  the engine. A top-level class and any other class keep the rule.
- **Abbreviations that are words.** `AbbreviationAsWordInName` does not count the article `A` before a capitalised
  word (`takesATurn`, `retriesAFailedUpload`), skips constant-style names such as `ORDER_2_ID` that the field name
  rule already reports, and ignores the `MBean` and `MXBean` suffixes on interfaces, which JMX requires, while still
  checking the rest of the name. `userIDs`, `wifiAPs` and `HTTPProbeMBean` are still reported, in Checkstyle and on
  the engine.
- **Javadoc layout under Spring Java Format.** Spring Java Format puts `<p>` alone on its own line and block tags
  directly after the description, the opposite of what `JavadocParagraph` and
  `RequireEmptyLineBeforeBlockTagGroup` ask for. When the project's formatter is Spring Java Format
  (`javaStyle` `spring`), both checks are suppressed (`checkstyle-suppressions-spring.xml`), in Gradle, in Maven and
  on the engine. Projects with any other formatter, or none, keep them.
- **Lambdas as switch branches, on the engine.** In `case RED -> s -> ...` the case constant is not a lambda
  parameter, so `LambdaParameterName` does not report it (#4151). The engine still checks the lambda the branch holds
  (`case RED -> Bad -> ...` reports `Bad`), which Checkstyle does only for a parenthesised `(Bad)`.
- **Stray semicolons.** `OneStatementPerLine` does not report a line that holds only an empty declaration's `;`
  (`;` below `A, B;` or below a field), in Checkstyle and on the engine (#4183). A `;` that closes a statement
  from an earlier line, or follows a `}`, is still reported.
- **Bit layout numbers.** `MagicNumber` skips a shift count of whole bytes (8 to 56) and a hex mask of whole bytes
  (`0xFF`, `0x00FF0000`, and the varint bits `0x7F` and `0x80`) that is an operand of `&` or `|`, in Checkstyle
  and on the engine (#4158). Other shift counts and masks, compared or passed values and decimal numbers are still
  reported. Kotlin's detekt `MagicNumber` is unchanged.
- **Values read before the statements that change them.** `VariableDeclarationUsageDistance` skips a variable whose
  initializer reads a clock (`System.nanoTime`, `System.currentTimeMillis`, `Instant.now`), or calls a method on, or
  with, a variable or `this` field that a statement before the first use also calls or passes to a call or a
  constructor, in Checkstyle and on the engine (#4256). A call inside a lambda or a class body of the initializer
  does not run there and does not count. Moving such a declaration next to its use would change the
  value.
- **Layout checks on code split or joined in odd places.** With no formatter, a few `Indentation`, `UnusedImports`,
  `WhitespaceAround` and `WhitespaceAfter` findings differ on code such as `import java.util/* c */.List;`. These are
  not hardened on purpose; #7252 lists them.
