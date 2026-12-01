package nfs;

class OldSwitch {
  void log(String s) {}

  void pick(int day) {
    switch (day) {
      case 1:
        log("one");
        break;
      default:
        break;
    }
  }
}
