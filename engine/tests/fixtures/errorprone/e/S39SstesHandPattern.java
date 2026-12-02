public class S39SstesHandPattern {
  void log(String s) {}

  void patterns(Object o) {
    switch (o) {
      case String s:
        log(s);
        break;
      case Integer i:
        log("int");
        break;
      default:
        break;
    }
  }

  void nullLabel(String s) {
    switch (s) {
      case null:
        log("null");
        break;
      case "a":
        log("a");
        break;
      default:
        break;
    }
  }
}
