package nitpicker.errorprone.flags;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.List;
import java.util.regex.*;

public record Checks(String json) {
  private static final Pattern NAME = Pattern.compile("\"([^\"]+)\"");

  public static Checks read(Path file) throws IOException {
    return new Checks(Files.readString(file, StandardCharsets.UTF_8));
  }

  List<String> names(String key) {
    Matcher list =
        Pattern.compile("\"" + Pattern.quote(key) + "\"\\s*:\\s*\\[([^\\]]*)\\]").matcher(json);
    return list.find()
        ? NAME.matcher(list.group(1)).results().map(name -> name.group(1)).toList()
        : List.of();
  }
}
