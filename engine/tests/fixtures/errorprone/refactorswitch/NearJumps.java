package refactorswitch;

/** A `break` or a `continue` that leaves the switch, a `return` without a value, and cases that only throw. */
final class NearJumps {
  int out;

  int breakOut(int day) {
    switch (day) {
      case 1 -> {
        if (day > 0) {
          break;
        }
        return 1;
      }
      default -> {
        return 2;
      }
    }
    return 3;
  }

  void continueOut(int[] days) {
    for (int day : days) {
      switch (day) {
        case 1 -> out = 1;
        default -> {
          out = 2;
          continue;
        }
      }
    }
  }

  void continueOutOfALoop(int[] days) {
    for (int day : days) {
      switch (day) {
        case 1 -> {
          continue;
        }
        default -> out = 2;
      }
    }
  }

  void returnsNothing(int day) {
    switch (day) {
      case 1 -> {
        return;
      }
      default -> {
        return;
      }
    }
  }

  void onlyThrows(int day) {
    switch (day) {
      case 1 -> throw new IllegalStateException();
      default -> throw new IllegalArgumentException();
    }
  }

  void emptySwitch(int day) {
    switch (day) {
    }
  }
}
