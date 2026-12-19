package com.google.common.nullargscope;

import org.jspecify.annotations.Nullable;

public final class Plain {
  private Plain() {}

  public static void take(String value) {}

  public static void takeNullable(@Nullable String value) {}

  public static void run() {
    take(null);
    takeNullable(null);
  }
}
