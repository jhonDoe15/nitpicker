import com.google.errorprone.annotations.Immutable;
import java.util.Set;

abstract class Test {
  @Immutable
  interface ImmutableBiConsumer {
    void accept(Set<String> xs, String x);
  }

  void test(ImmutableBiConsumer c) {
    test(Set::add);
  }
}
