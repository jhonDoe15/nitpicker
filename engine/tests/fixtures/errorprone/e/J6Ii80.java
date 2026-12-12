

import com.google.errorprone.annotations.InlineMe;

public final class J6Ii80 {
  @Deprecated
  @InlineMe(replacement = "this.instanceAfter()")
  public void instanceBefore() {
    instanceAfter();
  }

  public void instanceAfter() {}
}
