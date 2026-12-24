package nitpicker.host.load;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.IOException;
import java.io.OutputStream;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Opcodes;

class HostLoaderTest {
  @TempDir private Path work;

  @Test
  void loadsClassesFromAFolder() throws IOException, ClassNotFoundException {
    Files.createDirectories(work.resolve("tool"));
    Files.write(work.resolve("tool/Main.class"), classBytes("tool/Main"));
    Files.write(work.resolve("tool/Other.class"), classBytes("tool/Other"));
    Files.write(work.resolve("Bare.class"), classBytes("Bare"));
    URL folder = work.toUri().toURL();

    try (HostLoader loader = new HostLoader(folder)) {
      Class<?> main = loader.loadClass("tool.Main");

      assertSame(loader, main.getClassLoader());
      assertEquals(folder, main.getProtectionDomain().getCodeSource().getLocation());
      assertNull(main.getPackage().getImplementationTitle());
      assertSame(main.getPackage(), loader.loadClass("tool.Other").getPackage());
      assertEquals("", loader.loadClass("Bare").getPackageName());
    }
  }

  @Test
  void loadsClassesFromAJarWithItsManifest() throws IOException, ClassNotFoundException {
    assertJarLoads(jar("tool.jar").toUri().toURL());
  }

  @Test
  void loadsClassesFromAJarThatAnotherOneNamesWithoutEscapes()
      throws IOException, ClassNotFoundException {
    Manifest manifest = manifest();
    manifest.getMainAttributes().put(Attributes.Name.CLASS_PATH, "tool^1.jar");
    Path first = work.resolve("first.jar");
    try (OutputStream out = Files.newOutputStream(first)) {
      new JarOutputStream(out, manifest).close();
    }
    assertEquals(work.resolve("tool^1.jar"), jar("tool^1.jar"));

    try (HostLoader loader = new HostLoader(first.toUri().toURL())) {
      Class<?> main = loader.loadClass("tool.Main");

      assertEquals("Tool", main.getPackage().getImplementationTitle());
      assertEquals(
          "file:" + work + "/tool^1.jar",
          main.getProtectionDomain().getCodeSource().getLocation().toString());
    }
  }

  @Test
  void loadsTheReleaseOfAClassThatFitsTheJvm() throws IOException, ClassNotFoundException {
    URL jar = jar("releases.jar").toUri().toURL();

    try (HostLoader loader = new HostLoader(jar)) {
      assertEquals(Runnable.class, loader.loadClass("tool.Newer").getInterfaces()[0]);
    }
  }

  @Test
  void hidesTheClassesOfTheHostButNotTheOnesOfTheJdk() throws IOException, ClassNotFoundException {
    try (HostLoader loader = new HostLoader()) {
      assertThrows(ClassNotFoundException.class, () -> loader.loadClass("nitpicker.host.Wire"));
      assertThrows(ClassNotFoundException.class, () -> loader.loadClass("no.Such"));
      assertSame(Exit.class, loader.loadClass(Exit.class.getName()));
      assertSame(String.class, loader.loadClass("java.lang.String"));
      assertEquals(
          "jdk.compiler", loader.loadClass("com.sun.tools.javac.Main").getModule().getName());
    }
  }

  private static void assertJarLoads(URL jar) throws IOException, ClassNotFoundException {
    try (HostLoader loader = new HostLoader(jar)) {
      Class<?> main = loader.loadClass("tool.Main");

      assertEquals("Tool", main.getPackage().getImplementationTitle());
      assertEquals(jar, main.getProtectionDomain().getCodeSource().getLocation());
      assertSame(main.getPackage(), loader.loadClass("tool.Other").getPackage());
    }
  }

  private static Manifest manifest() {
    Manifest manifest = new Manifest();
    manifest.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
    manifest.getMainAttributes().put(Attributes.Name.MULTI_RELEASE, "true");
    manifest.getMainAttributes().put(Attributes.Name.IMPLEMENTATION_TITLE, "Tool");
    return manifest;
  }

  private Path jar(String name) throws IOException {
    Path file = work.resolve(name);
    try (OutputStream out = Files.newOutputStream(file);
        JarOutputStream jar = new JarOutputStream(out, manifest())) {
      add(jar, "tool/Main.class", classBytes("tool/Main"));
      add(jar, "tool/Other.class", classBytes("tool/Other"));
      add(jar, "tool/Newer.class", classBytes("tool/Newer"));
      add(
          jar,
          "META-INF/versions/9/tool/Newer.class",
          classBytes("tool/Newer", "java/lang/Runnable"));
    }
    return file;
  }

  private static void add(JarOutputStream jar, String name, byte[] bytes) throws IOException {
    jar.putNextEntry(new JarEntry(name));
    jar.write(bytes);
    jar.closeEntry();
  }

  private static byte[] classBytes(String name, String... interfaces) {
    ClassWriter writer = new ClassWriter(0);
    int access = Opcodes.ACC_PUBLIC | Opcodes.ACC_ABSTRACT;
    writer.visit(Opcodes.V17, access, name, null, "java/lang/Object", interfaces);
    writer.visitEnd();
    return writer.toByteArray();
  }
}
