package appm;

import org.jspecify.annotations.Nullable;

public class NullableQualifiedType {
  void m(java.lang.@Nullable String s) {
    if (s == null) {}
  }
}
