package q;

public class UsesLabels {
  void m(Labels labels) {
    if (labels.accented == null) {}
    if (labels.name == null) {}
    String name = labels.plain();
    if (name == null) {}
  }
}
