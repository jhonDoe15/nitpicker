package shop;

import java.io.StringReader;
import java.util.List;
import lombok.val;

class Bare {
  static int size(List<String> names) {
    val count = names.size();
    return count;
  }

  static void each(List<String> names) {
    for (val name : names) {
      System.out.println(name);
    }
  }

  static int read() throws Exception {
    try (val in = new StringReader("x")) {
      return in.read();
    }
  }
}
