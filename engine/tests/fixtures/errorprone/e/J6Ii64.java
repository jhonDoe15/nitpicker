import com.google.errorprone.annotations.InlineMe;

public final class J6Ii64 {
  @InlineMe(replacement = "this.after(/* isAdmin = */ isAdmin)")
  @Deprecated
  public void before(boolean isAdmin) {
    after(/* isAdmin= */ isAdmin);
  }

  public void after(boolean isAdmin) {}
}
