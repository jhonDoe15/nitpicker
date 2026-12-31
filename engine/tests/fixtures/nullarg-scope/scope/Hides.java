package scope;

import com.google.common.nullargscope.Hidden;

public final class Hides {
  private Hides() {}

  static Object make() {
    return new Hidden(null);
  }
}
