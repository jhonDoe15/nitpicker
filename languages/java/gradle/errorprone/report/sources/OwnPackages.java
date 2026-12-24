package nitpicker.errorprone.sources;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.stream.Stream;
import nitpicker.errorprone.arguments.Options;

public final class OwnPackages {
  private OwnPackages() {}

  public static List<String> under(String classDirectories) throws IOException {
    Set<String> packages = new TreeSet<>();
    for (String directory : Options.pathEntries(classDirectories)) {
      Path root = Path.of(directory);
      if (Files.isDirectory(root)) {
        packages.addAll(in(root));
      }
    }
    return packages.stream()
        .filter(name -> packages.stream().noneMatch(other -> name.startsWith(other + ".")))
        .toList();
  }

  private static List<String> in(Path root) throws IOException {
    try (Stream<Path> files = Files.walk(root)) {
      return files
          .filter(file -> file.toString().endsWith(".class"))
          .map(file -> root.relativize(file.resolveSibling("")).toString())
          .map(folder -> folder.replace(File.separatorChar, '.'))
          .filter(name -> !name.isEmpty())
          .distinct()
          .toList();
    }
  }
}
