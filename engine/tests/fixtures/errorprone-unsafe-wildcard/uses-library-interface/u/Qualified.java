package u;
import java.util.*;
class Qualified {
  void m() {
    Impl i = lib3.Prov.get(Impl.class);
    List<String> l = new ArrayList<>();
    Object o = lib3.Prov.make(null);
    var b = lib3.Prov.<Integer>make(null);
  }
}
