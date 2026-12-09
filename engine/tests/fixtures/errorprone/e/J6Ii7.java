import com.google.errorprone.annotations.InlineMe;

public final class J6Ii7 {
  @Deprecated
  @InlineMe(replacement = "this.after()")
  public String before() {
    return after();
  }

  public String after() {
    return "frobber";
  }
}
