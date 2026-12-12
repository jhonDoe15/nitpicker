

import com.google.errorprone.annotations.InlineMe;
import java.time.Duration;

public class J6Ii28 {
  @Deprecated
  @InlineMe(
      replacement = "this.after(Duration.ofMillis(value))",
      imports = {"java.time.Duration"})
  protected final void before(int value) {
    after(Duration.ofMillis(value));
  }

  protected void after(Duration value) {}
}
