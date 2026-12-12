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

  @InlineMe(replacement = "this.fresh(value + 1)")
  public void stale(String value) {}

  public void fresh(String value) {}

  @InlineMe(replacement = "Api.make(count)", imports = "lib.Api")
  public static Api old(int count) {
    return make(count);
  }

  @InlineMe(replacement = "Api.make(0)", imports = "lib.Api")
  public static Api old() {
    return make(0);
  }

  public static Api make(int count) {
    return new Api();
  }
}
