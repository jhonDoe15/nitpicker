import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;
import java.util.List;

class Test {
  @Immutable
  interface ImmutableFunction<A, B> {
    A apply(B b);
  }

  void test(ImmutableFunction<Integer, Integer> f) {
    test(
        x -> {
          List<Integer> xs = new ArrayList<>();
          return xs.get(x);
        });
  }
}
