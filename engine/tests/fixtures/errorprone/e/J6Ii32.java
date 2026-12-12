import com.google.errorprone.annotations.InlineMe;

public final class J6Ii32 {
  @Deprecated
  @InlineMe(replacement = "this.baz()")
  public J6Ii32 foo() {
    return baz();
  }

  @Deprecated
  @InlineMe(replacement = "this.baz()")
  public J6Ii32 bar() {
    return baz();
  }

  public J6Ii32 baz() {
    return this;
  }
}
