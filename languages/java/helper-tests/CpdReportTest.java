import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.DisabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;

class CpdReportTest {
  private static final Path ENGINE_TESTS = Path.of("..", "..", "engine", "tests");
  private static final Pattern REPORTED =
      Pattern.compile(
          "<file path=\"(?<file>[^\"]*)\"\\s+totalNumberOfTokens=\"(?<total>\\d+)\"|<duplication"
              + " (?<size>lines=\"\\d+\" tokens=\"\\d+\")>|<file"
              + " begintoken=\"(?<begin>\\d+)\"\\s+column=\"(?<column>\\d+)\""
              + "\\s+endcolumn=\"(?<endcolumn>\\d+)\"\\s+endline=\"(?<endline>\\d+)\""
              + "\\s+endtoken=\"(?<endtoken>\\d+)\"\\s+line=\"(?<line>\\d+)\"\\s+path=\"(?<path>[^\"]*)\"");
  private static final String OPERATORS = "+-*%&|^+-*%&|^/+-*%&|^/+-*%&|^/+-*%&|^/+-*%&|^/";
  private static final String REPEATED = "    count(Sample.cl\\u0061ss, \"text\", 1);\n";
  private static final int REPEATS = 15;

  @TempDir private Path scratch;
  private final ByteArrayOutputStream log = new ByteArrayOutputStream();
  private Path sources;
  private Path report;
  private Path skipped;

  @BeforeEach
  void createSources() throws IOException {
    sources = Files.createDirectory(scratch.resolve("sources"));
    report = scratch.resolve("cpd.xml");
    skipped = scratch.resolve("cpd-skipped.txt");
  }

  @Test
  void needsReportPath() throws IOException {
    assertEquals(2, CpdReport.run(new PrintStream(log)));
    assertEquals(List.of("usage: CpdReport <report.xml> <source directory>..."), logged());
  }

  @Test
  void reportsTheDuplicationsThatTheEngineReports() throws IOException {
    assertEquals(0, run(ENGINE_TESTS.resolve("fixtures/cpd")));
    List<String> expected =
        Files.readAllLines(ENGINE_TESTS.resolve("expected/cpd.txt")).stream()
            .filter(line -> !line.isEmpty())
            .map(String::strip)
            .toList();
    assertEquals(expected, summary());
    assertFalse(Files.exists(skipped));
  }

  @Test
  void reportsDuplicationsFromOneHundredTokens() throws IOException {
    writeClones("~~");
    assertEquals(0, run(sources));
    assertTrue(Files.readString(report).contains(" tokens=\"100\">"));
    writeClones("~");
    assertEquals(0, run(sources));
    assertFalse(Files.readString(report).contains("<duplication "));
  }

  @Test
  void keepsLexicalErrorsInTheReportAndListsUnreadableFiles() throws IOException {
    Path errors = ENGINE_TESTS.resolve("fixtures/cpd-errors");
    assertEquals(0, run(errors));
    String written = Files.readString(report);
    String messages = String.join("\n", logged());
    for (String name : List.of("Block", "Chars", "Latin", "Mixed", "Open")) {
      assertTrue(
          written.contains("Lexical error in file '" + errors.resolve(name + ".java")), name);
      String logged = "CPD reports the lexical error in " + errors.resolve(name + ".java") + ": ";
      assertTrue(messages.contains(logged), name);
    }
    List<String> lines = Files.readAllLines(skipped);
    assertEquals(1, lines.size());
    assertTrue(lines.get(0).startsWith(errors.resolve("Escape.java") + ": "), lines.get(0));
    assertTrue(messages.contains("CPD skipped " + lines.get(0)), messages);
  }

  @Test
  void overwritesClassLiteralsWithoutMovingTheText() throws IOException {
    Files.writeString(
        sources.resolve("Sample.java"),
        "class Sample {\n  void a() {\n"
            + REPEATED.repeat(REPEATS)
            + "  }\n  int b() {\n"
            + REPEATED.repeat(REPEATS)
            + "  }\n}\n");
    assertEquals(0, run(sources));
    assertTrue(
        Files.readString(report).contains("    count(Sample.const     , \"text\", 1);\n"),
        "a class literal keeps its width");
  }

  @Test
  @DisabledOnOs(value = OS.WINDOWS, disabledReason = "links need a privilege there")
  void readsLinkedFilesOnceAndListsLinkLoopsAndMissingFolders() throws IOException {
    Path file = Files.writeString(sources.resolve("A.java"), "class A {}\n");
    Files.writeString(sources.resolve("notes.txt"), "text\n");
    Files.createSymbolicLink(sources.resolve("Device.java"), Path.of("/dev/null"));
    Files.createSymbolicLink(sources.resolve("B.java"), file.toAbsolutePath());
    Path loop = Files.createSymbolicLink(sources.resolve("loop"), sources.toAbsolutePath());
    Path missing = sources.resolve("missing");
    assertEquals(0, run(sources, missing));
    assertEquals(
        List.of(
            loop + ": symbolic link loop",
            missing + ": " + NoSuchFileException.class.getName() + ": " + missing),
        Files.readAllLines(skipped));
    assertEquals(1, Pattern.compile("<file ").matcher(Files.readString(report)).results().count());
  }

  @Test
  void failsWhenTheReportCannotBeWritten() throws IOException {
    report = scratch.resolve("missing").resolve("cpd.xml");
    assertThrows(UncheckedIOException.class, () -> run(sources));
    assertThrows(NoSuchFileException.class, () -> run(sources.resolve("missing")));
  }

  private int run(Path... directories) throws IOException {
    String[] args = new String[directories.length + 1];
    args[0] = report.toString();
    for (int index = 0; index < directories.length; index++) {
      args[index + 1] = directories[index].toString();
    }
    return CpdReport.run(new PrintStream(log), args);
  }

  private List<String> logged() {
    return log.toString(StandardCharsets.UTF_8).lines().toList();
  }

  private void writeClones(String sign) throws IOException {
    StringBuilder sum = new StringBuilder("= 1");
    for (int index = 0; index < OPERATORS.length(); index++) {
      sum.append(' ').append(OPERATORS.charAt(index)).append(" 1");
    }
    Files.writeString(sources.resolve("A.java"), "class A { int a " + sum + sign + "; }\n");
    Files.writeString(sources.resolve("B.java"), "class B { { b " + sum + sign + "; } }\n");
  }

  private List<String> summary() throws IOException {
    Matcher found = REPORTED.matcher(Files.readString(report));
    List<String> lines = new ArrayList<>();
    while (found.find()) {
      if (found.group("file") != null) {
        lines.add("file " + name(found.group("file")) + " " + found.group("total"));
      } else if (found.group("size") != null) {
        lines.add("duplication " + found.group("size").replace("\"", ""));
      } else {
        lines.add(mark(found));
      }
    }
    return lines;
  }

  private static String mark(Matcher found) {
    return String.format(
        "%s %s:%s-%s:%s tokens %s-%s",
        name(found.group("path")),
        found.group("line"),
        found.group("column"),
        found.group("endline"),
        found.group("endcolumn"),
        found.group("begin"),
        found.group("endtoken"));
  }

  private static String name(String path) {
    return Path.of(path).getFileName().toString();
  }
}
