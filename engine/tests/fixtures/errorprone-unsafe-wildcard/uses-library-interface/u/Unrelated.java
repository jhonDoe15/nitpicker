package u;
import java.util.*;
class Unrelated {
  Object get(Object key) { return key; }
  void m(Map<String, Integer> map, Optional<String> s) {
    List<Integer> l = new ArrayList<>();
    Object o = map.get(null);
    String v = s.get();
    List<String> one = Collections.singletonList(null);
    Object x = get(null);
    new lib3.Holder<Integer>().open();
  }
}
