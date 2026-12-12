package guarded;
public class C {
  @javax.annotation.concurrent.GuardedBy("this") private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
}
