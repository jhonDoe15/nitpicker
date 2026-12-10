package priv_two_level;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public synchronized void e() { one(); help(); }
  private void one() { help(); }
  private void help() { f = null; }
}
