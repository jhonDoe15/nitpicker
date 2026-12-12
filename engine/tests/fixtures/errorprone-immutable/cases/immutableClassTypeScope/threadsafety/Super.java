package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "X")
class Super<X> {
  private final X t = null;
}
