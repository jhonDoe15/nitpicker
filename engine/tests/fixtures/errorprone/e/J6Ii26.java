

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii26 {
  @Deprecated
  @InlineMe(
      replacement = "after(value)",
      staticImports = {"com.google.test.Client.after"})
  public static void before(int value) {
    after(value);
  }

  public static void after(int value) {}
}
