public class S39SstesEnumCovered {
  enum Color {
    RED,
    GREEN
  }

  void log(String s) {}

  void everyConstantAndDefault(Color c) {
    switch (c) {
      case RED:
        log("red");
        break;
      case GREEN:
        log("green");
        break;
      default:
        log("other");
        break;
    }
  }

  void someConstantsAndDefault(Color c) {
    switch (c) {
      case RED:
        log("red");
        break;
      default:
        log("other");
        break;
    }
  }

  void everyConstantNoDefault(Color c) {
    switch (c) {
      case RED:
        log("red");
        break;
      case GREEN:
        log("green");
        break;
    }
  }

  void groupedConstantsAndDefault(Color c) {
    switch (c) {
      case RED:
        log("red");
        break;
      case GREEN:
        log("green");
        break;
      default:
        break;
    }
  }
}
