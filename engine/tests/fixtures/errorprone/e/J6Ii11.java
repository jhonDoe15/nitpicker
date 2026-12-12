

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii11 {
  @Deprecated
  @InlineMe(
      replacement = "J6Ii11.<T>after()",
      imports = {"com.google.foo.Client"})
  public static <T> T before() {
    return J6Ii11.<T>after();
  }

  public static <T> T after() {
    return (T) null;
  }
}
