package refactorswitch;

/** Cases of different shapes: neither a return switch nor an assignment switch. */
final class NearMixed {
  int out;

  int returnAndAssign(int day) {
    switch (day) {
      case 1 -> {
        return 1;
      }
      default -> out = 2;
    }
    return out;
  }

  void callAndAssign(int day) {
    switch (day) {
      case 1 -> System.exit(1);
      default -> out = 2;
    }
  }

  void sideEffect(int day) {
    switch (day) {
      case 1 -> {
        out++;
        out = 1;
      }
      default -> out = 2;
    }
  }

  int returnAfterTwoStatementsThenVoid(int day) {
    switch (day) {
      case 1 -> {
        out = 1;
      }
      default -> {
        return 2;
      }
    }
    return 3;
  }
}
