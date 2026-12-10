package order04x;

public class C {
  private Object f;

  public synchronized Object g() { return f; }
  public synchronized void s(Object o) { f = o; }
  public synchronized void s2(Object o) { f = o; }
  public synchronized void s3(Object o) { f = o; }
  public Object yirp() { return f; }
  public void ghgc(Object o) { f = o; }
}
