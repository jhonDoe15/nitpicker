package refactorswitch;

/** An enum covered in full: a return switch applies with or without the default. */
final class ReturnEnum {
  int withDefault(Color color) {
    switch (color) {
      case RED -> {
        return 1;
      }
      case GREEN -> {
        return 2;
      }
      case BLUE -> {
        return 3;
      }
      default -> {
        return 0;
      }
    }
  }

  int withoutDefault(Color color) {
    int base = 7;
    switch (color) {
      case RED -> {
        return base;
      }
      case GREEN, BLUE -> {
        return base + 1;
      }
    }
    return -1;
  }

  int qualified(Color color) {
    switch (color) {
      case Color.RED -> {
        return 1;
      }
      case Color.GREEN -> {
        return 2;
      }
      case Color.BLUE -> {
        return 3;
      }
    }
    throw new AssertionError();
  }
}
