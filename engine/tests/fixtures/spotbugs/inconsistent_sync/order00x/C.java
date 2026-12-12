package order00x;

public class C {
  private Object f;

  public synchronized Object g() { return f; }
  public synchronized void s(Object o) { f = o; }
  public synchronized void s2(Object o) { f = o; }
  public synchronized void s3(Object o) { f = o; }
  public Object zikg() { return f; }
  public void hgdj(Object o) { f = o; }
}
