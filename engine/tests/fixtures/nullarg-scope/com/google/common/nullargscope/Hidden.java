package com.google.common.nullargscope;

import org.jspecify.annotations.Nullable;

public final class Hidden {
  public Hidden(Object any) {}

  private Hidden(@Nullable CharSequence name) {}
}
