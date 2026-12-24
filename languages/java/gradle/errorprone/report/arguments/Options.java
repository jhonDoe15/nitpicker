package nitpicker.errorprone.arguments;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.function.UnaryOperator;
import java.util.stream.Stream;

public final class Options {
  public static final String CLASSPATH = "-classpath";
  public static final String PROCESSOR_PATH = "-processorpath";

  private Options() {}

  public static Optional<String> value(List<String> options, String flag) {
    int at = options.indexOf(flag) + 1;
    return at == 0 || at >= options.size() ? Optional.empty() : Optional.of(options.get(at));
  }

  public static List<String> replaced(
      List<String> options, String flag, UnaryOperator<String> change) {
    List<String> changed = new ArrayList<>(options);
    int at = options.indexOf(flag) + 1;
    if (at > 0) {
      changed.set(at, change.apply(options.get(at)));
    }
    return changed;
  }

  public static List<String> joined(List<String> first, List<String> second) {
    return Stream.concat(first.stream(), second.stream()).toList();
  }

  public static List<String> pathEntries(String path) {
    return Stream.of(path.split(File.pathSeparator, -1)).filter(entry -> !entry.isEmpty()).toList();
  }
}
