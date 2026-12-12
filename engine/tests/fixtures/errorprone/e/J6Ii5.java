import com.google.errorprone.annotations.InlineMe;

public final class J6Ii5 {
  @Deprecated
  @InlineMe(replacement = "this.after(paramB, paramA)")
  public void before(String paramA, String paramB) {
    after(paramB, paramA);
  }

  public void after(String paramB, String paramA) {}
}
