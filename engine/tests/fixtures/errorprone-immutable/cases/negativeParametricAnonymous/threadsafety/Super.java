package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
class Super<T> {
  private final T t = null;
}
