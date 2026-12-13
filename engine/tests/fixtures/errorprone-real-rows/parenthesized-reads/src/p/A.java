package p;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.*;
public class A {
  void a() { List<CountDownLatch> l = new ArrayList<>(); l.add(null); l.remove(0).countDown(); }
  void b() { List<String> l = new ArrayList<>(); l.add("a"); l.remove(0).length(); }
  void c() { List<String> l = new ArrayList<>(); l.add("a"); int n = l.remove(0).length(); }
  void d() { List<String> l = new ArrayList<>(); l.add("a"); Runnable r = () -> l.remove(0); }
  void e() { List<String> l = new ArrayList<>(); l.add("a"); Supplier<String> r = () -> l.remove(0); }
  void f() { List<String> l = new ArrayList<>(); l.add("a"); Consumer<String> r = x -> l.add(x); }
  void g() { List<String> l = new ArrayList<>(); l.add("a"); Runnable r = () -> { l.add("x"); }; }
  void h() { List<String> l = new ArrayList<>(); l.add("a"); Runnable r = () -> (l.remove(0)).length(); }
  void i() { Map<String, List<String>> m = new HashMap<>(); m.put("a", null); m.get("a").size(); }
  void j() { Map<String, String> m = new HashMap<>(); m.put("a", "b"); m.remove("a").length(); }
  void k() { Map<String, String> m = new HashMap<>(); m.put("a", "b"); String s = m.remove("a"); }
  void l() { Set<String> m = new HashSet<>(); m.add("a"); boolean s = m.add("a") && m.add("b"); }
  void m() { Set<String> m = new HashSet<>(); m.add("a"); if (m.add("a")) { } }
  void n() { Deque<String> m = new ArrayDeque<>(); m.push("a"); m.pop().length(); }
  void o() { List<int[]> m = new ArrayList<>(); m.add(null); int n = m.remove(0).length; }
  void p() { List<String> m = new ArrayList<>(); m.add("a"); m.remove(0).length(); m.size(); }
  void q() { List<String> m = new ArrayList<>(); m.add("a"); String s = (m.remove(0)); }
  void r() { List<String> m = new ArrayList<>(); m.add("a"); Object s = (Object) m.remove(0); }
  void s() { List<String> m = new ArrayList<>(); m.add("a"); foo(m.remove(0)); }
  void t() { List<String> m = new ArrayList<>(); m.add("a"); m.remove(0).toString().length(); }
  void u() { List<String> m = new ArrayList<>(); m.add("a"); synchronized (m.remove(0)) { } }
  void v() { List<String> m = new ArrayList<>(); m.add("a"); for (char c : m.remove(0).toCharArray()) { } }
  void x() { List<String> m = new ArrayList<>(); m.add("a"); Runnable r = () -> m.add("b"); r.run(); }
  void y() { Callable<Boolean> c = null; List<String> m = new ArrayList<>(); Callable<Boolean> cc = () -> m.add("b"); }
  void z() { List<String> m = new ArrayList<>(); BiFunction<String, String, Boolean> cc = (a, b) -> m.add(a); }
  void foo(Object o) {}
  interface Callable<V> { V call(); }
}
