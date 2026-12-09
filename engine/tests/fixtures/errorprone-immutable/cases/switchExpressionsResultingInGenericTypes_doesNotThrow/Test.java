import java.util.Optional;
import java.util.function.Supplier;

class Test {
  Supplier<Optional<String>> test(Kind kind) {
    return switch (kind) {
      case A -> Optional::empty;
      case B -> () -> Optional.of("");
    };
  }
}
