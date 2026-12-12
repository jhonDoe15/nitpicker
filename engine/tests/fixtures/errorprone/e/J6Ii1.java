import com.google.errorprone.annotations.InlineMe;

public final class J6Ii1 {
  @Deprecated
  @InlineMe(replacement = "this.foo2(value)")
  public void foo1(String value) {
    foo2(value);
  }

  public void foo2(String value) {}
}
