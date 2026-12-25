# Coupling and stability (ticket SH6)

Part of the [Java preset guide](../java-preset.md).

- **What runs.** The init script's `nitpickerJdeps` task (a dependency of `nitpickerJava`) asks the
  engine's `java-class-edges`, which prints the same edges as JDK 21's `jdeps -verbose:class -filter:none`
  from the class files, and runs jdeps itself only when the engine is off, missing, hands a class file
  or folder back (exit status 3) or fails, once over the main and test class directories and
  splits the edges by the side that declares the source class: `jdeps.txt` in the report directory
  (main classes), `jdeps-classes.txt` (the main classes, one binary name per line) and
  `jdeps-test.txt` (test classes), which only the [test-only class check](review-rules.md) reads. A
  test source set is one a `Test` task runs or one whose name has the word `it` or a word
  starting with `test` (`integrationTest`, `testFixtures`, not `latest`) and that is not generated (Spring Boot's `aotTest`, see Spring AOT); the task
  compiles only those, so a `jmh` or `benchmark` source set is neither compiled for it nor counted
  as a test. Maven does the same (engine first, one jdeps call as the fallback) over
  `target/classes` and `target/test-classes` (`builds/jdeps-reports.mts`). Neither build holds
  the jdeps output in memory: Gradle splits it line by line as jdeps writes it, Maven writes it to
  a file in the report directory and splits that in 1 MB chunks, so a module of any size works.
  jdeps comes with the JDK that runs Gradle; nothing is downloaded and no version is pinned. The
  `nitpickerJdeps` task lives in `languages/java/gradle/nitpicker.init.gradle`.
- **Conversion.** `languages/java/adapters/metrics/java-coupling.mts` parses the class graph, folds nested classes
  into their top-level class, keeps only edges between two main classes, computes the metrics and
  hands the neutral report to `evaluateCoupling` in `shared/rules/coupling/coupling.mts`. The findings are
  the TypeScript ones: report-only `coupling`, `module-coupling`, `package-coupling` and
  `stability-direction-metric` metrics, and the enforceable `stability-direction` finding
  (`<package> depends on less stable package <package>`), under the tool name `coupling`. The
  policy (`shared/policy.mts`) marks `stability-direction` as enforced for Java.
- **Groovy and Scala classes.** `other-language-classes.txt` in the report directory, written with
  `permits.txt`, names the source file of each class that Groovy or Scala compiled (the `SourceFile`
  attribute). `languages/java/adapters/metrics/other-languages/` looks for it in the module's
  `src/<source set>/groovy` and `src/<source set>/scala` folders and in its Java source roots, by package
  folder; a Scala file may leave out the leading packages. A class whose file is not found gets no
  finding of its own, but still counts in the metrics of the others.
- **Java classes in other folders.** A `.java` class is looked for by its package folder in the Java source
  roots and in the `groovy` and `scala` folders beside them (joint compilation), then by the package a file
  of that name declares. When nothing is found, a finding names the path it would have in the first root.
- **Same semantics as TypeScript, at Java granularity.** The TypeScript preset's module is a source
  file and its package the top-level directory under the source root; here a module is a source
  file (a top-level class with its nested classes) and a package a Java package. Fan-in and fan-out
  count distinct files, a package's fan-in and fan-out count distinct files outside the package,
  instability is `fanOut / (fanIn + fanOut)`, and a package pair whose source is more stable than
  its target is reported once.
- **Feature packages.** A feature folder (`**/features/<name>`, the `layout.featureRoots`
  default) is one unit, as in every preset (see [Stability direction](../usage.md#stability-direction)):
  the classes directly in the feature package are its public face, an edge between them and the
  feature's sub-packages does not count in either direction, an edge between two sub-packages of
  one feature is checked per package, and an edge to or from another feature or package is
  measured between whole units and reported on the feature package (`shop.features.loans`, keyed
  by package so a feature split over `src/main/java` and `src/main/kotlin` stays one unit), which
  its `exceptions` entry names. A top-package exception written before features were measured as
  one unit keeps matching, since it names the same package. The runner passes the
  configured `layout` to `readCouplingFindings` through the project-wide step.
- **Differences.** (1) Outside feature folders Java packages are flat: `a.b` and `a.b.c` are
  different packages; TypeScript groups by the top-level directory. The default package is `(root)`. (2) jdeps cannot tell type-only from
  runtime references, so the `runtime*` module metrics and the `runtimeDependencies` and
  `typeOnlyDependencies` summaries are not reported. (3) A second top-level class in a file named
  after another class is attributed to `<package>/<Class>.java`, which may not exist; only the
  metric path is affected. (4) Reflection and other references that are not in the bytecode are
  invisible to jdeps. (5) Test classes and library classes are not part of the graph. (6) The `path` of a `stability-direction` finding is the package name (`stable`), not a file, so its `exceptions` entry names the package: `"paths": ["stable"]`; a glob over source directories never matches it.
- **Baselining.** Identities are `package-edge:<source>-><target>`, `package:<name>:<metric>` and
  `module:<metric>` with the file path, never a line, so an existing violation stays baselined and
  only a new package edge, or a new instability inversion, fails.
- **Tests.** `languages/java/adapters/metrics/java-coupling.test.mts` (parsing, metrics, stability edges, the
  neutral report through the shared rule), `java-stability.test.mts` (feature packages in Java and
  Kotlin), `java-reports.test.mts` (glue), two gated e2e cases (a package depending on a less stable
  package fails; the same violation on the base stays baselined), and
  `java-preset-stability.e2e.test.mts` (a new feature that reuses three others passes on Gradle and
  Maven, and fails per package without feature folders).
