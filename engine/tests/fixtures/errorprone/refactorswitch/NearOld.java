package refactorswitch;

/** Switches with a colon, which this check does not read. */
final class NearOld {
  int out;

  int returning(int day) {
    switch (day) {
      case 1:
        return 1;
      default:
        return 2;
    }
  }

  void assigning(int day) {
    switch (day) {
      case 1:
        out = 1;
        break;
      default:
        out = 2;
    }
  }

  int fallsThrough(int day) {
    switch (day) {
      case 1:
        out = 1;
      case 2:
        return 2;
      default:
        return 3;
    }
  }
}
