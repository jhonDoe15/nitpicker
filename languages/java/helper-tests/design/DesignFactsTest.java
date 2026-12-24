package design;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Stream;
import nitpicker.designfacts.DesignFacts;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;

class DesignFactsTest {
  private static final Path FIXTURES = Path.of("adapters", "design", "fixtures");
  private static final Path EXPECTED = Path.of("helper-tests", "design", "expected");

  @TempDir private Path scratch;

  static List<String> fixtures() throws IOException {
    try (Stream<Path> folders = Files.list(FIXTURES)) {
      return folders.map(folder -> folder.getFileName().toString()).sorted().toList();
    }
  }

  @ParameterizedTest
  @MethodSource("fixtures")
  void writesTheFactsOfEachFixture(String fixture) throws IOException {
    Path root = FIXTURES.resolve(fixture);
    Path list = Files.write(scratch.resolve("sources.txt"), sources(root));
    Path output = scratch.resolve("facts.json");
    assertEquals(
        0, DesignFacts.run(new String[] {output.toString(), root.toString(), list.toString()}));
    String facts = Files.readString(output).replace("},{", "},\n{");
    assertEquals(Files.readString(EXPECTED.resolve(fixture + ".txt")), facts);
  }

  private static List<String> sources(Path root) throws IOException {
    try (Stream<Path> files = Files.walk(root)) {
      return files
          .filter(file -> file.toString().endsWith(".java"))
          .map(file -> root.relativize(file).toString())
          .sorted()
          .toList();
    }
  }
}
