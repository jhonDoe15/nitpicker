package p;
import java.util.*;
class P {
  static void assertFalse(boolean b) {} static void assertFalse(String m, boolean b) {} static void assertFalse(boolean b, String m) {}
  void a(List<Integer> l, Map<Long, String> m) { assertFalse(l.contains("x")); }
  void b(List<Integer> l, Map<Long, String> m) { assertFalse(m.containsKey("x")); }
  void c(List<Integer> l, Map<Long, String> m) { assertFalse("no", m.containsValue(3)); }
  void d(List<Integer> l, Map<Long, String> m) { assertFalse(l.remove("a")); }
  void e(List<Integer> l, Map<Long, String> m) { assertFalse(l.containsAll(List.of("a"))); }
  void f(List<Integer> l, Set<byte[]> m) { m.contains("a"); m.contains(3); }
  void g(boolean c, String s, Integer i) { Object v = c ? s : i; i.equals(v); v.equals(i); }
}
