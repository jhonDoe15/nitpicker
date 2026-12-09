import java.util.function.Supplier;

class Test {
  String test(String mode) {
    return switch (mode) {
      case "random" -> {
        yield "foo";
      }
      default -> throw new IllegalArgumentException();
    };
  }
}
