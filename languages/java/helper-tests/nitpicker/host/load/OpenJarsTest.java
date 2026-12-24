package nitpicker.host.load;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.util.Optional;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class OpenJarsTest {
  private final OpenJars jars = new OpenJars();

  @ParameterizedTest
  @ValueSource(
      strings = {
        "jar:https://example.org/tool.jar!/tool/Main.class",
        "jar:file:/tool.jar!/META-INF/versions/9/tool/Main.class",
        "jar:file:/tool^1.jar!/tool/Main.class",
      })
  void leavesUnusualJarsToTheJdk(String resource) throws IOException {
    assertEquals(Optional.empty(), jars.find(resource, "tool/Main.class"));
  }
}
