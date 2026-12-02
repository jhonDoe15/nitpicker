public class S39SstesLabel {
  void log(String s) {}

  void labelled(int day) {
    outer:
    switch (day) {
      case 1:
        log("one");
        break outer;
      default:
        log("other");
        break;
    }
  }

  void insideIf(boolean b, int day) {
    if (b)
      switch (day) {
        case 1:
          log("one");
          break;
        default:
          break;
      }
  }

  void insideLoop(int[] days) {
    for (int day : days) {
      switch (day) {
        case 1:
          log("one");
          continue;
        default:
          log("other");
          break;
      }
    }
  }
}
