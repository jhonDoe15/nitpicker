import com.google.errorprone.annotations.Immutable;

abstract class Test {
  @Immutable
  interface ImmutableFunction<A, B> {
    A apply(B b);
  }

  abstract int mutable(int a);

  void test(ImmutableFunction<Integer, Integer> f) {
    // BUG: Diagnostic contains: This lambda implements @Immutable interface 'ImmutableFunction',
    // but accesses instance method(s) 'mutable' on 'Test' which is not @Immutable
    test(x -> mutable(x));
    // BUG: Diagnostic contains: This lambda implements @Immutable interface 'ImmutableFunction',
    // but closes over 'this', which is not @Immutable because 'Test' has field 'this' of type
    // 'Test', the declaration of type 'Test' is not annotated with
    // @com.google.errorprone.annotations.Immutable
    test(x -> this.mutable(x));
  }
}
