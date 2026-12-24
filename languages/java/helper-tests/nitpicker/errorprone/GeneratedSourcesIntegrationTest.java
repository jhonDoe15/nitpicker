package nitpicker.errorprone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class GeneratedSourcesIntegrationTest {
  private static final String ITEM =
      """
      package shop;

      import lombok.*;

      /** An item. */
      @Data
      @AllArgsConstructor
      public class Item {
        private final String name;
        private Object %s;

        int Bad() {
          return name.length();
        }
      }
      """;

  @TempDir private Path root;

  private List<String> lombokLines() {
    return List.of(
        "-classpath",
        Workspace.LOMBOK,
        "-processorpath",
        Workspace.LOMBOK,
        "--own-classes=" + root,
        "--errorprone-flag=-Xep:GeneratedOnHandWrittenCode:OFF");
  }

  @Test
  void leavesOutWhatLombokWrote() throws IOException {
    Workspace work = Workspace.in(root);
    String item = work.source("shop/Item.java", ITEM.formatted("other"));

    Workspace.Run run = work.run(work.arguments(lombokLines(), item));

    assertEquals(0, run.status());
    assertEquals(
        List.of("IdentifierName Item.java:12", "WildcardImport Item.java:3"), run.findings());
  }

  @Test
  void compilesSourcesWithoutLombokSuppressionsApart() throws IOException {
    Workspace work = Workspace.in(root);
    String item = work.source("shop/Item.java", ITEM.formatted("other"));
    work.write("legacy/lombok.config", "lombok.addSuppressWarnings = false\n");
    String legacy =
        work.source(
            "legacy/Old.java", "package legacy;\n@lombok.Data class Old { String name; }\n");

    Workspace.Run run = work.run(work.arguments(lombokLines(), item, legacy));

    assertEquals(0, run.status());
    assertEquals(
        List.of("IdentifierName Item.java:12", "WildcardImport Item.java:3"), run.findings());
    assertTrue(
        work.files(".").stream().anyMatch(file -> file.endsWith("/lombok-0/legacy/Old.class")));
  }

  @Test
  void reportsNullAwayOnTheWrittenCodeOfAGeneratedConstructor() throws IOException {
    Workspace work = Workspace.in(root);
    Path classes = Files.createDirectories(root.resolve("own/shop"));
    Files.write(classes.resolve("Item.class"), new byte[0]);
    String item =
        work.source(
            "shop/Item.java",
            """
            package shop;

            @lombok.NoArgsConstructor
            class Item {
              private Object name;
            }
            """);
    List<String> lines =
        List.of(
            "-classpath",
            Workspace.LOMBOK,
            "-processorpath",
            Workspace.LOMBOK,
            "--own-classes=" + root.resolve("own"));

    assertEquals(
        List.of("NullAway Item.java:3"),
        work.run(work.arguments(lines, item)).findings("NullAway"));
  }

  @Test
  void handlesLombokFilesOfEveryLayout() throws IOException {
    Workspace work = Workspace.in(root);
    work.write(
        "bare/lombok.config",
        """
        lombok.addSuppressWarnings = false
        lombok.addLombokGeneratedAnnotation = true
        """);
    String bare =
        work.source(
            "bare/Bare.java",
            """
            package bare;

            @lombok.Data
            class Bare {
              @SuppressWarnings("unused")
              private String name;

              @SuppressWarnings("all")
              int Quiet() { return 1; }

              int Bad() { return 1; }
            }

            class Second {}
            """);
    String line = work.source("shop/Line.java", "package shop;@lombok.Data class Line{int a;}");
    String info = work.source("shop/package-info.java", "package shop;\n");

    Workspace.Run run = work.run(work.arguments(lombokLines(), bare, line, info));

    assertEquals(0, run.status());
    assertEquals(List.of("IdentifierName Bare.java:11"), run.findings("IdentifierName"));
  }

  @Test
  void leavesOutTheGeneratedRootsOfTheBuild() throws IOException {
    Workspace work = Workspace.in(root);
    String written = work.source("main/p/A.java", "package p; class A { int Bad() { return 1; } }");
    String generated =
        work.source("gen/p/B.java", "package p; class B { int Bad() { return 1; } }");
    List<String> lines = List.of("--skip-generated", "--generated-root=" + root.resolve("src/gen"));

    assertEquals(
        List.of("IdentifierName A.java:1"),
        work.run(work.arguments(lines, written, generated)).findings("IdentifierName"));
  }
}
