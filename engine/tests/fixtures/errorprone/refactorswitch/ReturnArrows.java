package refactorswitch;

/** Arrow switches whose every case returns: Error Prone offers a return switch. */
final class ReturnArrows {
  int plain(int day) {
    switch (day) {
      case 1 -> {
        return 10;
      }
      case 2 -> {
        return 20;
      }
      default -> {
        return 0;
      }
    }
  }

  int withThrow(int day) {
    switch (day) {
      case 1 -> {
        return 10;
      }
      default -> throw new IllegalStateException();
    }
  }

  String manyStatements(String name) {
    String upper = name.toUpperCase();
    switch (upper) {
      case "A" -> {
        upper.trim();
        return "first";
      }
      case "B", "C" -> {
        return "second";
      }
      default -> {
        return "other";
      }
    }
  }

  int nestedBraces(int day) {
    switch (day) {
      case 1 -> {
        {
          return 1;
        }
      }
      default -> {
        return 2;
      }
    }
  }

  int voidInTheFirstThrowAfter(int day) {
    switch (day) {
      case 0 -> throw new IllegalArgumentException();
      case 1 -> {
        return 1;
      }
      default -> {
        return 2;
      }
    }
  }
}
