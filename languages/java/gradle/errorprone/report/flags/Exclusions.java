package nitpicker.errorprone.flags;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.stream.Collectors;
import nitpicker.errorprone.arguments.ArgumentsFile;
import nitpicker.errorprone.arguments.Options;

public final class Exclusions {
  static final String FLAG = "-XepExcludedPaths:";
  private static final String LINE = ArgumentsFile.PROJECT_FLAG + FLAG;
  private static final String PATCH_LOCATION = ArgumentsFile.PROJECT_FLAG + "-XepPatchLocation:";
  private static final String REGEX_CHARACTERS = "\\^$.*+?()[]{}|";

  private Exclusions() {}

  public static List<String> projectLines(List<String> head, String patchDirectory) {
    List<String> lines =
        head.stream()
            .filter(line -> line.startsWith(ArgumentsFile.PROJECT_FLAG))
            .filter(line -> !line.startsWith(ArgumentsFile.FIX_CHECKS))
            .map(line -> patchesFolder(line) ? line + "/" + patchDirectory : line)
            .toList();
    return withoutGenerated(head, lines);
  }

  private static boolean patchesFolder(String line) {
    return line.startsWith(PATCH_LOCATION) && !line.endsWith(":IN_PLACE");
  }

  public static List<String> withoutGenerated(List<String> head, List<String> lines) {
    Optional<String> output = Options.value(head, "-s");
    boolean skipped = head.contains(ArgumentsFile.SKIP_GENERATED);
    if (!skipped && output.isEmpty()) {
      return lines;
    }
    List<String> roots = new ArrayList<>();
    if (skipped) {
      roots.addAll(ArgumentsFile.values(head, ArgumentsFile.GENERATED_ROOT).toList());
    }
    output.ifPresent(roots::add);
    List<String> patterns = new ArrayList<>(ArgumentsFile.values(lines, LINE).toList());
    if (!roots.isEmpty()) {
      patterns.add(
          roots.stream()
              .map(Exclusions::pathPattern)
              .collect(Collectors.joining("|", ".*(?:", ")/.*")));
    }
    List<String> kept =
        new ArrayList<>(lines.stream().filter(line -> !line.startsWith(LINE)).toList());
    if (!patterns.isEmpty()) {
      kept.add(LINE + (patterns.size() == 1 ? patterns.getFirst() : anyOf(patterns)));
    }
    return kept;
  }

  static String anyOf(List<String> patterns) {
    return patterns.stream().map(pattern -> "(?:" + pattern + ")").collect(Collectors.joining("|"));
  }

  static String pathPattern(String path) {
    return path.replace(File.separatorChar, '/')
        .codePoints()
        .mapToObj(Exclusions::escaped)
        .collect(Collectors.joining());
  }

  private static String escaped(int point) {
    if (Character.isWhitespace(point) || Character.isSpaceChar(point)) {
      return "\\x{" + Integer.toHexString(point) + "}";
    }
    String character = Character.toString(point);
    return REGEX_CHARACTERS.indexOf(point) >= 0 ? "\\" + character : character;
  }
}
