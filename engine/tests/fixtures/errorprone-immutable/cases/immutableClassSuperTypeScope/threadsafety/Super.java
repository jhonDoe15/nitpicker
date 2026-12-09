package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "Y")
class Super<Y> {
  @Immutable(containerOf = "X")
  class Inner1<X> {
    private final X x = null;
    private final Y y = null;
  }
}
