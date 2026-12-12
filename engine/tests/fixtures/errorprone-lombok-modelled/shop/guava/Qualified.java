package shop.guava;

import lombok.NonNull;

public class Qualified {
  public static String trimmed(@NonNull String text) {
    return com.google.common.base.Preconditions.checkNotNull(text).trim();
  }

  private Qualified() {}
}
