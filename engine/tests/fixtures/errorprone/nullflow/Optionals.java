package nullflow;

import java.util.Optional;

/** OptionalEquality: `==` and `!=` on Guava's or the JDK's Optional, with fixes that depend on nullness. */
class Optionals {
  static final Optional<String> NONE = Optional.empty();

  boolean jdk(Optional<String> a, Optional<String> b) {
    return a == b;
  }

  boolean jdkNotEqual(Optional<String> a, Optional<String> b) {
    return a != b;
  }

  boolean guava(com.google.common.base.Optional<String> a, com.google.common.base.Optional<String> b) {
    return a == b;
  }

  boolean againstNull(Optional<String> a) {
    return a == null || null != a;
  }

  boolean created(Optional<String> b) {
    Optional<String> a = Optional.of("x");
    return a == b;
  }

  boolean constant(Optional<String> b) {
    return NONE == b;
  }

  boolean checked(Optional<String> a, Optional<String> b) {
    if (a == null) {
      return false;
    }
    return a == b;
  }

  boolean mixed(Optional<String> a, Object b) {
    return a == b;
  }
}
