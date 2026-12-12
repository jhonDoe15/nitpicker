package threadsafety;

import com.google.errorprone.annotations.Immutable;

class Test {
  {
    new Super<String>() {};
  }
}
