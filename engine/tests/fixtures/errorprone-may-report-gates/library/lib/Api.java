package lib;

import com.google.errorprone.annotations.InlineMe;

public class Api {
  @InlineMe(replacement = "new Api()")
  @Deprecated
  public Api(int unused) {}

  public Api() {}

  @InlineMe(replacement = "this.fresh()")
  @Deprecated
  public void stale() {}

  public void fresh() {}
}
