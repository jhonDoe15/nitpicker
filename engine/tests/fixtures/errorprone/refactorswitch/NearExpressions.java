package refactorswitch;

/** Switch expressions: only the option that simplifies them reports, and it is off. */
final class NearExpressions {
  int yields(int day) {
    return switch (day) {
      case 1 -> {
        yield 1;
      }
      default -> {
        {
          yield 2;
        }
      }
    };
  }

  int bare(Color color) {
    return switch (color) {
      case RED -> 1;
      case GREEN -> 2;
      case BLUE -> 3;
      default -> 4;
    };
  }
}
