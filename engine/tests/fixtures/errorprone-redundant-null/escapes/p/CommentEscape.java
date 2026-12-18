package p;

public class CommentEscape {
  @lib.d.NonNull String name;

  // caf\u00e9 is a word, not a token
  void m() {
    /* na\u00efve */
    if (name == null) {}
    String text = """
        r\u00e9sum\u00e9
        """;
    if (text == null) {}
  }
}
