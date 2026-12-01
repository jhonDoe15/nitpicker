public class S39SstesHandLocal {
  void log(String s) {}

  void declares(int day) {
    switch (day) {
      case 1:
        String name = "one";
        log(name);
        break;
      default:
        break;
    }
  }

  void declaresInBlock(int day) {
    switch (day) {
      case 1: {
        int twice = day * 2;
        log("" + twice);
        break;
      }
      default:
        break;
    }
  }
}
