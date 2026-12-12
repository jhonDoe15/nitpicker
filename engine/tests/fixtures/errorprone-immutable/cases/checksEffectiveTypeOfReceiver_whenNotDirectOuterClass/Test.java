import com.google.errorprone.annotations.Immutable;
import java.util.function.Function;

@Immutable
abstract class Test implements Function<String, String> {
  @Immutable
  interface ImmutableFunction {
    String apply(String a);
  }

  class A {
    ImmutableFunction asImmutable() {
      return x -> apply(x);
    }
  }
}
