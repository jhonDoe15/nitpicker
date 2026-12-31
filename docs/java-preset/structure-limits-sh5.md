# Structure limits (SH5)

Part of the [Java preset guide](../java-preset.md).

- **Rules.** The shared structure rule (`shared/rules/structure.mts`) runs on Java too, so a method
  over 50 lines, 15 statements, control nesting 2, 3 parameters or cyclomatic complexity 15 fails with the same rule ids
  (`function-lines-limit`, `function-statements-limit`, `function-control-nesting-limit`,
  `function-parameters-limit`, `function-complexity-limit`) and the same messages (`{name} has {value} {metric}; limit is
  {limit}`, and for nesting `{name} nests control flow {value} deep (limit {limit})`) as TypeScript, followed by the `exceptions` entry that accepts the method (`If this is intended, add {...} to
  "exceptions" in nitpicker.config.json.`). `shared/policy.mts` marks the five rules as enforced for Java; the
  catalog in `spec/checks.md` is generated from it.
- **Long nested functions.** Only the outermost function over the line limit is reported: a lambda or other nested
  function inside it is not reported for its lines again. A long one inside a function within the limit still is. This
  holds for every preset that reports through the shared structure rule (all but the TypeScript and JavaScript
  `max-lines-per-function` lint).
- **Metric source (decision to review).** `languages/java/gradle/StructureMetrics.java`, with its package in
  `languages/java/gradle/structure/`, parses the main sources (parse only, no compilation) with the
  JDK's compiler tree API (`jdk.compiler`), run by the JVM that runs Gradle (task `nitpickerStructure`, report
  `structure.json` in the report directory). It needs no dependency and no pin beyond the JDK. A syntax error (for
  example syntax newer than the JVM that runs Gradle) is not skipped: the program prints `file:line` and
  the compiler message of up to five errors and exits with status 1, so the task fails and the run is a
  tool error instead of a report with missing or shortened methods. All four
  metrics come from this one source so they are consistent (the cyclomatic complexity of the CRAP check
  too); a second tool would make two counters disagree. PMD's metrics were rejected (not in the SARIF output, and
  its rules do not expose per-method statements). A small JavaParser step was the alternative; it would add a
  pinned artifact for nothing the JDK does not already provide.
- **Definitions** (the TypeScript analyzer's, so both languages gate the same way). Unit: each
  method and constructor, each static and instance initializer block with a statement
  (`Class.<clinit>`, `Class.<init>`), each field initializer that is a lambda (`Class.field`) or
  branches (`?:`, `&&`, `||`, a `switch` expression) and each lambda (`Class.method.<lambda>`; one
  assigned to a variable or field is named after it, one inside another unit is named after that unit,
  as in `Class.method.<lambda>.<lambda>`), as every arrow function and callback is in TypeScript. `lines`: last line - first line + 1, annotations and
  modifiers included, Javadoc not. `statements`: every statement in the body except blocks (`for`
  initializers and updates, `catch` parameters and `try` resources are not statements).
  `maxControlNesting`: deepest nesting of `if`, `for`, enhanced `for`, `while`, `do`, `switch`
  (statement or expression) and `catch`; an `else if` stays on the level of the `if` it continues,
  as in the Python and Kotlin presets. `parameters`:
  declared parameters (the parameters of the lambda). A method whose parameters all carry a framework
  binding annotation (Spring MVC, Spring GraphQL, DGS and JAX-RS annotations such as `@RequestParam`,
  `@Argument`, `@InputArgument` or `@QueryParam`) is not checked against the parameter limit, because the
  framework fixes its argument list. An annotation counts when it is written with its framework package
  or its simple name is imported from that package (by name or by a wildcard import); a same-named
  annotation of another package does not. A method with one unannotated parameter is still checked.
  Annotations that bind a declared method's arguments count too: `@Param` of Spring Data, MyBatis and Feign, and
  Retrofit's. A method without a body (abstract, or in an interface) is a unit with `declaration` set, checked for its
  parameters only: it has no statements, and CRAP and coverage leave it out. Its implementations carry `@Override` and are not checked, so the signature is reported once, where it
  is declared (#4712). Not checked: `native` methods, whose signature the library fixes, annotation elements, and a
  query that a repository interface (one extending a type named `...Repository`, `...Repo` or `...Dao`) spells in the
  method name (`findByNameAndAge`, `derivedQuery`), because Spring
  Data takes one argument per property.
  Anonymous, local and member class bodies,
  lambdas and initializer blocks are separate units and do not count towards the method that
  contains them: the statements, control nesting and complexity of a lambda are its own, as in
  TypeScript (`lines` is the physical span, so the lines of a nested unit still count towards the one
  around it). A lambda written as the argument of a list or stream call is the exception for nesting: it
  counts as one level of the method around it, as
  [the TypeScript preset describes](../typescript-strict-preset/how-it-is-enforced.md). A lambda with an expression body has 1 statement. A field initializer unit has 1 statement.
- **Source of the metrics.** Maven and Gradle runs both take them from the engine's `java-structure` when its
  binary is present, and fall back to `StructureMetrics.java` on a JVM only when the engine declines a module. With no
  binary, the engine off or failing, the reports stay empty and the run carries an engine notice.
- **Findings.** `languages/java/adapters/metrics/java-structure.mts` hands the metrics to `evaluateStructure` and keeps
  the enforceable limit findings only (tool `structure`); the per-method descriptive metrics of the
  TypeScript check are not emitted, since they would add four findings per method to every report.
  Name: `Outer.Inner.method` (constructors use the class name; anonymous classes `<anonymous>`;
  initializer blocks `Outer.<clinit>` and `Outer.<init>`, lambdas `Outer.method.<lambda>`),
  identity: name, occurrence among equal names in the file and a hash of the method text with
  indentation removed, no line number. A moved or re-indented method stays baselined; editing a
  method that already violates produces a new finding, as in TypeScript.
- **Cache invalidation.** `StructureMetrics.java` and its `structure/` package, `java-structure.mts`, `structure-report.mjs` and the shared structure
  rule files are in the Java analyzer's configuration hash.
- **Tests.** `java-structure.test.mts` (fast: limits, messages, identity stability);
  the gated e2e adds a branch with a method over the parameter limit (fails) and keeps a legacy
  oversize method baselined.
