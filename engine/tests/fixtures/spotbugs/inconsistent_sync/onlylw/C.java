package onlylw;
public class C {
 private Object f = new Object();
 public synchronized Object a() { return f; }
 public synchronized Object a2() { return f; }
 public synchronized void s(Object o) { f = o; }
 public Object b() { Object y = f; System.out.println(y.hashCode() + "" + f); return y; }
}
