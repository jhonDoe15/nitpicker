package threadsafety;

import com.google.errorprone.annotations.Immutable;

class Test {
  static <T> Super<T> get() {
    return new Super<T>() {};
  }
}
