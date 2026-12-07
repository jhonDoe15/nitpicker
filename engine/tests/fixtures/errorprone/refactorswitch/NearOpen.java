package refactorswitch;

/** Switches that are not exhaustive, so neither rewrite applies. */
final class NearOpen {
  int out;

  void assignWithoutDefault(int day) {
    switch (day) {
      case 1 -> out = 1;
      case 2 -> out = 2;
    }
  }

  int returnWithoutDefault(int day) {
    switch (day) {
      case 1 -> {
        return 1;
      }
      case 2 -> {
        return 2;
      }
    }
    return 0;
  }

  int partialEnum(Color color) {
    switch (color) {
      case RED -> {
        return 1;
      }
      case GREEN -> {
        return 2;
      }
    }
    return 0;
  }

  void partialEnumAssign(Color color) {
    switch (color) {
      case RED -> out = 1;
      case GREEN -> out = 2;
    }
  }

  int onStrings(String name) {
    switch (name) {
      case "a" -> {
        return 1;
      }
      case "b" -> {
        return 2;
      }
    }
    return 0;
  }
}
