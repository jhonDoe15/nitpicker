package appm;

import org.jspecify.annotations.Nullable;

public class NullableVarargs {
  void m(@Nullable String... args) {
    if (args == null) {}
  }
}
