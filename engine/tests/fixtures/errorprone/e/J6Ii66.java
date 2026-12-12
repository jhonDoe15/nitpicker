import com.google.errorprone.annotations.InlineMe;

public final class J6Ii66 {
  @InlineMe(replacement = "this.after(/* foo= */ isAdmin)")
  @Deprecated
  public boolean before(boolean isAdmin) {
    return after(/* foo= */ isAdmin);
  }

  public boolean after(boolean isAdmin) {
    return isAdmin;
  }
}
