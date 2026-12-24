package design;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import nitpicker.designfacts.DesignFacts;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class DesignRunTest {
  private static final String NOTHING = "{\"modules\":[],\"types\":[],\"callables\":[]}\n";

  @TempDir private Path root;

  private Path output() {
    return root.resolve("facts.json");
  }

  private int run(List<String> listed) throws IOException {
    Path list = Files.write(root.resolve("sources.txt"), listed);
    return DesignFacts.run(new String[] {output().toString(), root.toString(), list.toString()});
  }

  @Test
  void writesNoFactsWhenNoFileIsListed() throws IOException {
    assertEquals(0, run(List.of("", " ")));
    assertEquals(NOTHING, Files.readString(output()));
  }

  @Test
  void skipsBlankLinesInTheList() throws IOException {
    Files.writeString(root.resolve("Kept.java"), "class Kept {}");
    assertEquals(0, run(List.of("", "Kept.java", "")));
    assertTrue(Files.readString(output()).contains("\"id\":\"Kept.java#Kept\""));
  }

  @Test
  void reportsAtMostFiveSyntaxErrorsAndWritesNoFacts() throws IOException {
    Files.writeString(root.resolve("Broken.java"), "class Broken {\n" + "  int = 1;\n".repeat(7));
    PrintStream before = System.err;
    ByteArrayOutputStream written = new ByteArrayOutputStream();
    System.setErr(new PrintStream(written, true, StandardCharsets.UTF_8));
    int status;
    try {
      status = run(List.of("Broken.java"));
    } finally {
      System.setErr(before);
    }
    List<String> lines = written.toString(StandardCharsets.UTF_8).lines().toList();
    assertEquals(1, status);
    assertEquals("DesignFacts could not parse the sources:", lines.get(0));
    assertTrue(lines.get(1).startsWith("Broken.java:2: "), lines.get(1));
    assertEquals(6, lines.size());
    assertFalse(Files.exists(output()));
  }
}
