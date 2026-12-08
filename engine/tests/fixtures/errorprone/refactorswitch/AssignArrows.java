package refactorswitch;

/** Arrow switches that assign one variable in every case: Error Prone offers an assignment switch. */
final class AssignArrows {
  int field;

  String plain(int day) {
    String result;
    switch (day) {
      case 1 -> result = "one";
      case 2 -> result = "two";
      default -> result = "many";
    }
    return result;
  }

  String block(int day) {
    String result = "";
    switch (day) {
      case 1 -> {
        result = "one";
      }
      case 2 -> {
        {
          result = "two";
        }
      }
      default -> throw new IllegalStateException();
    }
    return result;
  }

  int compound(int day) {
    int total = 1;
    switch (day) {
      case 1 -> total += 10;
      case 2 -> total += 20;
      default -> total += 30;
    }
    return total;
  }

  void onField(int day) {
    switch (day) {
      case 1 -> this.field = 1;
      case 2 -> this.field = 2;
      default -> this.field = 3;
    }
  }

  void fieldByName(int day) {
    switch (day) {
      case 1 -> this.field = 1;
      default -> field = 2;
    }
  }

  void onElement(int[] values, int day) {
    switch (day) {
      case 1 -> values[0] = 1;
      default -> throw new IllegalStateException();
    }
  }

  void oneAssignmentAmongThrows(int day) {
    int local;
    switch (day) {
      case 1 -> throw new IllegalStateException();
      default -> local = 5;
    }
    field = local;
  }
}
