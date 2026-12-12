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
        new ImmutableFunction<>() {
          @Override
          public Integer apply(Integer x) {
            return xs.get(x);
          }

          @SuppressWarnings("Immutable")
          List<Integer> xs = new ArrayList<>();
        });
  }
}
