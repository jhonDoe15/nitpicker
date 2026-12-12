package anon_cmp;
import java.util.Comparator;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public Comparator<Object> e() { return new Comparator<Object>() { public int compare(Object x, Object y) { f = x; return 0; } }; }
}
