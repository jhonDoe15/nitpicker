import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.ArrayList;

abstract class Test {
  interface ImmutableProvider<@ImmutableTypeParameter T> {
    T get();
  }

  void test(ImmutableProvider<?> f) {
    // BUG: Diagnostic contains:
    test(() -> new ArrayList<>());
  }
}
