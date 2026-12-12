package threadsafety;

import com.google.errorprone.annotations.Immutable;

class Test {
  {
    new Super() {
      // BUG: Diagnostic contains: non-final
      int x = 0;

      {
        x++;
      }
    };
  }
}
