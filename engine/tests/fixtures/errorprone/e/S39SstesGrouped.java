public class S39SstesGrouped {
  void log(String s) {}

  void grouped(int day) {
    switch (day) {
      case 1:
      case 2:
        log("low");
        break;
      case 3:
        log("three");
        break;
    }
  }

  void groupedDefault(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      case 2:
      default:
        log("other");
        break;
    }
  }

  void groupedAtEnd(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      case 2:
    }
  }

  void commaLabels(int day) {
    switch (day) {
      case 1, 2:
        log("low");
        break;
      default:
        log("high");
        break;
    }
  }
}
