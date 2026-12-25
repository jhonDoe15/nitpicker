package v;

import java.util.List;
import java.util.Set;
import lib.Gone;

class Choices {
  void choose(boolean first, List<Gone> list, Set<Gone> set) {
    for (var x : first ? list : set) {}
  }
}
