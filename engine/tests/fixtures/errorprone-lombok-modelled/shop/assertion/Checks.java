package shop.assertion;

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

  private Checks() {}
}
