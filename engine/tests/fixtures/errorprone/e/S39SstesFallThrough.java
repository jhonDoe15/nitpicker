public class S39SstesFallThrough {
  void log(String s) {}

  void fallsThrough(int day) {
    switch (day) {
      case 1:
        log("one");
      case 2:
        log("two");
        break;
    }
  }

  void defaultFallsThrough(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      default:
        log("other");
      case 2:
        log("two");
        break;
    }
  }

  void arrowsAlready(int day) {
    switch (day) {
      case 1 -> log("one");
      default -> log("other");
    }
  }
}
