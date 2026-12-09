import com.google.errorprone.annotations.InlineMe;
import java.time.Duration;

public final class J6Ii34 {
  @Deprecated
  @InlineMe(
      replacement = "this.setTimeout(Duration.ZERO)",
      imports = {"java.time.Duration"})
  public void clearTimeout() {
    setTimeout(Duration.ZERO);
  }

  public void setTimeout(Duration timeout) {}
}
