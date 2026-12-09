package shop;

import java.util.List;
import lombok.val;

class Kept {
  static int size(List<String> names) {
    final val count = names.size();
    @SuppressWarnings("unused") val unused = names.isEmpty();
    for (final val name : names) {
      System.out.println(name);
    }
    return count;
  }
}
