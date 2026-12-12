import com.google.errorprone.annotations.InlineMe;
import java.time.Duration;

public final class J6Ii17 {
  private Duration deadline = Duration.ofSeconds(5);

  @Deprecated
  @InlineMe(
      replacement = "this.setDeadline(Duration.ofMillis(millis))",
      imports = {"java.time.Duration"})
  public void setDeadline(long millis) {
    setDeadline(Duration.ofMillis(millis));
  }

  public void setDeadline(Duration deadline) {
    this.deadline = deadline;
  }
}
