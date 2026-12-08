package refactorswitch;

/** An enum covered in full needs no default for an assignment switch. */
final class AssignEnum {
  int fullWithoutDefault(Color color) {
    int result;
    switch (color) {
      case RED -> result = 1;
      case GREEN -> result = 2;
      case BLUE -> result = 3;
    }
    return 0;
  }

  int fullWithDefault(Color color) {
    int result = 0;
    switch (color) {
      case RED -> result = 1;
      case GREEN -> result = 2;
      case BLUE -> result = 3;
      default -> result = 4;
    }
    return result;
  }
}
