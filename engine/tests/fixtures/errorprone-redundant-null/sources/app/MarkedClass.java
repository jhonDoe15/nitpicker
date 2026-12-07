package app;

@org.jspecify.annotations.NullMarked
public class MarkedClass {
  void m(String p) {
    if (p == null) {}
  }
}
