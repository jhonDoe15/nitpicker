package app;

public class MarkedMethod {
  @org.jspecify.annotations.NullMarked
  void m(String p) {
    if (p == null) {}
  }
}
