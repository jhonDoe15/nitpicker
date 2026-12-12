import com.google.errorprone.annotations.InlineMe;

public final class J6Ii48 {
  @Deprecated
  @InlineMe(replacement = "this.after(inputs)")
  public void before(int... inputs) {
    after(inputs);
  }

  public void after(int... inputs) {}

  @Deprecated
  @InlineMe(replacement = "this.after(inputs)")
  public void extraBefore(int first, int... inputs) {
    after(inputs);
  }

  @Deprecated
  @InlineMe(replacement = "this.after(first)")
  public void ignoreVarargs(int first, int... inputs) {
    after(first);
  }
}
