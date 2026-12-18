package q;

public class UsesQuoted {
  void m(Quoted quoted) {
    if (quoted.text == null) {}
    if (quoted.name == null) {}
  }
}
