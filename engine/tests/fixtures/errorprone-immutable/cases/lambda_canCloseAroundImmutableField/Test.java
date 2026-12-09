import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;
import java.util.List;

class Test {
  @Immutable
  interface ImmutableFunction<A, B> {
    A apply(B b);
  }

  private final int b = 1;

  void test(ImmutableFunction<Integer, Integer> f) {
    test(x -> b);
    test(x -> this.b);
  }
}
