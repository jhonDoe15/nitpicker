package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable
enum Test implements Super {
  INSTANCE {
    public void f() {}
  }
}
