package nitpicker.errorprone.flags;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.EnumSet;
import java.util.List;
import java.util.Set;
import nitpicker.errorprone.flags.PluginFlags.Trait;
import org.junit.jupiter.api.Test;

class FlagsTest {
  private static final Checks CHECKS =
      new Checks(
          """
          {"enable": ["On"], "disable": ["Off"], "testOff": ["InTests"],
           "lombokUnsuppressedOff": ["Lombok"], "ExternalInitAnnotations": ["a.Init", "a.Start"]}
          """);
  private static final String EXCLUDED = "--errorprone-flag=-XepExcludedPaths:";

  @Test
  void turnsTheChecksOfTheMainSourcesOnAndOff() {
    String flags =
        new PluginFlags(CHECKS, List.of("a", "b"), Set.of())
            .argument(List.of("--errorprone-flag=-Xep:Own:OFF"));

    assertEquals(
        "-Xplugin:ErrorProne -XepAllErrorsAsWarnings -Xep:Immutable:OFF -Xep:On:WARN -Xep:Off:OFF"
            + " -XepOpt:CheckReturnValue:Packages=a,b -Xep:NullAway:WARN"
            + " -XepOpt:NullAway:AnnotatedPackages=a,b"
            + " -XepOpt:NullAway:ExternalInitAnnotations=a.Init,a.Start -Xep:Own:OFF",
        flags);
  }

  @Test
  void turnsNullAwayAndTheTestChecksOffForTests() {
    String flags =
        new PluginFlags(CHECKS, List.of("a"), EnumSet.allOf(Trait.class)).argument(List.of());

    assertEquals(
        "-Xplugin:ErrorProne -XepAllErrorsAsWarnings -XepCompilingTestOnlyCode -Xep:On:WARN"
            + " -Xep:Off:OFF -Xep:InTests:OFF -Xep:Lombok:OFF"
            + " -XepOpt:CheckReturnValue:Packages=a -Xep:NullAway:OFF",
        flags);
  }

  @Test
  void turnsNullAwayOffWithoutPackages() {
    assertTrue(
        new PluginFlags(CHECKS, List.of(), Set.of())
            .argument(List.of())
            .endsWith("-Xep:Off:OFF -Xep:NullAway:OFF"));
  }

  @Test
  void excludesGeneratedFoldersAndTheProcessorsOutput() {
    List<String> head = List.of("--skip-generated", "--generated-root=/a b/[1]", "-s", "/out");

    assertEquals(
        List.of(
            "--errorprone-flag=-X",
            EXCLUDED + "(?:.*/old/.*)|(?:.*(?:/a\\x{20}b/\\[1\\]|/out)/.*)"),
        Exclusions.withoutGenerated(head, List.of(EXCLUDED + ".*/old/.*", "--errorprone-flag=-X")));
  }

  @Test
  void leavesTheLinesAloneWhenNothingIsGenerated() {
    List<String> lines = List.of(EXCLUDED + "a", EXCLUDED + "b");

    assertEquals(lines, Exclusions.withoutGenerated(List.of("--generated-root=/a"), lines));
    assertEquals(List.of(), Exclusions.withoutGenerated(List.of("--skip-generated"), List.of()));
    assertEquals(
        List.of(EXCLUDED + "a"),
        Exclusions.withoutGenerated(List.of("--skip-generated"), List.of(EXCLUDED + "a")));
  }

  @Test
  void escapesASpaceThatIsNoWhitespace() {
    assertEquals("a\\x{a0}b\\x{9}", Exclusions.pathPattern("a\u00a0b\t"));
  }

  @Test
  void givesEachCompileItsOwnPatchFolder() {
    List<String> head =
        List.of(
            "--errorprone-flag=-XepPatchLocation:/patch",
            "--errorprone-flag=-XepPatchLocation:IN_PLACE",
            "--errorprone-flag=-XepNitpickerFixChecks:/checks",
            "-g");

    assertEquals(
        List.of(
            "--errorprone-flag=-XepPatchLocation:/patch/main",
            "--errorprone-flag=-XepPatchLocation:IN_PLACE"),
        Exclusions.projectLines(head, "main"));
  }
}
