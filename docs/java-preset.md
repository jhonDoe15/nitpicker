# Java preset

The Java preset checks a Gradle or Maven project, with or without Spring, and fails a change only for
the problems it adds. It looks for code that compiles and reads well but is wrong or slow: a fallback
that sends its request even when the value is there, a remote call made while a database transaction is
open, a query run once per item of a loop. It also checks structure, duplication, tests, coverage and
the project's Java style.

It runs your build on the commit your branch started from and on your change, and compares the two
reports. [Maven builds](java-preset/maven-builds.md) says what differs from Gradle, and
[How it works](java-preset/how-it-works.md) has the details. The findings follow
[`spec/findings.schema.json`](../spec/findings.schema.json), and the comparison is the same for every
language ([`spec/conformance`](../spec/conformance/README.md) tests it).

In a comparison, PIT mutates the lines the change wrote and the classes its changed tests use, and
the base runs PIT only for the latter, in a multi-module Maven or Gradle build and a Kotlin build
alike, so PIT's time tracks the change; see
[Mutation in a comparison](java-preset/mutation-in-a-comparison.md).

Every rule the preset can report has an entry in the [rule reference](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md): PMD ([its own rules](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-pmd.md) and [the rules nitpicker adds](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-pmd-nitpicker.md)), [Checkstyle](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-checkstyle.md), SpotBugs ([A to L](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-spotbugs.md) and [M to Z](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-spotbugs-m-z.md)), Error Prone ([A to L](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-errorprone.md) and [M to Z](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-errorprone-m-z.md)) and [nitpicker's own rules](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/java-nitpicker.md), with the allowed form and the `exceptions` entry of each. `nitpicker explain <tool/rule>` prints an entry.

The JDK, Gradle or Maven a CI job needs, and recipes for GitHub Actions, GitLab CI and Jenkins, are in
[nitpicker in CI](ci.md#toolchains-by-preset).

## Failing tests

A project whose test suite fails still gets every analyzer that does not need the tests to pass, on
Gradle and on Maven, and on the head as on the base, as the TypeScript preset does:

- **What is skipped.** Coverage, CRAP and mutation testing. The failing modules are built again
  without their test tasks, JaCoCo and PIT (Gradle, `-Pnitpicker.testsFailed=<modules>`), or their
  failures are listed and JaCoCo and PIT are left out (Maven, which ignores test failures).
- **What stays.** PMD, SpotBugs, Error Prone, Checkstyle, the formatter, the structure metrics,
  CPD, ArchUnit and the guards report as usual, and the comparison keeps their findings.
- **The failure.** One `tests-failed` tool error per failing module names the failing tests
  (`<n> tests fail in <module>; coverage, CRAP and mutation were skipped. Fix the tests and rerun:`
  followed by `Class.method: first line of the failure`). On the head it fails the run with exit 1;
  on a failing base it is a note, as described in [Usage](usage.md). The rule and the messages are
  those of the TypeScript preset.
- **Other build failures** (the code does not compile, a tool crashes) are still the
  `gradle-failure` or `maven-failure` tool error of the snapshot.

## JDK versions

The preset runs on projects of JDK 17 and newer, with Gradle or Maven on any JDK from 17 up. Some
tools need a JDK of their own, chosen apart from the one the project compiles with:

- **Error Prone, google-java-format, Checkstyle 13** need JDK 21 or newer. Each runs on the JVM
  that runs the build when it fits, otherwise on a JDK 21 or newer that Gradle's toolchain service
  finds or downloads (Gradle), or that nitpicker finds in `JAVA_HOME`, the `JAVA_HOME_<N>_X64`
  variables, `~/.m2/toolchains.xml`, SDKMAN, `/usr/lib/jvm` and `/Library/Java/JavaVirtualMachines`
  (Maven). The project keeps compiling for its own release.
- **The structure metrics** parse the sources with the javac of the JVM they run on, so that JVM
  must be at least the project's source level.
- **detekt** 1.23.8 cannot start on JDK 25 (its embedded Kotlin rejects the version). It runs on
  JDK 17 to 21: on the JVM running the build when that is 21 or older, otherwise on the
  newest JDK from 17 to 21 that Gradle's toolchain service finds, or that nitpicker finds
  installed (Maven). `--jdk-home` stays the
  project's JDK, so the project is still resolved against its own JDK API. ktlint and ktfmt run on
  any JDK from 17 up.
- **When no JDK fits,** that one tool is skipped and the run goes on: the build leaves
  `errorprone-skipped.txt`, `format-skipped.txt`, `checkstyle-skipped.txt`, `structure-skipped.txt`
  or `detekt-skipped.txt` with the reason in the report directory, and a `tool-skipped` tool error
  (`languages/java/adapters/reporting/skips/skipped-tools.mts`) names the tool, the module and what
  to install. Without the structure metrics CRAP is skipped too. Every other analyzer still
  reports, and the comparison leaves out the findings of the skipped tool on both snapshots, so a
  JDK missing on one side does not make its findings new.

## Contents

Each topic has its own page, so two changes to different topics never edit the same file.

- [How it works](java-preset/how-it-works.md)
- [Maven builds](java-preset/maven-builds.md)
- [Multi-module builds: affected modules and a project in a module](java-preset/multi-module-scope.md)
- [Slices](java-preset/slices.md)
- [Slice 4: ArchUnit](java-preset/slice-4-archunit.md)
- [Slice 7: mutation with PIT](java-preset/slice-7-mutation-with-pit.md)
- [Mutation in a comparison](java-preset/mutation-in-a-comparison.md)
- [Test frameworks](java-preset/test-frameworks.md)
- [Slice 2: CLI and reporter integration](java-preset/slice-2-cli-and-reporter-integration.md)
- [Slice 1: tools, reports and identities](java-preset/slice-1-tools-reports-and-identities.md)
- [Slice 3: Checkstyle](java-preset/slice-3-checkstyle.md)
- [Slice 5: CRAP](java-preset/slice-5-crap.md)
- [Slice 6: duplicates](java-preset/slice-6-duplicates.md)
- [Slice 8: gate on changed coverage](java-preset/slice-8-gate-on-changed-coverage.md)
- [Design rules](java-preset/design-rules.md)
- [Slow tests](java-preset/slow-tests.md)
- [Tests that never run](java-preset/tests-that-never-run.md)
- [Tests that copy a constant](java-preset/tests-that-copy-a-constant.md)
- [Copy-pasted tests](java-preset/copy-pasted-tests.md)
- [Spring test contexts](java-preset/spring-test-contexts.md)
- [Sums that overflow a maximum value](java-preset/sums-that-overflow-a-maximum-value.md)
- [Patterns translated without escaping](java-preset/patterns-translated-without-escaping.md)
- [Replacement strings that expand](java-preset/replacement-strings-that-expand.md)
- [HTML built from unescaped values](java-preset/html-built-from-unescaped-values.md)
- [Response bodies parsed before the status is checked](java-preset/response-bodies-parsed-before-the-status-is-checked.md)
- [NaN-only checks on parsed numbers](java-preset/nan-only-checks-on-parsed-numbers.md)
- [Counts computed by subtraction](java-preset/counts-computed-by-subtraction.md)
- [Index checks that let the length through](java-preset/index-checks-that-let-the-length-through.md)
- [Backoff delays that overflow](java-preset/backoff-delays-that-overflow.md)
- [Elapsed time measured with the wall clock](java-preset/elapsed-time-measured-with-the-wall-clock.md)
- [Paths and hosts matched by text](java-preset/paths-and-hosts-matched-by-text.md)
- [Suffixes and prefixes removed by replace](java-preset/suffixes-and-prefixes-removed-by-replace.md)
- [Case-normalized keys in collections that are not](java-preset/case-normalized-keys-in-collections-that-are-not.md)
- [Preconditions whose message names another value](java-preset/preconditions-whose-message-names-another-value.md)
- [Query text that is malformed once joined](java-preset/query-text-that-is-malformed-once-joined.md)
- [Object-store and search listings read once](java-preset/object-store-and-search-listings-read-once.md)
- [Null branches that fall through](java-preset/null-branches-that-fall-through.md)
- [Results of methods that can return null](java-preset/results-of-methods-that-can-return-null.md)
- [Self-recursion](java-preset/self-recursion.md)
- [Delays that tests cannot override](java-preset/delays-that-tests-cannot-override.md)
- [Mutating methods in domain code](java-preset/mutating-methods-in-domain-code.md)
- [Wrappers that skip a default method](java-preset/wrappers-that-skip-a-default-method.md)
- [Inherited fields hidden by a local name](java-preset/inherited-fields-hidden-by-a-local-name.md)
- [Console output of tests](java-preset/console-output-of-tests.md)
- [Round-trip tests](java-preset/round-trip-tests.md)
- [Error Prone and NullAway](java-preset/error-prone-and-nullaway.md)
- [Structure limits (SH5)](java-preset/structure-limits-sh5.md)
- [Class and package size limits](java-preset/class-and-package-size-limits.md)
- [Style](java-preset/style.md)
- [Coupling and stability (ticket SH6)](java-preset/coupling-and-stability-ticket-sh6.md)
- [Feature packages](java-preset/feature-packages.md)
- [Domain boundaries](java-preset/domain-boundaries.md)
- [Guards](java-preset/guards.md)
- [Generated sources](java-preset/generated-sources.md)
- [Spring rules](java-preset/spring-rules.md)
- [Security checks (find-sec-bugs)](java-preset/security-checks.md)
- [Spring architecture rules](java-preset/spring-architecture-rules.md)
- [Spring configuration files](java-preset/spring-configuration-files.md)
- [Review rules](java-preset/review-rules.md)
- [Effects rules](java-preset/effects-rules.md)
- [Doc comments](java-preset/doc-comments.md)
- [Reuse rules](java-preset/reuse-rules.md)
- [Rule messages](java-preset/rule-messages.md)
- [Slice 1: what is deliberately not included](java-preset/slice-1-what-is-deliberately-not-included.md)
- [Tools evaluated and not integrated](java-preset/tools-evaluated-and-not-integrated.md)
- [Tests](java-preset/tests.md)
- [Troubleshooting](java-preset/troubleshooting.md)
