package v;

import java.util.List;
import lib.Gone;

class BoundedLoops {
  void loops(List<? extends Gone> upper, List<? super Gone> lower, List<List<? extends Gone>> lists) {
    for (var x : upper) {}
    for (var x : lower) {}
    for (var x : lists) {}
  }
}
