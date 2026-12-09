

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii71 {
  @InlineMe(
      replacement = "J6Ii71.execute2(format, args)",
      imports = {"com.google.foo.Client"})
  public static void execute1(String format, Object... args) {
    execute2(format, args);
  }

  public static void execute2(String format, Object... args) {
    // do nothing
  }
}
