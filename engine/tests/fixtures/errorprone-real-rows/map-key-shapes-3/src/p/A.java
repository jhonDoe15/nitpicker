package p;
import java.util.*;
import org.jspecify.annotations.Nullable;
public class A {
  @Nullable Object fld;
  static class N { @Nullable Object g; @Nullable N next; }
  void f(Map<String, N> m, Map<String, @Nullable N> mn, String k, int i, List<String> keys, Map<Integer, N> mi) {
    if (m.get(k).g != null) m.get(k).g.toString();
    if (m.get("a").g != null) m.get("a").g.toString();
    if (m.get(k.trim()).g != null) m.get(k.trim()).g.toString();
    if (mn.get(k) != null) mn.get(k).g.toString();
    if (mn.get(k) != null && mn.get(k).g != null) mn.get(k).g.toString();
    if (mn.get("a") != null && mn.get("a").g != null) mn.get("a").g.toString();
    if (m.get(k).next != null) m.get(k).next.g.toString();
    if (m.get("a").next != null) m.get("a").next.toString();
    if (m.get(this.fld) != null) m.get(this.fld).g.toString();
    if (mi.get(i).g != null) mi.get(i).g.toString();
    if (mi.get(1).g != null) mi.get(1).g.toString();
    for (String key : keys) { if (m.get(key).g != null) m.get(key).g.toString(); }
    if (m.get(k).g != null) { m.get(k).g.toString(); }
    N n = m.get(k); if (n.g != null) n.g.toString();
    if (m.get(k).g == null) return; m.get(k).g.toString();
    if (m.get(this.toString()).g != null) m.get(this.toString()).g.toString();
    final String kk = k;
    if (m.get(kk).g != null) m.get(kk).g.toString();
    if (m.containsKey(k)) m.get(k).g.toString();
    if (m.get(k) != null) m.get(k).g.toString();
  }
}
