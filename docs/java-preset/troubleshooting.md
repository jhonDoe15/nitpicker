# Troubleshooting

[Troubleshooting](../troubleshooting.md) has the cause and the fix for every failure that is not a
finding. The ones this preset meets:

- [The Gradle build fails](../troubleshooting.md#the-gradle-build-fails) and
  [the Maven build fails](../troubleshooting.md#the-maven-build-fails): a `gradle-failure` or
  `maven-failure` tool error holds the build's own output.
- [Gradle, Maven or Java is not found](../troubleshooting.md#gradle-maven-or-java-is-not-found):
  `NITPICKER_GRADLE`, `NITPICKER_MAVEN` and `JAVA_HOME`.
- [The Gradle or Maven wrapper cannot download its distribution](../troubleshooting.md#the-gradle-or-maven-wrapper-cannot-download-its-distribution):
  a `Could not download the Gradle wrapper distribution` message, or the same for Maven.
- [Gradle or Maven times out](../troubleshooting.md#gradle-or-maven-times-out):
  `NITPICKER_GRADLE_TIMEOUT_MINUTES` and `NITPICKER_MAVEN_TIMEOUT_MINUTES`.
- [PIT fails or times out](../troubleshooting.md#pit-fails-or-times-out): a `pit-failure` tool error
  replaces that module's mutation findings, and the other findings are still reported.
  `"disable": ["mutation"]` turns mutation off for a project whose PIT run is too slow.
- [Error Prone cannot find a JDK](../troubleshooting.md#error-prone-cannot-find-a-jdk).
- [Design facts cannot find a JDK 21](../troubleshooting.md#design-facts-cannot-find-a-jdk-21): the design rules
  are skipped with a `design-facts-failure` tool error, and the other checks still run.
- [Tool hosting misbehaves](../troubleshooting.md#tool-hosting-misbehaves): `NITPICKER_NO_TOOL_HOSTS=1` runs each tool in its own JVM per module again.
- [A project tool config is missing or broken](../troubleshooting.md#a-project-tool-config-is-missing-or-broken):
  a Checkstyle or PMD config named by `precedence`.
- [A step did not run because the engine is off or failed](../troubleshooting.md#a-step-did-not-run-because-the-engine-is-off-or-failed):
  PMD CPD, nitpicker's PMD rules, ten of its [source rules](../internals/engine/java.md#source-rules-enginesrcjavareview), Checkstyle, the structure metrics, the Spring architecture rules
  and the SpotBugs patterns run on the engine, and without it they write a notice instead.
- Every preset: [Exit code 2 and tool errors](../troubleshooting.md#exit-code-2-and-tool-errors), [no merge base](../troubleshooting.md#no-merge-base) (a shallow clone), [tests fail](../troubleshooting.md#tests-fail), [on the base](../troubleshooting.md#tests-fail-on-the-base) and [another run is in progress](../troubleshooting.md#another-run-is-in-progress).
