package static_cls;
public class C {
  private static Object f;
  public static Object a() { synchronized (C.class) { return f; } }
  public static void b(Object o) { synchronized (C.class) { f = o; } }
  public static synchronized Object a2() { return f; }
  public static Object c() { return f; }
  public static void d(Object o) { f = o; }
}
