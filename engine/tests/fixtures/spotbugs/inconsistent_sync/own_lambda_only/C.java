package own_lambda_only;
public class C {
  Object f;
  public Runnable a() { return () -> { synchronized (this) { f = null; } }; }
  public Runnable b() { return () -> { synchronized (this) { Object x = f; } }; }
  public Runnable b2() { return () -> { synchronized (this) { Object x = f; } }; }
  public void d(Object o) { f = o; }
}
