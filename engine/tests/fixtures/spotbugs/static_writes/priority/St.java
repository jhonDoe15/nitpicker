package priority;
import java.util.*;
public class St {
  static int a, b, c, d, e, g, h, k, m; static String s; static St inst; private static int p; protected static int q; public static int r; static int[] arr = new int[3]; static boolean flag; static long time; static volatile int vol; static final int[] FIN = new int[2]; static List<String> list;
  int f;
  St() { a = 1; }
  St(int x) { inst = this; }
  St(String x) { s = x; }
  public void m01() { a = 1; }
  void m02() { a = 1; }
  protected void m03() { a = 1; }
  private void m04() { b = 1; }
  public static void m05() { c = 1; }
  public synchronized void m06() { d = 1; }
  public void m07() { synchronized (this) { d = 1; } }
  public void m08() { synchronized (St.class) { d = 1; } }
  public void m09() { a++; }
  public void m10() { a += 2; }
  public void m11() { a = a + 1; }
  public void m12() { p = 1; }
  public void m13() { q = 1; }
  public void m14() { r = 1; }
  public void m15() { arr[0] = 1; }
  public void m16() { arr = new int[2]; }
  public void m17() { flag = true; }
  public void m18() { flag = false; }
  public void m19() { time = System.currentTimeMillis(); }
  public void m20() { vol = 1; }
  public void m21() { list = null; }
  public void m22() { list = new ArrayList<>(); }
  public void m23() { if (list == null) list = new ArrayList<>(); }
  public void m24() { if (list != null) list = null; }
  public void setA(int x) { a = x; }
  public void setInst(St x) { inst = x; }
  public void setS(String x) { s = x; }
  public void initIt() { s = "x"; }
  public void m25() { inst = this; }
  public void m26() { St o = new St(); o.a = 3; }
  public void m27() { Other.z = 3; }
  public void m28() { Other.y = 3; }
  public void m29() { Runnable x = () -> { a = 1; }; }
  public void m30() { new Runnable() { public void run() { a = 1; } }.run(); }
  protected void finalize() { a = 1; }
  public void m31() { a = 1; b = 1; a = 2; }
  public void m32() { s = f + ""; }
  public void m33() { a = f; }
  public void m34(int x) { a = x; }
  public void close() { a = 1; }
  public void stop() { inst = null; }
  public void destroy() { inst = null; }
  public int m35() { return a = 1; }
  public final void m36() { a = 1; }
  { e = 1; }
  static { e = 2; }
  @Override public String toString() { a = 1; return ""; }
  public void m37() { if (f > 3) a = 1; }
  public void m38() { a = 0; }
  public void m39() { s = null; }
  class Inner { void n1() { a = 1; } public void n2() { p = 1; } }
  static class Nested { public void n1() { a = 1; } public void n2() { p = 1; } }
}
class Other { static int z; public static int y; public void o1() { z = 1; } }
class Third { private static int w; public void o1() { w = 1; } int o2() { return w; } }
class Fourth { static int w; public void o1() { w = 1; } }
abstract class Fifth { static int w; public void o1() { w = 1; } }
final class Sixth { static int w; public void o1() { w = 1; } }
enum Seven { A { public void o1() { w = 1; } }; static int w; public void o1() { w = 1; } }
record Eight(int x) { static int w; public void o1() { w = 1; } Eight { w = 1; } }
interface Nine { default void o1() { Other.y = 1; } }
class Ten extends Fifth { public void o2() { w = 1; } }
class El implements java.util.concurrent.Callable<String> { static int w; public String call() { w = 1; return ""; } }
class Tw extends Thread { static int w; public void run() { w = 1; } }
