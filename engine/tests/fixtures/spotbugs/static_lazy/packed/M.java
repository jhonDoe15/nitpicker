package packed;
import java.lang.reflect.Method;
import java.util.*;
public class M { static Method m, v; static Object o; static String[] ss; static List<String> l;
  static Object a(Object e) throws Exception { if (m == null) { m = Object.class.getMethod("a"); v = m.getReturnType().getMethod("v"); } return v.invoke(m.invoke(e)); }
  static Object b(Object e) throws Exception { if (m == null) { m = Object.class.getMethod("a", (Class[]) null); } return v.invoke(m.invoke(e)); }
  static Object c(Object e) throws Exception { if (o == null) { o = String.format("a", 1); } return o.hashCode(); }
  static Object d(Object e) throws Exception { if (o == null) { o = String.format("a", (Object[]) ss); } return o.hashCode(); }
  static Object f(Object e) throws Exception { if (l == null) { l = Arrays.asList("a"); } return l.size(); }
  static Object g(Object e) throws Exception { if (l == null) { l = Arrays.asList(ss); } return l.size(); }
  static Object h(Object e) throws Exception { if (l == null) { l = List.of("a"); } return l.size(); }
  static class X extends java.util.concurrent.atomic.AtomicLong { X(double d) {} }
  static class Y { Y(String... d) {} }
  static X x; static Object k; static Y y;
  static void i() { if (k == null || x != null) { return; } long s = System.nanoTime(); for (int i = 0; i < 100; i++) { r(); } long t = System.nanoTime(); x = new X((t - s) / 100.0); System.out.println(x); }
  static void r() {}
  static Object j() { if (y == null) y = new Y("a"); return y.hashCode(); }
}
