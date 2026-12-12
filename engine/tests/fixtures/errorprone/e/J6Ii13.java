

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii13 {
  @Deprecated
  @InlineMe(
      replacement = "J6Ii13.<V>after()",
      imports = {"com.google.foo.Client"})
  public static <K, V> V before() {
    return J6Ii13.<V>after();
  }

  public static <V> V after() {
    return null;
  }
}
