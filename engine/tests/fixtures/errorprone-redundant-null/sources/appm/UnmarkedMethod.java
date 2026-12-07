package appm;

public class UnmarkedMethod {
  @org.jspecify.annotations.NullUnmarked
  void m(String p) {
    if (p == null) {}
  }
}
