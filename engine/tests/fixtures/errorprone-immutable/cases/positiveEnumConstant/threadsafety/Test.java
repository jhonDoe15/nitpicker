package threadsafety;

import com.google.errorprone.annotations.Immutable;

@Immutable
enum Test implements Super {
  INSTANCE {
    // BUG: Diagnostic contains: non-final
    public int x = 0;

    public int f() {
      return x++;
    }
  }
}
