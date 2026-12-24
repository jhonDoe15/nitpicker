package nitpicker.errorprone.arguments;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

public final class JavacOptions {
  private static final String PROJECT_ARG = "--project-arg=";
  private static final String PREVIEW = "--enable-preview";
  private static final Pattern LEVEL = Pattern.compile("^--(release|source|target)=(.+)$");
  private static final Pattern JDK_MODULE =
      Pattern.compile("^--(?:add-exports|patch-module)=(?:java|jdk)\\.");
  private static final Set<String> OWN_LINES =
      Set.of(ArgumentsFile.TEST_ONLY, ArgumentsFile.NARROWED, ArgumentsFile.SKIP_GENERATED);
  private static final List<String> OWN_PREFIXES =
      List.of(
          PROJECT_ARG,
          ArgumentsFile.GENERATED_ROOT,
          ArgumentsFile.PROCESSOR_OUTPUT,
          ArgumentsFile.OWN_CLASSES,
          ArgumentsFile.PROJECT_FLAG,
          ArgumentsFile.WHOLE_SOURCE);
  private static final List<String> MODULE_OPTIONS =
      List.of("--add-exports", "--add-modules", "--add-reads", "--patch-module");
  private static final Set<String> PARSE_PAIRS =
      Set.of("--release", "-source", "--source", "-encoding");

  private JavacOptions() {}

  public static List<String> of(List<String> lines, List<String> sources) {
    List<String> options = new ArrayList<>(lines.stream().filter(JavacOptions::isJavacs).toList());
    List<String> passed =
        normalized(ArgumentsFile.values(lines, PROJECT_ARG).toList()).stream()
            .filter(JavacOptions::kept)
            .toList();
    options.addAll(passed);
    options.addAll(level(lines, passed));
    if (options.stream().noneMatch(option -> option.startsWith("--module-source-path"))
        && sources.stream().noneMatch(JavacOptions::isModuleDescriptor)) {
      options.addAll(List.of("-sourcepath", ""));
    }
    return options;
  }

  public static boolean isModuleDescriptor(String source) {
    return Path.of(source).endsWith("module-info.java");
  }

  public static List<String> parseOptions(List<String> options) {
    List<String> kept = new ArrayList<>(List.of("-proc:none"));
    Iterator<String> rest = options.iterator();
    while (rest.hasNext()) {
      String option = rest.next();
      if (PARSE_PAIRS.contains(option) && rest.hasNext()) {
        kept.addAll(List.of(option, rest.next()));
      } else if (option.startsWith("--release=")
          || option.startsWith("--source=")
          || PREVIEW.equals(option)) {
        kept.add(option);
      }
    }
    return kept;
  }

  private static boolean isJavacs(String line) {
    return !OWN_LINES.contains(line)
        && OWN_PREFIXES.stream().noneMatch(line::startsWith)
        && !LEVEL.matcher(line).matches();
  }

  private static List<String> level(List<String> lines, List<String> passed) {
    Map<String, String> levels = new HashMap<>();
    for (String line : lines) {
      Matcher level = LEVEL.matcher(line);
      if (level.matches()) {
        levels.put(level.group(1), level.group(2));
      }
    }
    String release = levels.getOrDefault("release", "");
    if (release.isEmpty()) {
      return Stream.of("source", "target")
          .filter(levels::containsKey)
          .flatMap(form -> Stream.of("-" + form, levels.get(form)))
          .toList();
    }
    return passed.stream().noneMatch(argument -> JDK_MODULE.matcher(argument).find())
        ? List.of("--release", release)
        : List.of("-source", release, "-target", release);
  }

  private static List<String> normalized(List<String> args) {
    List<String> joined = new ArrayList<>();
    Iterator<String> rest = args.iterator();
    while (rest.hasNext()) {
      String argument = rest.next();
      boolean pair = MODULE_OPTIONS.contains(argument) || "--add-opens".equals(argument);
      joined.add(pair && rest.hasNext() ? argument + "=" + rest.next() : argument);
    }
    return joined;
  }

  private static boolean kept(String argument) {
    return PREVIEW.equals(argument)
        || argument.startsWith("-A")
        || MODULE_OPTIONS.stream().anyMatch(option -> argument.startsWith(option + "="));
  }
}
