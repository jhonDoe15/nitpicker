import java.util.function.Supplier;

class Test {
  Supplier<Double> test(String mode) {
    return switch (mode) {
      case "random" -> Math::random;
      default -> throw new IllegalArgumentException();
    };
  }
}
