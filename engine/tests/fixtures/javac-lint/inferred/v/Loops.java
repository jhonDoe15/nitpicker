package v;

import java.util.List;
import java.util.Map;
import lib.Gone;
import lib.Old;

class Loops {
  void loops(List<Gone> gone, Map<Old, Gone> entries, Gone[] array, List<String> texts) {
    for (var x : gone) {}
    for (Gone x : gone) {}
    for (var x : entries.entrySet()) {}
    for (var x : array) {}
    for (
        var x : gone) {}
    for (var x : texts) {}
    var first = gone.get(0);
  }
}
