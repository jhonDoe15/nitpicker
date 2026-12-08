package redundantnull.plain;

public class Plain {
  String field = "";

  String result() {
    return "";
  }

  void compare(String parameter) {
    String local = "x";
    if (field == null) {}
    if (parameter == null) {}
    if (result() == null) {}
    if (local == null) {}
    if (new Object() == null) {}
  }
}
