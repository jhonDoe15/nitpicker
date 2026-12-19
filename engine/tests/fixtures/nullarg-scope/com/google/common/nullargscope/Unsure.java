package com.google.common.nullargscope;

import org.jspecify.annotations.Nullable;
import scope.NonNull;

public final class Unsure {
  private Unsure() {}

  public static void both(@Nullable @NonNull String value) {}

  public static <T extends Number> void bounded(T value) {}

  public static void array(@Nullable String[] values) {}

  public static void run() {
    both(null);
    bounded(null);
    array(null);
  }
}
