package bound;

public class Reader {
  private int fallback;
  private Box box;

  public int afterFieldReturn(Object given, boolean plain) {
    if (plain) {
      return this.fallback;
    }
    return given instanceof Box found ? found.size() : 0;
  }

  public int shadowsField(Object given, boolean plain) {
    if (plain) {
      return this.fallback;
    }
    return given instanceof Box box ? box.size() : 0;
  }
}
