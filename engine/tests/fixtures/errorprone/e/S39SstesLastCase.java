public class S39SstesLastCase {
  void log(String s) {}

  void lastWithoutBreak(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      case 2:
        log("two");
    }
  }

  void lastDefaultWithoutBreak(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      default:
        log("other");
    }
  }

  void defaultInTheMiddle(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      default:
        log("other");
        break;
      case 2:
        log("two");
        break;
    }
  }
}
