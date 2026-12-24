package nitpicker.kotlinpsi;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;

class KotlinPsiTest {
  private static final Path FOLDER = Path.of("helper-tests", "nitpicker", "kotlinpsi");
  private static final Path FIXTURES = FOLDER.resolve("fixtures");
  private static final Path PUBLISHED = FOLDER.resolve("published");
  private static final Path EXPECTED = FOLDER.resolve("expected");

  @TempDir private Path scratch;

  static List<String> fixtures() throws IOException {
    return foldersOf(FIXTURES);
  }

  static List<String> published() throws IOException {
    return foldersOf(PUBLISHED);
  }

  private static List<String> foldersOf(Path parent) throws IOException {
    try (Stream<Path> folders = Files.list(parent)) {
      return folders.map(folder -> folder.getFileName().toString()).sorted().toList();
    }
  }

  @ParameterizedTest
  @MethodSource("fixtures")
  void writesTheReportsOfEachFixture(String fixture) throws IOException, InterruptedException {
    String project = FIXTURES.resolve(fixture).toString();
    String metrics = scratch.resolve("metrics.json").toString();
    String facts = scratch.resolve("facts.json").toString();
    assertEquals(0, KotlinPsi.run(System.err, metrics, facts, project, "src", "test:test"));
    String written =
        report("metrics.json") + report("facts.json") + report("kotlin-mutation-facts.json");
    assertEquals(Files.readString(EXPECTED.resolve(fixture + ".txt")), written);
  }

  @ParameterizedTest
  @MethodSource("published")
  void writesTheFactsOfEachPublishedModule(String fixture)
      throws IOException, InterruptedException {
    String project = PUBLISHED.resolve(fixture).toString();
    String metrics = scratch.resolve("metrics.json").toString();
    String facts = scratch.resolve("facts.json").toString();
    assertEquals(0, KotlinPsi.run(System.err, "--published", metrics, facts, project, "src"));
    assertEquals(Files.readString(EXPECTED.resolve(fixture + ".txt")), report("facts.json"));
  }

  private String report(String name) throws IOException {
    return Files.readString(scratch.resolve(name)).replace("},{", "},\n{");
  }
}
