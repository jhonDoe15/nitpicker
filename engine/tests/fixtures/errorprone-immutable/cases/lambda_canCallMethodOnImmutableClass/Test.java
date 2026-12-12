import com.google.errorprone.annotations.Immutable;

@Immutable
abstract class Test {
  @Immutable
  interface ImmutableFunction<A, B> {
    A apply(B b);
  }

  abstract int mutable(int a);

  void test(ImmutableFunction<Integer, Integer> f) {
    test(x -> mutable(x));
    test(x -> this.mutable(x));
  }
}
