package order11y;

public class C {
  private Object f;

  public synchronized Object g() { return f; }
  public synchronized void s(Object o) { f = o; }
  public synchronized void s2(Object o) { f = o; }
  public synchronized void s3(Object o) { f = o; }
  public void bpub(Object o) { f = o; }
  public Object zmab() { return f; }
}
