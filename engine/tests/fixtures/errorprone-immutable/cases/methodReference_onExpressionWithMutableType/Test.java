import com.google.common.collect.Maps;
import com.google.errorprone.annotations.Immutable;

abstract class Test {
  @Immutable
  interface ImmutableFunction {
    String apply(String b);
  }

  void test(ImmutableFunction f) {
    // BUG: Diagnostic contains:
    test(Maps.<String, String>newHashMap()::get);
  }
}
