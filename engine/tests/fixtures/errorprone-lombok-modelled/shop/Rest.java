package shop;

import lombok.NonNull;

public final class Rest {
  public static int reset(@NonNull String... parts) {
    parts = new String[0];
    if (parts == null) {
      return 0;
    }
    return parts.length;
  }

  public static int kept(@NonNull String... parts) {
    if (parts == null) {
      return 0;
    }
    return parts.length;
  }

  private Rest() {}
}
