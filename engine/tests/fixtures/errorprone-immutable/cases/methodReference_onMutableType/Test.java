import com.google.errorprone.annotations.Immutable;
import java.util.HashMap;
import java.util.Map;

abstract class Test {
  @Immutable
  interface ImmutableFunction {
    String apply(String b);
  }

  void test(ImmutableFunction f) {
    Map<String, String> map = new HashMap<>();
    // BUG: Diagnostic contains:
    test(map::get);
  }
}
