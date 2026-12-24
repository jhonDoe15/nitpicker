import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.MatchResult;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.DisabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;

class StructureMetricsTest {
  private static final Path ENGINE_TESTS = Path.of("..", "..", "engine", "tests");
  private static final Path EXPECTED = ENGINE_TESTS.resolve("expected");

  private final ByteArrayOutputStream log = new ByteArrayOutputStream();
  @TempDir private Path scratch;

  @Test
  void writesTheReportsThatTheEngineWrites() throws IOException {
    Path project = ENGINE_TESTS.resolve("fixtures/java-structure");
    assertEquals(0, run(project, "src/main/java", "src/absent"));
    assertEquals(compact(EXPECTED.resolve("java-structure.json")), structure());
    assertEquals(compact(EXPECTED.resolve("java-structure-classes.json")), classes());
  }

  @Test
  void namesTheErasedParameterTypesAndTheKindOfEachMethod() throws IOException {
    measure(
        """
        import org.springframework.web.bind.annotation.RequestParam;
        import org.springframework.web.bind.annotation.*;
        import static java.lang.Math.max;
        class Kinds<T extends Kinds<T>> {
          void erased(java.lang.@Tag String a, T b, java.util.Map.Entry<T, T>[] c) {}
          void bound(@RequestParam String a, @org.springframework.web.bind.annotation.PathVariable int b) {}
          void wildcard(@PathVariable int a) {}
          void notImported(@QueryParam int a) {}
          void unknown(@javax.ws.rs.Other int a, int b) {}
          @java.lang.Override void full() {}
          @Deprecated void old() {}
        }
        """);
    assertEquals(
        List.of(
            "\"parameterTypes\":[\"String\",\"Kinds\",\"Entry[]\"]",
            "\"parameterTypes\":[\"String\",\"int\"],\"boundParameters\":true",
            "\"parameterTypes\":[\"int\"],\"boundParameters\":true",
            "\"parameterTypes\":[\"int\"]",
            "\"parameterTypes\":[\"int\",\"int\"]",
            "\"parameterTypes\":[],\"override\":true",
            "\"parameterTypes\":[]"),
        found("\"parameterTypes\":[^}]*"));
  }

  @Test
  void leavesAFrameworkAnnotationWithoutItsImportUnbound() throws IOException {
    measure("class Handler { void a(@RequestParam int a) {} }\n");
    assertEquals(List.of("\"parameterTypes\":[\"int\"]"), found("\"parameterTypes\":[^}]*"));
  }

  @Test
  void marksOnlyPrivateConstructorsThatDoNothing() throws IOException {
    measure(
        """
        class A { private A() {} }
        class B { private B() { super(); } }
        class C { private C() { super(1); } }
        class D { private D() { run(); } }
        class E { int e; private E() { e = 1; } }
        class F { private F() { int f; } }
        class G { private G(int g) {} }
        class H { H() {} }
        class I { private void i() {} }
        """);
    assertEquals(
        List.of("A.A", "B.B"),
        found("(?<=\"name\":\")[^\"]*(?=\"[^}]*\"privateEmptyConstructor\":true)"));
  }

  @Test
  void countsFlatSwitchesOnceAndMeasuresInitializersThatBranch() throws IOException {
    measure(
        """
        class Flow {
          int plain = 1;
          int only = switch (plain) { default -> 2; };
          Runnable cast = (Runnable) (() -> {});
          void empty(int a) { switch (a) {} }
          int none(int a) { return switch (a) {}; }
          void each(java.util.List<Runnable> all) { all.forEach(one -> one.run()); }
          void blocks(Object a) {
            switch (a) {
              case String s -> { }
              case Integer i -> { }
              default -> { }
            }
          }
          int flat(Object a) {
            return switch (a) {
              case String s when s.isEmpty() -> 1;
              case String s -> 2;
              case Integer i -> 3;
              default -> 4;
            };
          }
        }
        """);
    assertEquals(
        List.of(
            "Flow.only 1 1",
            "Flow.cast 0 1",
            "Flow.empty 1 1",
            "Flow.none 1 1",
            "Flow.each 0 1",
            "Flow.each.<lambda> 0 1",
            "Flow.blocks 1 3",
            "Flow.flat 1 3"),
        Pattern.compile(
                "\"name\":\"([^\"]*)\"[^}]*\"maxControlNesting\":(\\d+)[^}]*\"complexity\":(\\d+)")
            .matcher(structure())
            .results()
            .map(unit -> unit.group(1) + " " + unit.group(2) + " " + unit.group(3))
            .toList());
  }

  @Test
  void countsTheInstanceFieldsOfEachType() throws IOException {
    measure(
        """
        enum Level {
          LOW, HIGH() { int own; };
          Object made = new Object();
          Level next = null;
          static Level first = new Object().hashCode() > 0 ? LOW : HIGH;
        }
        class Base extends java.util.ArrayList {}
        interface Limits { int MAX = 1; }
        @interface Mark { int ONE = 1; }
        """);
    assertEquals(
        List.of("\"fields\":2", "\"fields\":0", "\"fields\":0", "\"fields\":0"),
        in(classes(), "\"fields\":\\d+"));
    assertEquals(
        List.of("\"extends\":\"java.util.ArrayList\""), in(classes(), "\"extends\":\"[^\"]*\""));
  }

  @Test
  void escapesTheTextOfASignature() throws IOException {
    measure("class A { void a(java.util.List<@Tag(\"\\\\\") String> a) {} }\n");
    assertEquals(
        List.of("A.a(java.util.List<@Tag(\\\"\\\\\\\\\\\")String>)"),
        found("(?<=\"signature\":\").*(?=\",\"parameterTypes)"));
  }

  @Test
  @DisabledOnOs(
      value = OS.WINDOWS,
      disabledReason = "the path has characters that are not allowed there")
  void escapesThePathOfAFile() throws IOException {
    Path folder = Files.createDirectory(scratch.resolve("a\"b\\c\u0001d"));
    Files.writeString(folder.resolve("A.java"), "class A { void a() {} }\n");
    assertEquals(0, run(scratch, "."));
    assertEquals(List.of("\"file\":\"a\\\"b/c\\u0001d/A.java\""), found("\"file\":.*?A.java\""));
  }

  @Test
  void writesNoReportWhenTheSourcesDoNotParse() throws IOException {
    Files.writeString(scratch.resolve("Broken.java"), "class Broken { int x = ; }\n");
    assertEquals(1, run(scratch, "."));
    assertEquals(
        List.of(
            "StructureMetrics could not parse the sources:",
            "Broken.java:1: illegal start of expression"),
        log.toString(StandardCharsets.UTF_8).lines().toList());
    assertFalse(Files.exists(scratch.resolve("structure.json")));
  }

  @Test
  void printsFiveOfTheSyntaxErrors() throws IOException {
    for (int index = 0; index < 6; index++) {
      Files.writeString(scratch.resolve("Broken" + index + ".java"), "class { int x; }\n");
    }
    assertEquals(1, run(scratch, "."));
    assertEquals(6, log.toString(StandardCharsets.UTF_8).lines().count());
  }

  private void measure(String source) throws IOException {
    Files.writeString(scratch.resolve("Source.java"), source);
    assertEquals(0, run(scratch, "."), log::toString);
  }

  private List<String> found(String pattern) throws IOException {
    return in(structure(), pattern);
  }

  private static List<String> in(String json, String pattern) {
    return Pattern.compile(pattern).matcher(json).results().map(MatchResult::group).toList();
  }

  private int run(Path project, String... roots) throws IOException {
    List<String> args = new ArrayList<>();
    args.add(scratch.resolve("structure.json").toString());
    args.add(scratch.resolve("classes.json").toString());
    args.add(project.toString());
    args.addAll(List.of(roots));
    return StructureMetrics.run(new PrintStream(log), args.toArray(new String[0]));
  }

  private String structure() throws IOException {
    return compact(scratch.resolve("structure.json"));
  }

  private String classes() throws IOException {
    return compact(scratch.resolve("classes.json"));
  }

  private static String compact(Path json) throws IOException {
    return Files.readString(json).replaceAll("\\s+", "");
  }
}
