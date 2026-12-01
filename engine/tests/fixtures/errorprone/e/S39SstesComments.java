public class S39SstesComments {
  void log(String s) {}

  void commentAfterBrace(int day) {
    switch (day) { // pick a day
      case 1:
        log("one");
        break;
      default:
        break;
    }
  }

  void commentsBetweenCases(int day) {
    switch (day) {
      // the first day
      case 1:
        log("one"); // say it
        break; // done
      /* the rest */
      default:
        break;
    }
  }

  void longSelector(java.util.List<String> names, int first, int second) {
    switch (names.get(first).length() + names.get(second).length() + first * second + second * first) {
      case 1:
        log("one");
        break;
      default:
        break;
    }
  }
}
