package nullness;

import java.util.List;

class Lowering {
  sealed interface I permits P, Q {}
  record P(int a) implements I {}
  record Q() implements I {}
  enum E { A, B }
  static Object o() { return null; }
  Object a(I x, Object w) {
    switch (x) {
      case P p -> { Object y = p; return y; }
      case Q q -> { Object z = q; Object v = w; return z; }
    }
  }
  Object b(I x, Object w) {
    return switch (x) {
      case P p when w.hashCode() > 0 -> p;
      case Q q -> q;
      case P p -> w;
    };
  }
  Object c(Integer x, Object w) {
    switch (x) {
      case null -> { return w; }
      case 1 -> { return x; }
      default -> { return x; }
    }
  }
  Object d(Integer x) {
    switch (x) {
      case 1 -> { return x; }
      case null, default -> { return x; }
    }
  }
  Object e(E x, Object w) {
    switch (x) {
      case A: w = null;
      case B: return w;
    }
    return w;
  }
  Object f(E x, Object w) {
    switch (x) {
      case E.A -> w = null;
      case E.B -> w = "";
    }
    return w;
  }
  Object g(int x, Object w) {
    switch (x) {
      case 1: w = null;
      default: w = "";
      case 2: return w;
    }
  }
  Object h(String x, Object w) {
    switch (x) {
      case "a": w = null; break;
      case "b": w = "";
    }
    return w;
  }
  Object i(Object x, Object w) {
    switch (x) {
      case String s: w = null; break;
      case Integer n: w = "";
      default:
    }
    return w;
  }
  Object j(E x, Object w) {
    return switch (x) {
      case A -> null;
      case B -> w;
    };
  }
  int k(int x, Object w) {
    return switch (x) {
      case 1 -> w.hashCode();
      default -> 0;
    } + w.hashCode();
  }
  Object l(Object x, Object w) {
    switch (x) {
      case String s when w != null: return w;
      case String s: return w;
      default: return w;
    }
  }
  Object m(E x, Object w) {
    switch (x) {
      case A -> w = null;
      case B -> w = "";
    }
    return w;
  }
  Object n(Object x, Object w) {
    switch (x) {
      case String s when w == null -> {}
      default -> {}
    }
    return w;
  }
  Object p(int x, Object w) {
    switch (x) {
      case 1: case 2: w = null; break;
      case 3: w = ""; 
    }
    return w;
  }
}
