package h;

import org.jspecify.annotations.NonNull;
import org.jspecify.annotations.Nullable;

class Spread {
  class In {}

  void m(@Nullable Spread.In @NonNull ... values) {}
}
