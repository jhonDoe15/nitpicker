import com.google.common.collect.Lists;
import com.google.errorprone.annotations.Immutable;

abstract class Test {
  @Immutable
  interface ImmutableProvider {
    Object get();
  }

  void test(ImmutableProvider f) {
    test(Lists::newArrayList);
  }
}
