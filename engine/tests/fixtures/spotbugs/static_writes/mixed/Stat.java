package mixed;
import java.util.*;
public class Stat { static int n; static String s; private static Object o; static final List<String> L = new ArrayList<>(); static int[] arr = new int[3]; static volatile int v; public static Stat inst; private int own; static long lg; private static boolean on;
    void a01() { n = 1; }
    void a02() { n++; }
    void a03() { s = "a"; }
    public void a04() { o = new Object(); }
    private void a05() { n = 2; }
    protected void a06() { n = 2; }
    synchronized void a07() { n = 2; }
    void a08() { synchronized (Stat.class) { n = 2; } }
    void a09() { s = null; }
    void a10() { o = null; }
    static void a11() { n = 3; }
    void a12() { arr[0] = 1; }
    void a13() { v = 1; }
    void a14() { Other.x = 1; }
    void a15() { Runnable r = () -> n = 4; r.run(); a05(); }
    void a16() { new Runnable() { public void run() { n = 4; } }.run(); }
    public Stat() { inst = this; }
    public Stat(int k) { n = k; }
    { n = 7; }
    void a17() { if (n == 0) n = 5; }
    void a18() { if (s == null) s = "x"; }
    void a19() { if (o == null) { synchronized (this) { if (o == null) o = new Object(); } } }
    synchronized void a20() { if (o == null) o = new Object(); }
    void setN(int k) { n = k; }
    public void setS(String k) { s = k; }
    public void a21() { lg = System.currentTimeMillis(); }
    public void a22() { on = true; on = false; }
    public void a23() { n = 1; s = "b"; o = "c"; }
    void a24() { n += 2; }
    void a25() { int k = n = 3; }
    public String toString() { n = 9; return ""; }
    protected void finalize() { n--; }
    static class Other { static int x; static int y; void b1() { y = 1; } void b2() { x = 2; } void b3() { n = 2; } }
    class In { void b1() { n = 1; } private void b2() { n = 3; } }
    static class Test1 { static int q; void setUp() { q = 1; } void testA() { q = 2; } @Deprecated void destroy() { q = 0; } }
}
class Pkg { static int n; public void a() { n = 1; } void b() { n = 2; } }
enum En { A; static int n; void a() { n = 1; } }
interface If { default void a() { Stat.n = 1; } }
record Rec(int a) { static int n; void b() { n = 1; } Rec { n = 4; } }
class LazyA { static LazyA i; static Object o; private static String t; static int k; static Map<String, String> m; private static boolean done;
    static LazyA a1() { if (i == null) i = new LazyA(); return i; }
    static synchronized LazyA a2() { if (i == null) i = new LazyA(); return i; }
    static LazyA a3() { if (i == null) { synchronized (LazyA.class) { if (i == null) i = new LazyA(); } } return i; }
    static LazyA a4() { LazyA r = i; if (r == null) { r = new LazyA(); i = r; } return r; }
    private static LazyA a5() { if (i == null) i = new LazyA(); return i; }
    public static LazyA a6() { if (i == null) { i = new LazyA(); } return i; }
    public static Object a7() { if (o != null) return o; o = new Object(); return o; }
    public static String a8() { if (t == null) t = "a"; return t; }
    public static String a9() { if (t == null) t = System.getProperty("a"); return t; }
    public static Map<String, String> b1() { if (m == null) { m = new HashMap<>(); m.put("a", "b"); } return m; }
    public static Map<String, String> b2() { if (m == null) { Map<String, String> q = new HashMap<>(); q.put("a", "b"); m = q; } return m; }
    public static int b3() { if (k == 0) k = 3; return k; }
    public static void b4() { if (o == null) o = new Object(); }
    public static Object b5() { if (o == null) { o = new Object(); System.out.println("x"); } return o; }
    public static Object b6() { if (null == o) { o = make(); } return o; }
    static Object make() { return new Object(); }
    public Object b7() { if (o == null) o = new Object(); return o; }
    public static Map<String, String> b8() { if (m == null) { m = new HashMap<>(); } m.put("a", "c"); return m; }
}
class Ssd { static int c; static Object o; static final Object LOCK = new Object(); private final Object mine = new Object(); private static final Map<String, String> M = new HashMap<>(); int in;
    synchronized void a1() { c++; }
    synchronized void a2() { c = 3; }
    void a3() { synchronized (this) { c++; } }
    void a4() { synchronized (mine) { c++; } }
    void a5() { synchronized (LOCK) { c++; } }
    void a6() { synchronized (Ssd.class) { c++; } }
    static synchronized void a7() { c++; }
    synchronized void a8() { M.put("a", "b"); }
    synchronized void a9() { o = null; }
    void b1() { synchronized (getClass()) { c++; } }
    synchronized int b2() { return c; }
    synchronized void b3() { in++; c++; }
    void b5(Object p) { synchronized (p) { c++; } }
    synchronized void b6() { if (c == 0) c = 3; }
}
