package shop.guava;

import java.util.List;
import lombok.NonNull;

public class Checks {
  public static int again(@NonNull String text) {
    if (text == null) {
      return 0;
    }
    return text.length();
  }

  public static int rest(@NonNull String... parts) {
    if (parts == null) {
      return 0;
    }
    return parts.length;
  }

  public static int both(@NonNull String first, @NonNull List<String> rest) {
    String copy = first;
    if (copy == null || rest == null) {
      return -1;
    }
    return first.length() + rest.size();
  }

  public record Pair(@NonNull String left, String right) {
  }

  private Checks() {}
}
