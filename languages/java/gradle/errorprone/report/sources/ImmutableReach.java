package nitpicker.errorprone.sources;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import java.util.zip.ZipFile;
import nitpicker.errorprone.arguments.Options;

public final class ImmutableReach {
  private static final String ANNOTATION = "com/google/errorprone/annotations/Immutable.class";
  private static final Pattern USE =
      Pattern.compile("@(?:[\\w.]+\\.)?Immutable\\b|annotations\\.Immutable\\b");

  private ImmutableReach() {}

  public static boolean within(List<String> options, List<String> sources) throws IOException {
    boolean onPath =
        Stream.of(Options.CLASSPATH, "--module-path")
            .flatMap(flag -> Options.value(options, flag).stream())
            .flatMap(path -> Options.pathEntries(path).stream())
            .anyMatch(entry -> holdsAnnotation(Path.of(entry)));
    if (onPath) {
      return true;
    }
    for (String source : sources) {
      String text = new String(Files.readAllBytes(Path.of(source)), StandardCharsets.ISO_8859_1);
      if (USE.matcher(text).find()) {
        return true;
      }
    }
    return false;
  }

  private static boolean holdsAnnotation(Path entry) {
    if (Files.isDirectory(entry)) {
      return Files.exists(entry.resolve(ANNOTATION));
    }
    if (!Files.isRegularFile(entry)) {
      return false;
    }
    try (ZipFile jar = new ZipFile(entry.toFile())) {
      return jar.getEntry(ANNOTATION) != null;
    } catch (IOException unreadable) {
      return true;
    }
  }
}
