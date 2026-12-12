package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
class Test<T> {
  @Immutable
  class Inner extends Super<T> {}
}
