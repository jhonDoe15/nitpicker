package first8_other;
public class C {
  private Object f;
  private Object g;
  public void aaa() { g = f; g = f; g = f; g = f; g = f; g = f; g = f; g = f; }
  public synchronized void b(Object o) { f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o; f = o;}
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
}
