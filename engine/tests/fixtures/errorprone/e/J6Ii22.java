import com.google.errorprone.annotations.InlineMe;

public final class J6Ii22 {
  private long deadline = 5000;

  @Deprecated
  @InlineMe(replacement = "this.millis(millis)")
  public void setDeadline(long millis) {
    millis(millis);
  }

  public void millis(long millis) {
    this.deadline = millis;
  }
}
