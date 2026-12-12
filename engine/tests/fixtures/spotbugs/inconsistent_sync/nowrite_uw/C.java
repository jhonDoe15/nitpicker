package nowrite_uw;
public class C {
 private Object f = new Object();
 public synchronized Object a() { return f; }
 public synchronized Object a2() { return f; }
 public synchronized Object a3() { return f; }
 public void b() { f = null; }
}
