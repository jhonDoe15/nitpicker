# Troubleshooting

[Troubleshooting](../troubleshooting.md) has the cause and the fix for every failure that is not a
finding. The ones this preset meets:

- [The Gradle build fails](../troubleshooting.md#the-gradle-build-fails): a `gradle-failure` tool error
  holds the build's own output.
- [Gradle, Maven or Java is not found](../troubleshooting.md#gradle-maven-or-java-is-not-found):
  `NITPICKER_GRADLE` and `JAVA_HOME`.
- [Gradle or Maven times out](../troubleshooting.md#gradle-or-maven-times-out):
  `NITPICKER_GRADLE_TIMEOUT_MINUTES`.
- [PIT fails or times out](../troubleshooting.md#pit-fails-or-times-out): a `pit-failure` tool error
  replaces that module's mutation findings, and the other findings are still reported.
- [A project tool config is missing or broken](../troubleshooting.md#a-project-tool-config-is-missing-or-broken):
  a detekt config named by `kotlin.detektConfig` or `precedence`.
- [Tool hosting misbehaves](../troubleshooting.md#tool-hosting-misbehaves): `NITPICKER_NO_TOOL_HOSTS=1` runs each tool in its own JVM per module again.
- [A step did not run because the engine is off, missing or failed](../troubleshooting.md#a-step-did-not-run-because-the-engine-is-off-missing-or-failed):
  the checks that run on the engine write a notice instead of starting the old tool.
- Every preset: [Exit code 2 and tool errors](../troubleshooting.md#exit-code-2-and-tool-errors), [no merge base](../troubleshooting.md#no-merge-base) (a shallow clone), [tests fail](../troubleshooting.md#tests-fail), [on the base](../troubleshooting.md#tests-fail-on-the-base) and [another run is in progress](../troubleshooting.md#another-run-is-in-progress).
