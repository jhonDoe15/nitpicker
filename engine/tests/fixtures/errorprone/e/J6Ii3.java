import com.google.errorprone.annotations.InlineMe;

public final class J6Ii3 {
  @Deprecated
  @InlineMe(replacement = "this.after(foo)")
  public String before(String foo) {
    return after(foo);
  }

  public String after(String foo) {
    return "frobber";
  }
}
