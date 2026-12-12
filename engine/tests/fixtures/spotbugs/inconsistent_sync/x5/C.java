package x5;
public class C {
  private C f;
  public synchronized void b(C o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized void b2(C o) { f = o; }
  public synchronized Object h3() { return f.f; }
}
