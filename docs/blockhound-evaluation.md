# BlockHound: why it is left to the project

BlockHound 1.0.17 fails a test that runs a blocking call on a thread Reactor marks as non-blocking. It
was tried with Reactor 3.8 and Kotlin coroutines on JDK 21, in the tests of a Gradle and a Maven build.
It works, with the same result on every run and no measurable cost, but nitpicker does not add it:

- It only sees paths that a test runs, and its built-in list misses `Files.readString` on JDK 21.
- It is a dependency of the project's tests plus a JVM flag. nitpicker cannot add a test dependency to a
  Maven build, and adding it through the Gradle init script would change the test JVM of every project.
- Without the flag, the test JVM fails before it runs a test.

The static rules for blocking calls in async code (#315) stay the main check.

## Turning it on in a project

- Add `io.projectreactor.tools:blockhound-junit-platform` to the test runtime classpath
  (`testRuntimeOnly` on Gradle, `test` scope on Maven).
- Pass `-XX:+AllowRedefinitionToAddDeleteMethods` to the test JVM: `jvmArgs` of the Gradle `test` task, or
  after `@{argLine}` in the surefire `<argLine>`. The JVM warns that the flag is deprecated.
- For Kotlin coroutines, also add `kotlinx-coroutines-debug`: a blocking call on `Dispatchers.Default` then
  fails, and one on `Dispatchers.IO` passes.
- A test that blocks on such a thread on purpose moves to `boundedElastic()`, or the project allows it in a
  `BlockHoundIntegration` of its own.

nitpicker reports a detection as a failed test. JaCoCo's numbers do not change. PIT needs the flag too, and
the preset passes the arguments of the test JVM on to it
(see [Slice 7](java-preset/slice-7-mutation-with-pit.md)); that was not run together with BlockHound.
