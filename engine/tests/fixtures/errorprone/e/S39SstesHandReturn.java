public class S39SstesHandReturn {
  void log(String s) {}

  int returnSwitch(int day) {
    switch (day) {
      case 1:
        return 10;
      case 2:
        log("two");
        return 20;
      default:
        return 0;
    }
  }

  void returnOrThrow(int day) {
    switch (day) {
      case 1:
        return;
      default:
        throw new IllegalStateException();
    }
  }
}
