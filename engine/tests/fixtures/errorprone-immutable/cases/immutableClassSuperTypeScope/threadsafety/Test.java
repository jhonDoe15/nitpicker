package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "U")
class Test<U> extends Super<U> {
  @Immutable
  class Inner2 extends Inner1<U> {}
}
