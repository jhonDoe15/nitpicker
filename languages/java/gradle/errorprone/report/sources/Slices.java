package nitpicker.errorprone.sources;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import nitpicker.errorprone.arguments.JavacOptions;

public final class Slices {
  private static final int LEAST_FILES = 40;

  private Slices() {}

  public static List<List<String>> of(List<String> sources, int workers) throws IOException {
    int count = Math.min(workers, sources.size() / LEAST_FILES);
    if (count <= 1 || sources.stream().anyMatch(JavacOptions::isModuleDescriptor)) {
      return List.of(sources);
    }
    double share = (double) bytes(sources) / count;
    List<List<String>> slices = new ArrayList<>();
    int from = 0;
    long filled = 0;
    for (int at = 0; at < sources.size() && slices.size() < count - 1; at++) {
      filled += Files.size(Path.of(sources.get(at)));
      if (filled >= share * (slices.size() + 1)) {
        slices.add(sources.subList(from, at + 1));
        from = at + 1;
      }
    }
    if (from < sources.size()) {
      slices.add(sources.subList(from, sources.size()));
    }
    return slices;
  }

  public static long bytes(List<String> sources) throws IOException {
    long total = 0;
    for (String source : sources) {
      total += Files.size(Path.of(source));
    }
    return total;
  }
}
