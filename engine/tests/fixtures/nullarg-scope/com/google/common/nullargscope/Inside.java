package com.google.common.nullargscope;

final class Inside {
  private Inside() {}

  static Object make() {
    return new Hidden(null);
  }
}
