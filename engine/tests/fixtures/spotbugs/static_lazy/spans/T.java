package spans;
class T implements Runnable {
  static Object a, b, c, d, e, f;
  static int n;
  synchronized void sync() { }
  public void run() { }
  static Object a() {
    if (a == null) {
      a = new Object();
    }
    return a;
  }
  static Object b() {
    n++;
    if (n > 3
        && b == null) {
      b = new Object();
    }
    return b;
  }
  static Object c() {
    if (null
        == c) {
      n++;
      c = new Object();
    }
    return c;
  }
  static Object d() {
    Object x = d;
    if (x == null) {
      x = new Object();
      d = x;
    }
    return x;
  }
  static Object e() {
    if (e
        == null) {
      e =
        new Object();
      e.hashCode();
    }
    return e;
  }
  static Object f() {
    if (f != null) {
      return f;
    }
    f = new Object();
    return f;
  }
}
