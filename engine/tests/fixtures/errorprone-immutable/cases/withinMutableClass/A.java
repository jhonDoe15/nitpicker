import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;
import java.util.List;

class A {
  List<Integer> xs = new ArrayList<>();

  @Immutable
  // BUG: Diagnostic contains: has mutable enclosing instance
  class B {
    int get() {
      return xs.get(0);
    }
  }
}
