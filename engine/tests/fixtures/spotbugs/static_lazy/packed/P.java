package packed;
import java.lang.reflect.Method;
import java.util.*;
class P { static Method m; static Object p;
  private static void a() throws Exception { if (m == null) { m = String.class.getDeclaredMethod("n", Class.class); m.setAccessible(true); } }
  static void b() throws Exception { if (m == null) { m = String.class.getDeclaredMethod("n", Class.class); m.setAccessible(true); } }
  protected static void c() throws Exception { if (m == null) { m = String.class.getDeclaredMethod("n", Class.class); m.setAccessible(true); p = new Object(); } }
  static Runnable d = () -> { if (p == null) { p = new Object(); p.toString(); } };
  static class Q { static List<String> l;
    private static void e() { if (l == null) { l = new ArrayList<>(); l.add("a"); } }
    static void f() { if (l == null) { l = new ArrayList<>(); l.add("a"); } }
    private void g() { if (l == null) { l = new ArrayList<>(); l.add("a"); } }
    static Runnable h = () -> { if (l == null) { l = new ArrayList<>(); l.add("a"); } };
  }
  static class R { static volatile int z; static List<String> l; static Object o;
    private static void i() { if (l == null) { l = new ArrayList<>(); l.add("a"); } }
    private static void j() { if (o == null) { o = new Object(); } }
    private static void k() { if (o == null) { o = new Object(); o.toString(); } }
  }
}
