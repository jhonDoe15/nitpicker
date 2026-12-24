package nitpicker.errorprone.sources;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class SourcesTest {
  private static final String IMMUTABLE = "com/google/errorprone/annotations/Immutable.class";

  @TempDir private Path root;

  private void write(String name, String text) throws IOException {
    Files.writeString(Path.of(file(name, "")), text);
  }

  private String file(String name, String text) throws IOException {
    Path file = root.resolve(name);
    Files.createDirectories(file.getParent());
    return Files.writeString(file, text).toString();
  }

  private String jar(String name, String lombokVersion, String entry) throws IOException {
    Manifest manifest = new Manifest();
    manifest.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
    if (!lombokVersion.isEmpty()) {
      manifest.getMainAttributes().putValue("Lombok-Version", lombokVersion);
    }
    Path file = root.resolve(name);
    try (JarOutputStream jar = new JarOutputStream(Files.newOutputStream(file), manifest)) {
      jar.putNextEntry(new JarEntry(entry));
    }
    return file.toString();
  }

  private static boolean onPath(String... entries) {
    return LombokConfig.onPath(List.of("-processorpath", String.join(File.pathSeparator, entries)));
  }

  private static boolean reach(String entry, String... sources) throws IOException {
    return ImmutableReach.within(List.of("-classpath", entry), List.of(sources));
  }

  @Test
  void followsTheNearestLombokConfigThatSettlesTheSetting() throws IOException {
    write("lombok.config", "lombok.addSuppressWarnings = FALSE\n");
    write("on/lombok.config", "lombok.addSuppressWarnings = true\n");
    write("stop/lombok.config", "config.stopBubbling = true\n");
    write("other/lombok.config", "lombok.accessors.chain = true\n");
    String plain = file("a/A.java", "");
    String sibling = file("a/B.java", "");
    String other = file("other/C.java", "");
    List<String> kept = List.of(file("on/D.java", ""), file("stop/E.java", ""));

    List<String> sources = new ArrayList<>(List.of(plain, sibling, other));
    sources.addAll(kept);

    assertEquals(List.of(plain, sibling, other), LombokConfig.unsuppressed(sources));
  }

  @Test
  void suppressesWithoutAnyLombokConfig() throws IOException {
    assertEquals(List.of(), LombokConfig.unsuppressed(List.of(file("a/A.java", ""))));
  }

  @Test
  void findsLombokByTheVersionInItsManifest() throws IOException {
    String other = jar("other.jar", "", "A.class");
    String broken = file("broken.jar", "no jar");
    String bare = root.resolve("bare.jar").toString();
    try (JarOutputStream jar = new JarOutputStream(Files.newOutputStream(Path.of(bare)))) {
      jar.putNextEntry(new JarEntry("A.class"));
    }

    assertTrue(onPath(other, jar("lombok.jar", "1.18.36", "A.class")));
    assertFalse(onPath(other, broken, bare, root.toString(), root.resolve("gone.jar").toString()));
    assertFalse(LombokConfig.onPath(List.of()));
  }

  @Test
  void looksForTheImmutableAnnotationOnThePathAndInTheSources() throws IOException {
    String plain = file("Plain.java", "class Plain {}");

    assertTrue(reach(jar("with.jar", "", IMMUTABLE)));
    assertTrue(reach(file("broken.jar", "no jar")), "an unreadable jar may hold it");
    assertFalse(reach(jar("without.jar", "", "A.class"), plain));
    assertFalse(reach(root.resolve("gone").toString(), plain));
    assertFalse(reach(root.toString(), plain));
    assertTrue(reach(root.toString(), plain, file("I.java", "@Immutable class I {}")));
    write("classes/" + IMMUTABLE, "");
    assertTrue(reach(root.resolve("classes").toString()));
  }

  @Test
  void namesTheOutermostPackagesOfTheClassFolders() throws IOException {
    write("classes/Root.class", "");
    write("classes/a/A.class", "");
    write("classes/a/b/B.class", "");
    write("classes/ab/C.class", "");
    write("classes/c/notes.txt", "");
    String folders = root.resolve("classes") + File.pathSeparator + root.resolve("gone");

    assertEquals(List.of("a", "ab"), OwnPackages.under(folders));
  }

  @Test
  void splitsSourcesIntoSlicesOfEqualSize() throws IOException {
    List<String> sources = new ArrayList<>();
    for (int number = 0; number < 100; number++) {
      sources.add(file("A" + number + ".java", "class A {}"));
    }

    assertEquals(List.of(100), sizes(sources, 1));
    assertEquals(List.of(50, 50), sizes(sources, 8));
    Files.writeString(Path.of(sources.getLast()), "x".repeat(10_000));
    assertEquals(List.of(100), sizes(sources, 2));
    sources.add(file("module-info.java", "module a {}"));
    assertEquals(List.of(101), sizes(sources, 2));
  }

  private static List<Integer> sizes(List<String> sources, int workers) throws IOException {
    return Slices.of(sources, workers).stream().map(List::size).toList();
  }
}
