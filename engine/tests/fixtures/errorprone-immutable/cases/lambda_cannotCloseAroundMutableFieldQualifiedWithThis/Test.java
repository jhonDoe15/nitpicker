import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;
import java.util.List;

class Test {
  @Immutable
  interface ImmutableFunction<A, B> {
    A apply(B b);
  }

  private int b = 1;

  void test(ImmutableFunction<Integer, Integer> f) {
    // BUG: Diagnostic contains:
    test(x -> this.b);
  }
}
