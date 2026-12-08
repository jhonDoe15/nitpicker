package com.google.common.nullargstub;

import org.jspecify.annotations.NullUnmarked;

@NullUnmarked
public final class Loose {
  private Loose() {}

  public static void take(String value) {}
}
