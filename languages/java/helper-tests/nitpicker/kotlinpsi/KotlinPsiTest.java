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
  private static final Path EXPECTED = FOLDER.resolve("expected");

  @TempDir private Path scratch;

  static List<String> fixtures() throws IOException {
    try (Stream<Path> folders = Files.list(FIXTURES)) {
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

  private String report(String name) throws IOException {
    return Files.readString(scratch.resolve(name)).replace("},{", "},\n{");
  }
}
