import com.google.errorprone.annotations.Immutable;
import java.util.List;

class Supp {
  @Immutable
  interface Fn { int f(); }

  int counter;

  @SuppressWarnings("Immutable")
  void quiet() {
    Fn a = () -> counter;
  }

  @SuppressWarnings("all")
  static class AllQuiet implements Fn {
    int x;
    public int f() { return x; }
  }

  @Immutable
  @SuppressWarnings("Immutable")
  static class Q { int y; }

  @Immutable
  static class Partly {
    @SuppressWarnings("Immutable") int y;
    int z;
    final List<String> w = null;
  }
}
