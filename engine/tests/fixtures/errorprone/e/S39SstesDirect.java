public class S39SstesDirect {
  void log(String s) {}

  void direct(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      case 2:
        log("two");
        log("again");
        break;
      default:
        log("other");
    }
  }

  void withBlock(int day) {
    switch (day) {
      case 1: {
        log("one");
        break;
      }
      case 2: {
        log("two");
        return;
      }
    }
  }

  void onString(String s) {
    switch (s) {
      case "a":
        log("a");
        break;
      case "b":
        log("b");
        break;
      default:
        break;
    }
  }

  @SuppressWarnings("StatementSwitchToExpressionSwitch")
  void suppressed(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
    }
  }
}
