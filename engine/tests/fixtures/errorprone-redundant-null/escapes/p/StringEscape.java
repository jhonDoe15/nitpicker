package p;

public class StringEscape {
  @lib.d.NonNull String name;

  void m() {
    String path = "\u00e1/b/C.class";
    if (name == null) {}
    if (path != null) {}
  }
}
