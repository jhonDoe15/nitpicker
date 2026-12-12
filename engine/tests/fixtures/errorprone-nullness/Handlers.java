package nullness;


class ArrayHandlers {
  Object[] f;
  int[] g;
  Object a(Object[] x, int i) {
    try {
      Object o = x[i];
      return o;
    } catch (RuntimeException e) {
      return x;
    }
  }
  Object b(Object[] x, int i) {
    try {
      Object o = x[i];
      return o;
    } catch (Error e) {
      return x;
    }
  }
  Object c(int i) {
    try {
      return f[i].toString();
    } catch (Exception e) {
      return f;
    }
  }
  Object d(Object[] x, int i) {
    try {
      x[i] = null;
      return null;
    } catch (ArrayIndexOutOfBoundsException e) {
      return x;
    }
  }
  Object h(Object[] x, Object[] y, int i) {
    try {
      Object o = x[y.length];
      return o;
    } catch (RuntimeException e) {
      return y;
    }
  }
  Object k(Object[] x) {
    try {
      Object o = x[x.length - 1];
      return o;
    } catch (Throwable e) {
      return x;
    }
  }
  Object m(Object[] x, int i) {
    try {
      x[i] = "";
      return null;
    } catch (RuntimeException e) {
      return x;
    }
  }
  Object n(int[] x, int i) {
    try {
      x[i] += 1;
      return null;
    } catch (RuntimeException e) {
      return x;
    }
  }
}

class Handlers {
  Object a(Object[] x, int i, Object w) {
    try { x[i] = null; w = null; return null; } catch (Error e) { return w; }
  }
  Object b(Object[] x, int i, Object w) {
    try { x[i] = null; w = null; return null; } catch (IllegalStateException e) { return w; }
  }
  Object c(int i, int j, Object w) {
    try { int k = i / j; w = null; return k; } catch (Error e) { return w; }
  }
  Object d(int i, int j, Object w) {
    try { int k = i / j; w = null; return k; } catch (IllegalStateException e) { return w; }
  }
  Object e(int i, Object w) {
    try { Object[] k = new Object[i]; w = null; return k; } catch (IllegalStateException e) { return w; }
  }
  Object f(int i, Object w) {
    try { Object[] k = new Object[i]; w = null; return k; } catch (VirtualMachineError e) { return w; }
  }
  Object g(Object[] x, int i, Object w) {
    try { Object o = x[i]; w = null; return o; } catch (IllegalStateException e) { return w; }
  }
  Object h(Object[] x, int i, Object w) {
    try { Object o = x[i]; w = null; return o; } catch (Error e) { return w; }
  }
  Object k(Object[] x, int i, Object w) {
    try { x[i] = w; return null; } catch (NullPointerException e) { return x; }
  }
  Object m(Object[] x, int i, Object w) {
    try { x[i] = w; return null; } catch (ArrayIndexOutOfBoundsException e) { return x; }
  }
  Object n(Object[][] x, int i, Object w) {
    try { x[i][i] = w; return null; } catch (RuntimeException e) { return x; }
  }
  Object p(Integer[] x, int i) {
    try { int v = x[i]; return v; } catch (RuntimeException e) { return x; }
  }
}
