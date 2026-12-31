package com.google.common.nullargscope;

import org.jspecify.annotations.Nullable;

final class Twin {
  private static Object own(Object any) {
    return any;
  }

  static final class Nested {
    static Object make() {
      return own(null);
    }
  }

  static Object other() {
    return new Sibling().take(null);
  }
}

final class Sibling {
  private Object take(@Nullable CharSequence name) {
    return "";
  }

  Object take(Object any) {
    return any;
  }
}
