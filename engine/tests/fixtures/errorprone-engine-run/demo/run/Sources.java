package demo.run;

import java.util.stream.Stream;
import org.junit.jupiter.params.provider.MethodSource;

class Sources {
  @MethodSource("first")
  @MethodSource("second")
  void repeated(String value) {}

  @MethodSource("third")
  void single(String value) {}

  private static Stream<String> first() {
    return Stream.of("a");
  }

  private static Stream<String> second() {
    return Stream.of("b");
  }

  private static Stream<String> third() {
    return Stream.of("c");
  }
}
