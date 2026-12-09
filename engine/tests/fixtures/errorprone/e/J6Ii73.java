

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii73 {
  @InlineMe(
      replacement = "J6Ii73.after(value.doubleValue())",
      imports = {"com.google.foo.Client"})
  public static void before(Long value) {
    after(value.doubleValue());
  }

  public static void after(double value) {
    // do nothing
  }
}
