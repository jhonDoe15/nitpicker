package redundantnull;

import org.jspecify.annotations.NullUnmarked;

@NullUnmarked
public class Unmarked {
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
  }
}
