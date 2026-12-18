package p;

public class EscapedOperator {
  @lib.d.NonNull String name;

  void m() {
    String text = "plain";
    if (name \u0021= null) {}
  }
}
