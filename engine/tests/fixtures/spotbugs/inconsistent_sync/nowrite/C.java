package nowrite;
public class C {
 private Object f = new Object();
 public synchronized Object a() { return f; }
 public synchronized Object a2() { return f; }
 public Object b() { Object y = f; System.out.println(y.hashCode() + "" + f); return y; }
}
