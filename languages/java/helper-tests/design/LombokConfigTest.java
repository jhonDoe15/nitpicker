package design;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import nitpicker.designfacts.facts.Lombok;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class LombokConfigTest {
  @TempDir private Path root;

  @Test
  void readsNoConfigAboveTheProject() throws IOException {
    Path project = Files.createDirectories(root.resolve("project/src")).getParent();
    Files.writeString(root.resolve("lombok.config"), "lombok.accessors.fluent = true");
    assertFalse(Lombok.disabledBy(project.resolve("src"), project));
    assertTrue(Lombok.disabledBy(project.resolve("src"), root));
  }

  @Test
  void stopsAtTheTopOfTheFileSystem() throws IOException {
    Path archive = root.resolve("empty.zip");
    try (FileSystem files = FileSystems.newFileSystem(archive, Map.of("create", "true"))) {
      Path top = files.getPath("/");
      assertFalse(Lombok.disabledBy(top, top));
    }
  }
}
