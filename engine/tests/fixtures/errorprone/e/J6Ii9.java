

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii9 {
  @Deprecated
  @InlineMe(
      replacement = "J6Ii9.after()",
      imports = {"com.google.foo.Client"})
  public static <T> T before() {
    return after();
  }

  public static <T> T after() {
    return (T) null;
  }
}
