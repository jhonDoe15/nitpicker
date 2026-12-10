package static_f;
public class C {
  private static Object f;
  public static synchronized Object a() { return f; }
  public static synchronized void b(Object o) { f = o; }
  public static Object c() { return f; }
  public static void d(Object o) { f = o; }
}
