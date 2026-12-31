package s;
public class Fr {
  interface Op { Integer LONG = 4; Integer DOUBLE = 3; }
  int[] in; int[] st;
  static int abs(String t, Object o) { return o.hashCode() + t.length(); }
  void a(String t, int n, Object[] local) {
    for (int i = 0; i < n; ++i) {
      in[i] = abs(t, local[i]);
      if (local[i] == Op.LONG || local[i] == Op.DOUBLE) { in[i] = 0; }
    }
  }
  void b(String t, int n, Object[] local) {
    int k = 0;
    for (int i = 0; i < n; ++i) {
      if (local[i] == Op.LONG || local[i] == Op.DOUBLE) { k++; }
    }
    in = new int[k];
  }
  void c(String t, int n, Object[] local) {
    int k = 0;
    for (int i = 0; i < n; ++i) {
      in[k++] = abs(t, local[i]);
      if (local[i] == Op.LONG || local[i] == Op.DOUBLE) { in[k++] = 0; }
    }
    int m = 0;
    for (int i = 0; i < n; ++i) {
      if (local[i] == Op.LONG || local[i] == Op.DOUBLE) { m++; }
    }
    in = new int[m];
  }
  void d(String t, int n, Object[] local) {
    int k = 0;
    if (local[0] == Op.LONG) { k++; }
    if (local[1] == Op.LONG) { k++; }
    in[0] = k;
  }
  void e(String t, int n, Object[] local) {
    int k = 0;
    for (int i = 0; i < n; ++i) {
      in[k++] = 5;
      if (local[i] == Op.LONG || local[i] == Op.DOUBLE) { in[k++] = 0; }
    }
    if (local[1] == Op.LONG) { k++; }
    in[0] = k;
  }
  void f(String t, int n, Object[] local) {
    abs(t, local[0]);
    if (local[0] == Op.LONG) { in[2] = 0; }
    if (local[1] == Op.LONG) { in[0]++; }
  }
  void g(String t, int n, Object[] local) {
    if (local[0] == Op.LONG) { in[2] = 0; }
    int k = 1;
    if (local[1] == Op.LONG) { k++; }
    in[0] = k;
  }
}
