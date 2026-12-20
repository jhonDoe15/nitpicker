package p;
public class A {
  Object f;
  String[] a(boolean c, String[] x) {
    return c ? x : null;
  }
  String[] b(boolean c, String[] x) {
    return c ? null : x;
  }
  String[] d(String[] x) {
    try {
      return (x != null) ? x.clone() : null;
    }
    catch (Exception ex) {
      return null;
    }
  }
  String[] e(boolean c, boolean d, String[] x) {
    return c ? x : d ? x : null;
  }
  String[] g(boolean c, String[] x) {
    return (c ? x : (null));
  }
  String[] h(String[] x) {
    try {
      return x.clone();
    }
    catch (Exception ex) {
      return null;
    }
  }
  String[] i(String[] x) {
    try {
      if (x == null) {
        return null;
      }
      return x;
    }
    finally {
      f = null;
    }
  }
}
