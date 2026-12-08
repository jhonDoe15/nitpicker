package refactorswitch;

/** Comments between the cases and in them. */
final class Comments {
  int returning(int day) {
    switch (day) {
      // one
      case 1 -> {
        // before
        return 1; // after
      }
      /* two */
      case 2 -> {
        return 2;
      }
      default -> {
        return 0;
      }
    }
  }

  void assigning(int day) {
    int out;
    switch (day) {
      // one
      case 1 -> out = 1; // after
      /* two */
      case 2 -> out = 2;
      default -> out = 0;
    }
    System.out.println(out);
  }

  int deadCode(int day) {
    switch (day) {
      case 1 -> {
        return 1;
      }
      default -> {
        return 2;
      }
    }
    // LINT.IfChange
  }
}
