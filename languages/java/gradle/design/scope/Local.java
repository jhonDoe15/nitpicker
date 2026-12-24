package nitpicker.designfacts.scope;

import nitpicker.designfacts.model.Ty;

public final class Local {
  record Origin(int param, int classDepth) {}

  public final String key;
  public final int param;
  final Origin origin;
  private Ty ty;

  Local(String key, Ty ty, Origin origin) {
    this.key = key;
    this.ty = ty;
    this.param = origin.param();
    this.origin = origin;
  }

  public Ty ty() {
    return ty;
  }

  void forgetType() {
    this.ty = Ty.UNKNOWN;
  }
}
