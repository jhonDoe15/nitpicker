package appm;

import org.jspecify.annotations.Nullable;

public class TwoOverloads {
  @Nullable String pick(int a) {
    return null;
  }

  String pick(String a) {
    return "";
  }

  void m(int i) {
    if (pick(i) == null) {}
  }
}
