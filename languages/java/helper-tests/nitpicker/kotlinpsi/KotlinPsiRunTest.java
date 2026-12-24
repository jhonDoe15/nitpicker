package nitpicker.kotlinpsi;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class KotlinPsiRunTest {
  private final ByteArrayOutputStream written = new ByteArrayOutputStream();

  @TempDir private Path root;

  @BeforeEach
  void makeSourceFolder() throws IOException {
    Files.createDirectory(root.resolve("src"));
  }

  private int run(String... options) throws InterruptedException {
    List<String> arguments = new ArrayList<>(List.of(options));
    arguments.add(root.resolve("metrics.json").toString());
    arguments.add(facts().toString());
    arguments.add(root.toString());
    arguments.addAll(List.of("src", "test:src", "missing"));
    PrintStream problems = new PrintStream(written, true, StandardCharsets.UTF_8);
    return KotlinPsi.run(problems, arguments.toArray(String[]::new));
  }

  private Path facts() {
    return root.resolve("facts.json");
  }

  private void write(String name, String text) throws IOException {
    Files.writeString(root.resolve("src").resolve(name), text);
  }

  @Test
  void leavesOutTheFilesOfTheExcludedList() throws IOException, InterruptedException {
    write("Kept.kt", "class Kept");
    write("Left.kt", "class Left");
    Path list = Files.writeString(root.resolve("excluded.txt"), "\nsrc/Left.kt\n");
    assertEquals(0, run("--excluded=" + list));
    String facts = Files.readString(facts());
    assertTrue(facts.contains("src/Kept.kt"), facts);
    assertFalse(facts.contains("src/Left.kt"), facts);
  }

  @Test
  void readsEveryFileWhenTheExcludedListIsMissing() throws IOException, InterruptedException {
    write("Kept.kt", "class Kept");
    assertEquals(0, run("--excluded=" + root.resolve("missing.txt")));
    assertTrue(Files.readString(facts()).contains("src/Kept.kt"));
  }

  @Test
  void entersThePublicMembersOfAPublishedLibrary() throws IOException, InterruptedException {
    write("Api.kt", "class Api {\n  fun call(size: Int) = size\n}\n");
    assertEquals(0, run());
    String internal = Files.readString(facts());
    assertEquals(0, run("--published"));
    assertFalse(internal.equals(Files.readString(facts())), internal);
  }

  @Test
  void endsWithThePlaceOfASyntaxErrorAndWritesNothing() throws IOException, InterruptedException {
    write("Broken.kt", "class Broken {\n  fun = 1\n}\n");
    assertEquals(1, run());
    String message = written.toString(StandardCharsets.UTF_8);
    assertTrue(message.startsWith("src/Broken.kt:2: "), message);
    assertTrue(message.contains("is too old to read them"), message);
    assertFalse(Files.exists(facts()));
  }

  @Test
  void saysThatABrokenTestSourceMayNotBeKotlin() throws InterruptedException, IOException {
    Path tests = Files.createDirectory(root.resolve("test"));
    Files.writeString(tests.resolve("Broken.kt"), "fun = 1");
    PrintStream problems = new PrintStream(written, true, StandardCharsets.UTF_8);
    String output = facts().toString();
    assertEquals(1, KotlinPsi.run(problems, output, output, root.toString(), "test:test"));
    String message = written.toString(StandardCharsets.UTF_8);
    assertTrue(message.contains("either it is not valid Kotlin"), message);
  }

  @Test
  void reportsAnyOtherFailure() throws InterruptedException {
    PrintStream problems = new PrintStream(written, true, StandardCharsets.UTF_8);
    assertEquals(1, KotlinPsi.run(problems));
    String message = written.toString(StandardCharsets.UTF_8);
    assertTrue(message.startsWith("KotlinPsi failed: java.lang.IndexOutOfBounds"), message);
  }
}
