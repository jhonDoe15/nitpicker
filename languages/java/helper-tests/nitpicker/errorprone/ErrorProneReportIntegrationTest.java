package nitpicker.errorprone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ErrorProneReportIntegrationTest {
  private static final String NAMED = "class %s { int Bad() { return 1; } }\n";

  @TempDir private Path root;

  @Test
  void writesTheFindingsWithTheAnnotationsOfTheClassesAroundThem() throws IOException {
    Workspace work = Workspace.in(root);
    String mark = work.source("a/Mark.java", "package a;\n@Mark @interface Mark {}\n");
    String use =
        work.source(
            "a/Use.java",
            """
            package a;
            @Deprecated class Use {
              @Mark static class Inner {
                Object value = new Object() {
                  int Bad() { return 1; }
                };
              }
            }
            """);

    Workspace.Run run = work.run(work.arguments(List.of(), mark, use));

    assertEquals(List.of("IdentifierName Use.java:5"), run.findings("IdentifierName"));
    assertTrue(run.report().contains("\"classAnnotations\":[\"a.Mark\",\"java.lang.Deprecated\"]"));
    assertEquals(0, run.status());
  }

  @Test
  void failsWithTheCompileErrorsAndWritesNoReport() throws IOException {
    Workspace work = Workspace.in(root);
    String broken = work.source("Broken.java", "class Broken { int x = \"s\"; }\n");

    Workspace.Run run = work.run(work.arguments(List.of(), broken));

    assertEquals(1, run.status());
    assertEquals("", run.report());
    assertEquals(
        broken + ":1: incompatible types: java.lang.String cannot be converted to int",
        run.log().strip());
  }

  @Test
  void namesAnErrorThatBelongsToNoFile() throws IOException {
    Workspace work = Workspace.in(root);
    String source = work.source("A.java", NAMED.formatted("A"));

    Workspace.Run run =
        work.run(work.arguments(List.of("--project-arg=--add-modules=nope"), source));

    assertEquals("module not found: nope", run.log().strip());
  }

  @Test
  void passesOnTheCauseWhenErrorProneRefusesItsOptions() throws IOException {
    Workspace work = Workspace.in(root);
    String source = work.source("A.java", NAMED.formatted("A"));
    String arguments = work.arguments(List.of("-XDcompilePolicy=bytodo"), source);

    IOException failure = assertThrows(IOException.class, () -> work.run(arguments));

    assertTrue(failure.getMessage().contains("InvalidCommandLineOptionException"));
  }

  @Test
  void stopsAtTheDeadlineWithAnEmptyReportAndTheReason() throws IOException {
    Workspace work = Workspace.in(root).withDeadline(1);
    String source = work.source("A.java", NAMED.formatted("A"));

    Workspace.Run run = work.run(work.arguments(List.of(), source));

    assertEquals("[]\n", run.report());
    assertTrue(
        Files.readString(root.resolve(Settings.SKIPPED))
            .startsWith("it was stopped after 1 minute, at the time limit of the run"));
  }

  @Test
  void countsTheMinutesOfALongRun() {
    long twoMinutesAgo = System.currentTimeMillis() - 125_000;

    assertTrue(Settings.skipReason(twoMinutesAgo).startsWith("it was stopped after 2 minutes, "));
  }

  @Test
  void compilesABigSourceSetInSlicesAgainstItsOwnClasses() throws IOException {
    Workspace work = Workspace.in(root, 2);
    List<String> sources = new ArrayList<>();
    for (int number = 0; number < 80; number++) {
      sources.add(work.source("A" + number + ".java", NAMED.formatted("A" + number)));
    }

    Workspace.Run run =
        work.run(
            work.arguments(
                List.of("-classpath", "", "--own-classes=" + root),
                sources.toArray(String[]::new)));

    assertEquals(80, run.findings("IdentifierName").size());
    assertTrue(
        work.files(".").stream().anyMatch(file -> file.endsWith("/slice-1/A79.class")),
        "each slice writes into a folder of its own");
  }

  @Test
  void compilesTheWholeSourceSetAgainWhenItsNarrowedPartFails() throws IOException {
    Workspace work = Workspace.in(root);
    String used = work.source("Used.java", NAMED.formatted("Used"));
    String user = work.source("User.java", "class User { Used used; int Bad() { return 1; } }\n");
    List<String> lines = List.of("--narrowed", "--whole-source=" + used, "--whole-source=" + user);

    assertEquals(
        List.of("IdentifierName Used.java:1", "IdentifierName User.java:1"),
        work.run(work.arguments(lines, user)).findings("IdentifierName"));
    assertEquals(
        List.of("IdentifierName Used.java:1"),
        work.run(work.arguments(lines, used)).findings("IdentifierName"));
  }

  @Test
  void writesAPatchPerCompileWithTheFixOnlyChecks() throws IOException {
    Workspace work = Workspace.in(root);
    String source =
        work.source(
            "F.java",
            """
            class F {
              boolean none(java.util.List<String> names) {
                return names.size() == 0;
              }

              boolean big(int x) {
                if (x > 1) {
                  return true;
                } else {
                  return false;
                }
              }
            }
            """);
    List<String> lines =
        List.of(
            "--errorprone-flag=-XepNitpickerFixChecks:" + linkedFixChecks(),
            "--errorprone-flag=-XepPatchChecks:SimplifyBooleanReturns,UseCollectionIsEmpty",
            "--errorprone-flag=-XepPatchLocation:" + Files.createDirectory(root.resolve("patch")));

    PrintStream stderr = System.err;
    ByteArrayOutputStream printed = new ByteArrayOutputStream();
    System.setErr(new PrintStream(printed, true, StandardCharsets.UTF_8));
    try {
      Workspace.Run run = work.run(work.arguments(lines, source), work.arguments(lines, source));

      assertEquals(0, run.status());
      assertTrue(printed.toString(StandardCharsets.UTF_8).contains("Changes were written to "));
    } finally {
      System.setErr(stderr);
    }

    List<String> patches = work.files("patch");
    assertEquals(2, patches.size());
    String patch = Files.readString(Path.of(patches.getFirst()));
    assertTrue(patch.contains("+    return x > 1;"));
    assertTrue(patch.contains("+    return names.isEmpty();"));
  }

  private Path linkedFixChecks() throws IOException {
    Path original = Path.of("gradle/errorprone/fix-checks").toAbsolutePath();
    Path linked = root.resolve("fix-checks");
    try (Stream<Path> files = Files.walk(original)) {
      for (Path file : files.filter(Files::isRegularFile).toList()) {
        Path link = linked.resolve(original.relativize(file));
        Files.createDirectories(link.getParent());
        Files.createSymbolicLink(link, file);
      }
    }
    return linked;
  }

  @Test
  void reportsTheFirstArgumentsFileThatFailsAlthoughTheLargestCompilesFirst() throws IOException {
    Workspace work = Workspace.in(root);
    String small = work.source("A.java", NAMED.formatted("A"));
    String large = work.source("B.java", NAMED.formatted("B") + " ".repeat(1000));
    String first = work.arguments(List.of("-firstUnknown"), small);
    String second = work.arguments(List.of("-secondUnknown"), large);

    IOException failure = assertThrows(IOException.class, () -> work.run(first, second));

    assertTrue(failure.getMessage().contains("-firstUnknown"));
  }

  @Test
  void refusesFixChecksThatDoNotCompile() throws IOException {
    Workspace work = Workspace.in(root);
    String broken = work.source("checks/Broken.java", "class Broken { int x = \"s\"; }\n");
    String folder = Path.of(broken).getParent().toString();
    String source = work.source("A.java", NAMED.formatted("A"));
    String arguments =
        work.arguments(List.of("--errorprone-flag=-XepNitpickerFixChecks:" + folder), source);

    IOException failure = assertThrows(IOException.class, () -> work.run(arguments));

    assertTrue(failure.getMessage().startsWith("The fix checks do not compile: "));
  }
}
