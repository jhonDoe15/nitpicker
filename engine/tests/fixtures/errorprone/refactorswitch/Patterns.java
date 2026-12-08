package refactorswitch;

/** Pattern labels make an assignment switch exhaustive; a default is not needed. */
final class Patterns {
  sealed interface Shape permits Circle, Square {}

  record Circle(int radius) implements Shape {}

  record Square(int side) implements Shape {}

  int returning(Object value) {
    switch (value) {
      case String text -> {
        return text.length();
      }
      case Integer number -> {
        return number;
      }
      default -> {
        return 0;
      }
    }
  }

  int assigning(Shape shape) {
    int size;
    switch (shape) {
      case Circle circle -> size = circle.radius();
      case Square square -> size = square.side();
    }
    return size;
  }
}
