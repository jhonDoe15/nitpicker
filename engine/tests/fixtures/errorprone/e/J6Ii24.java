

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii24 {
  @Deprecated
  @InlineMe(
      replacement = "J6Ii24.after(value)",
      imports = {"com.google.test.Client"})
  public static void before(int value) {
    after(value);
  }

  public static void after(int value) {}
}
