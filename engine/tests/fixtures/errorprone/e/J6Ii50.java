import com.google.errorprone.annotations.InlineMe;

public final class J6Ii50 {
  @Deprecated
  @InlineMe(replacement = "this.after(first, inputs)")
  public void before(int first, int... inputs) {
    after(first, inputs);
  }

  public void after(int first, int... inputs) {}
}
