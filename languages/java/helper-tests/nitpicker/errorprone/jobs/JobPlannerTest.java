package nitpicker.errorprone.jobs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import nitpicker.errorprone.arguments.ArgumentsFile;
import nitpicker.errorprone.flags.Checks;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class JobPlannerTest {
  private static final Checks CHECKS = new Checks("{\"testOff\": [\"InTests\"]}");

  @TempDir private Path root;

  private String plugin(List<String> head, String text) throws IOException {
    String source = Files.writeString(root.resolve("A.java"), text).toString();
    ArgumentsFile arguments = new ArgumentsFile(root.resolve("args"), head, List.of(source));
    try (FixChecks fixChecks = new FixChecks()) {
      List<Job> jobs = new JobPlanner(CHECKS, fixChecks, 1).jobs(arguments);
      return jobs.getFirst().options().getLast();
    }
  }

  @Test
  void keepsTheImmutableCheckWhereItsAnnotationIsInReach() throws IOException {
    String off = "-Xep:Immutable:OFF";

    assertTrue(plugin(List.of(), "class A {}").contains(off));
    assertFalse(plugin(List.of(), "@Immutable class A {}").contains(off));
    assertFalse(plugin(List.of(ArgumentsFile.NARROWED), "class A {}").contains(off));
  }

  @Test
  void compilesTestsAsTestOnlyCode() throws IOException {
    assertTrue(plugin(List.of(ArgumentsFile.TEST_ONLY), "class A {}").contains("-Xep:InTests:OFF"));
  }

  @Test
  void leavesFixChecksOutWithoutAProcessorPath() throws IOException {
    String flag = "--errorprone-flag=-XepNitpickerFixChecks:" + root;

    assertFalse(plugin(List.of(flag), "class A {}").contains("FixChecks"));
  }

  @Test
  void movesOnlyTheOutputFoldersACompileHas() throws IOException {
    String output = root.resolve("out").toString();

    assertEquals(
        List.of("-d", root.resolve("out/slice-1").toString(), "-g"),
        SourceSet.ownOutput(List.of("-d", output, "-g"), "slice-1"));
  }
}
