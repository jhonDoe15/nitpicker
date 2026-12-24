package nitpicker.errorprone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class CrashedChecksIntegrationTest {
  private static final String CRASHING =
      """
      package demo;
      class %s {
        private enum BAD_NAME { FIRST; }
        int Bad() { return 1; }
      }
      """;

  @TempDir private Path root;

  @Test
  void keepsACrashedCheckOnTheOtherFilesAndNotesEachFileItCrashedOn() throws IOException {
    Workspace work = Workspace.in(root);
    String first = work.source("demo/First.java", CRASHING.formatted("First"));
    String second = work.source("demo/Second.java", CRASHING.formatted("Second"));
    String other =
        work.source("demo/Other.java", "package demo; class Other { int Bad() { return 1; } }");

    Workspace.Run run = work.run(work.arguments(List.of(), first, second, other));

    assertEquals(0, run.status());
    assertEquals(List.of("IdentifierName Other.java:1"), run.findings("IdentifierName"));
    assertEquals(2, run.report().split("\"crash\":\"IdentifierName\"", -1).length - 1);
    assertTrue(run.report().contains("\"cause\":\"com.google.errorprone.SourcePositionException"));
  }

  @Test
  void addsTheCrashedFilesToTheExcludedPathsOfTheProject() throws IOException {
    Workspace work = Workspace.in(root);
    String crashing = work.source("demo/First.java", CRASHING.formatted("First"));
    String excluded =
        work.source("demo/Other.java", "package demo; class Other { int Bad() { return 1; } }");
    List<String> lines = List.of("--errorprone-flag=-XepExcludedPaths:.*/Other.java");

    Workspace.Run run = work.run(work.arguments(lines, crashing, excluded));

    assertEquals(List.of(), run.findings("IdentifierName"));
    assertEquals(1, run.report().split("\"crash\":", -1).length - 1);
  }
}
