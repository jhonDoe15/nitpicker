import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class GeneratedClassesTest {
  @TempDir private Path scratch;

  @Test
  void leavesOutTheClassesOfGeneratedSourcesThatNoWrittenSourceDeclares() throws IOException {
    put(
        "generated/p/Api.java",
        "package p;\npublic class Api { class Inner {} }\nclass Helper {}\n");
    put("generated/p/Fields.kt", "package p\n\ndata class Fields(val a: Int)\nobject Registry\n");
    put("generated/p/Mixed.java", "package p;\npublic class Mixed {}\n");
    put("generated/p/readme.txt", "package p;\nclass Hand {}\n");
    put("generated/Bare.java", "enum Bare { A }\n");
    Files.write(
        scratch.resolve("generated/p/Latin.java"),
        "package p;\nclass Latin { String s = \"café\"; }\n".getBytes(StandardCharsets.ISO_8859_1));
    put("written/p/Hand.java", "package p;\npublic class Hand {}\n");
    put("written/p/Mixed$Part.java", "package p;\nclass Mixed$Part {}\n");
    for (String name :
        List.of(
            "Bare",
            "p/Api",
            "p/Api$Inner",
            "p/Api$Inner$1",
            "p/ApiClient",
            "p/Fields",
            "p/FieldsKt",
            "p/Hand",
            "p/Hand$Inner",
            "p/Helper",
            "p/Latin",
            "p/Mixed",
            "p/Mixed$Part",
            "p/Registry")) {
      put("classes/" + name + ".class", "");
    }
    put("classes/p/notes.txt", "");

    assertEquals(
        List.of("p/ApiClient", "p/Hand$Inner", "p/Hand", "p/Mixed$Part"),
        kept(
            "--classes",
            "classes",
            "--classes",
            "absent",
            "--generated",
            "generated",
            "--generated",
            "absent",
            "--written",
            "written"));
  }

  @Test
  void refusesAnUnknownArgument() {
    IllegalArgumentException refused =
        assertThrows(IllegalArgumentException.class, () -> kept("--other", "classes"));
    assertEquals("Unknown argument --other", refused.getMessage());
  }

  private void put(String file, String text) throws IOException {
    Path path = scratch.resolve(file);
    Files.createDirectories(path.getParent());
    Files.writeString(path, text);
  }

  private List<String> kept(String... flags) throws IOException {
    Path list = scratch.resolve("list.txt");
    String[] args = new String[flags.length + 1];
    args[0] = list.toString();
    for (int index = 0; index < flags.length; index += 2) {
      args[index + 1] = flags[index];
      args[index + 2] = scratch.resolve(flags[index + 1]).toString();
    }
    GeneratedClasses.main(args);
    Path classes = scratch.resolve("classes").toAbsolutePath();
    return Files.readAllLines(list).stream()
        .map(line -> classes.relativize(Path.of(line)).toString().replace(".class", ""))
        .toList();
  }
}
