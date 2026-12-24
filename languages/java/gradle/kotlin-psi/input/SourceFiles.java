package nitpicker.kotlinpsi.input;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.syntax.Nullable;

final class SourceFiles {
  private static final String TEST_PREFIX = "test:";

  private SourceFiles() {}

  static Map<Path, Boolean> of(Options options) throws IOException {
    Map<Path, Boolean> files = new LinkedHashMap<>();
    Set<Path> excluded = excluded(options.projectDir(), options.excludedList());
    for (String argument : options.roots()) {
      boolean test = argument.startsWith(TEST_PREFIX);
      String root = test ? argument.substring(TEST_PREFIX.length()) : argument;
      for (Path file : kotlinFiles(options.projectDir().resolve(root), excluded)) {
        files.putIfAbsent(file, test);
      }
    }
    return files;
  }

  private static List<Path> kotlinFiles(Path root, Set<Path> excluded) throws IOException {
    if (!Files.isDirectory(root)) {
      return List.of();
    }
    try (Stream<Path> walk = Files.walk(root)) {
      return walk.filter(file -> file.toString().endsWith(".kt"))
          .filter(file -> !excluded.contains(file.normalize()))
          .sorted()
          .toList();
    }
  }

  private static Set<Path> excluded(Path projectDir, @Nullable String list) throws IOException {
    if (list == null || !Files.isRegularFile(Path.of(list))) {
      return Set.of();
    }
    Set<Path> excluded = new HashSet<>();
    for (String line : Files.readAllLines(Path.of(list), StandardCharsets.UTF_8)) {
      if (!line.isEmpty()) {
        excluded.add(projectDir.resolve(line).normalize());
      }
    }
    return excluded;
  }
}
