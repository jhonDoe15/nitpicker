package p;

public class CharEscape {
  @lib.d.NonNull String name;

  boolean m(char c) {
    if (name != null) {}
    return c == '\u00EB' || c == '\uuu00e9';
  }
}
