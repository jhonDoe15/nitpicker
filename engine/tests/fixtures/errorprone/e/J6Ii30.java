

import com.google.errorprone.annotations.InlineMe;
import java.time.Duration;

public class J6Ii30 {
  @Deprecated
  @InlineMe(
      replacement = "this(Duration.ofMillis(value))",
      imports = {"java.time.Duration"})
  protected J6Ii30(int value) {
    this(Duration.ofMillis(value));
  }

  protected J6Ii30(Duration value) {}
}
