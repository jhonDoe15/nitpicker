package refactorswitch;

import java.util.List;

/** A switch inside a loop or a lambda: a return or an assignment switch still applies. */
final class Loops {
  int inLoop(List<Integer> days) {
    int total = 0;
    for (int day : days) {
      switch (day) {
        case 1 -> total += 1;
        default -> total += 2;
      }
    }
    return total;
  }

  java.util.function.IntUnaryOperator inLambda() {
    return day -> {
      switch (day) {
        case 1 -> {
          return 10;
        }
        default -> {
          return 20;
        }
      }
    };
  }

  int loopAfterTheSwitch(int day) {
    int out = 0;
    switch (day) {
      case 1 -> out = 1;
      default -> out = 2;
    }
    for (int i = 0; i < 3; i++) {
      if (i == day) {
        continue;
      }
      out++;
    }
    return out;
  }
}
