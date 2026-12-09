package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
class Test<T> {
  {
    new Super<T>() {};
  }
}
