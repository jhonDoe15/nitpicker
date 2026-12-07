package refactorswitch;

/** Cases that assign different symbols, in different ways, or to array elements. */
final class NearTargets {
  int first;
  int second;

  void differentVariables(int day) {
    switch (day) {
      case 1 -> first = 1;
      default -> second = 2;
    }
  }

  void differentOperators(int day) {
    switch (day) {
      case 1 -> first = 1;
      default -> first += 2;
    }
  }

  void arrayElements(int[] values, int day) {
    switch (day) {
      case 1 -> values[0] = 1;
      default -> values[0] = 2;
    }
  }

  void incrementAndDecrement(int day) {
    switch (day) {
      case 1 -> first++;
      default -> first--;
    }
  }

  void emptyCase(int day) {
    switch (day) {
      case 1 -> {}
      default -> first = 2;
    }
  }

  void callsOnly(int day) {
    switch (day) {
      case 1 -> System.out.print(1);
      default -> System.out.print(2);
    }
  }
}
