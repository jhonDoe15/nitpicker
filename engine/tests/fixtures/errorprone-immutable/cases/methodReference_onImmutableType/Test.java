import com.google.common.collect.ImmutableMap;
import com.google.errorprone.annotations.Immutable;

abstract class Test {
  @Immutable
  interface ImmutableFunction {
    String apply(String b);
  }

  void test(ImmutableFunction f) {
    ImmutableMap<String, String> map = ImmutableMap.of();
    test(map::get);
  }
}
