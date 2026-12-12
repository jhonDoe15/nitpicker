import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;
import java.util.List;

class Test {
  final Test t = null;
  final List<String> xs = new ArrayList<>();

  final List<String> getXs() {
    return xs;
  }

  @Immutable
  interface ImmutableFunction {
    String apply(String b);
  }

  void test(ImmutableFunction f) {
    test(
        x -> {
          Test t = new Test();
          return t.xs.get(0) + t.getXs().get(0) + t.t.t.xs.get(0);
        });
  }
}
