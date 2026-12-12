package final_f;
public class C {
  private final Object f = new Object();
  public synchronized Object a() { return f; }
  public synchronized Object b() { return f; }
  public Object c() { return f; }
}
