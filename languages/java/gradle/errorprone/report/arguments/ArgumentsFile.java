package nitpicker.errorprone.arguments;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;
import java.util.stream.Stream;

public record ArgumentsFile(Path file, List<String> head, List<String> sources) {
  public static final String SOURCES = "--sources";
  public static final String TEST_ONLY = "--test-only";
  public static final String NARROWED = "--narrowed";
  public static final String WHOLE_SOURCE = "--whole-source=";
  public static final String OWN_CLASSES = "--own-classes=";
  public static final String PROJECT_FLAG = "--errorprone-flag=";
  public static final String SKIP_GENERATED = "--skip-generated";
  public static final String GENERATED_ROOT = "--generated-root=";
  public static final String PROCESSOR_OUTPUT = "--processor-output=";
  public static final String FIX_CHECKS = PROJECT_FLAG + "-XepNitpickerFixChecks:";

  public static ArgumentsFile read(Path file, String tools) throws IOException {
    List<String> lines = Files.readAllLines(file, StandardCharsets.UTF_8);
    int separator = lines.indexOf(SOURCES);
    return new ArgumentsFile(
        file,
        withTools(lines.subList(0, separator), tools),
        lines.subList(separator + 1, lines.size()));
  }

  public static List<String> withTools(List<String> head, String tools) {
    if (tools.isEmpty()) {
      return head;
    }
    if (!head.contains(Options.PROCESSOR_PATH)) {
      return Options.joined(List.of(Options.PROCESSOR_PATH, tools), head);
    }
    return Options.replaced(
        head,
        Options.PROCESSOR_PATH,
        own -> own.isEmpty() ? tools : tools + File.pathSeparator + own);
  }

  public static Stream<String> values(List<String> lines, String prefix) {
    return lines.stream()
        .filter(line -> line.startsWith(prefix))
        .map(line -> line.substring(prefix.length()));
  }

  public boolean narrowed() {
    return head.contains(NARROWED);
  }

  public Optional<ArgumentsFile> whole() {
    List<String> whole = wholeSources(head);
    if (whole.isEmpty()) {
      return Optional.empty();
    }
    List<String> rest = head.stream().filter(line -> !NARROWED.equals(line)).toList();
    return Optional.of(new ArgumentsFile(file, rest, whole));
  }

  public static List<String> wholeSources(List<String> head) {
    return head.contains(NARROWED) ? values(head, WHOLE_SOURCE).toList() : List.of();
  }

  public String ownClasses() {
    return values(head, OWN_CLASSES).findFirst().orElse("");
  }

  public Optional<Path> fixChecks() {
    return values(head, FIX_CHECKS).findFirst().map(Path::of);
  }
}
