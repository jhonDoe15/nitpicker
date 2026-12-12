package u;
import static lib3.Prov.*;
import java.util.*;
class OnDemand {
  void m() {
    Object o = make(null);
    Map<String, List<Integer>> map = new HashMap<>();
    map.get("a");
  }
}
