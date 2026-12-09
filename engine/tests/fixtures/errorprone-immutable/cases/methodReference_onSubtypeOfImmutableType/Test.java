import com.google.errorprone.annotations.Immutable;
import java.util.HashMap;
import java.util.Map;

abstract class Test {
  @Immutable
  interface ImmutableFunction {
    String apply(String b);
  }

  interface SubFunction extends ImmutableFunction {}

  void test(ImmutableFunction f) {
    SubFunction sf = null;
    test(sf::apply);
  }
}
