

import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.InlineMe;

public final class J6Ii82 {
  @InlineMe(
      replacement = "new J6Ii82(a, b)",
      imports = {"com.google.foo.Client"})
  @Deprecated
  public static J6Ii82 create(String a, ImmutableList<String> b) {
    return new J6Ii82(a, b);
  }

  public J6Ii82(String a, ImmutableList<String> b) {}
}
