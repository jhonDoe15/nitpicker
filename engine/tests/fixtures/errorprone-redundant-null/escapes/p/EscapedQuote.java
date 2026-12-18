package p;

public class EscapedQuote {
  @lib.d.NonNull String name;

  void m() {
    String text = "a\u0022 + \u0022b";
    if (name == null) {}
  }
}
