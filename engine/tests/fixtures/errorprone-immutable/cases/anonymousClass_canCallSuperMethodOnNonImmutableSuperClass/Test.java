import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;
import java.util.List;

class Test {
  interface Function<A, B> {
    default void foo() {}
  }

  @Immutable
  interface ImmutableFunction<A, B> extends Function<A, B> {
    A apply(B b);
  }

  void test(ImmutableFunction<Integer, Integer> f) {
    test(
        new ImmutableFunction<>() {
          @Override
          public Integer apply(Integer x) {
            foo();
            return 0;
          }
        });
  }
}
