package u;

import org.jspecify.annotations.Nullable;

public class Spreads {
  static int open(String path, Object @Nullable ... params) {
    return params.length;
  }

  static int closed(String path, Object... params) {
    return params.length;
  }

  static int elements(String path, @Nullable Object... params) {
    return params.length;
  }

  static int both(String path, @Nullable Object @Nullable ... params) {
    return params.length;
  }

  static int spaced(String path, Object @Nullable... params) {
    return params == null ? 0 : params.length;
  }

  void calls(Object @Nullable [] given) {
    open("p", given);
    open("p", (Object[]) null);
    open("p", null, null);
    closed("p", given);
    closed("p", (Object[]) null);
    elements("p", given);
    elements("p", (Object) null);
    both("p", given);
    both("p", null, null);
    spaced("p", given);
  }
}
