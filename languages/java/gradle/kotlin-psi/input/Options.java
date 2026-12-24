package nitpicker.kotlinpsi.input;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;

public record Options(
    Path metricsOutput,
    Path factsOutput,
    Path projectDir,
    List<String> roots,
    @Nullable String excludedList,
    boolean published) {
  private static final String EXCLUDED_OPTION = "--excluded=";
  private static final String PUBLISHED_OPTION = "--published";
  private static final int FIRST_ROOT = 3;

  public static Options of(
      @Nullable String excludedByDefault, boolean publishedByDefault, String... arguments) {
    List<String> args = new ArrayList<>();
    String excludedList = excludedByDefault;
    boolean published = publishedByDefault;
    for (String argument : arguments) {
      if (argument.startsWith(EXCLUDED_OPTION)) {
        excludedList = argument.substring(EXCLUDED_OPTION.length());
      } else if (PUBLISHED_OPTION.equals(argument)) {
        published = true;
      } else {
        args.add(argument);
      }
    }
    return new Options(
        Path.of(args.get(0)),
        Path.of(args.get(1)),
        Path.of(args.get(2)).toAbsolutePath().normalize(),
        List.copyOf(args.subList(FIRST_ROOT, args.size())),
        excludedList,
        published);
  }
}
