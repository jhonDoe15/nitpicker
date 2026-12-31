package spans;
import java.util.Objects;
class B { int a; public boolean equals(Object o) { return o instanceof B && ((B) o).a == a; } }
class P1 extends B {
  Object n, c;
  public boolean equals(Object o) {
    return o instanceof P1 that
      && Objects.equals(n, that.n)
      && Objects.equals(c, that.c);
  }
}
class P2 extends B {
  Object n, c;
  public boolean equals(Object o) {
    return o instanceof P2
      && Objects.equals(n, ((P2) o).n)
      && Objects.equals(c, ((P2) o).c);
  }
}
class P3 extends B {
  Object n, c;
  public boolean equals(Object o) {
    if (o == this) {
      return true;
    }
    if (!(o instanceof P3)) {
      return false;
    }
    P3 that = (P3) o;
    return Objects.equals(c, that.c);
  }
}
class P4 extends B {
  Object n, c;
  public boolean equals(Object o) {
    int x = 1;
    if (o instanceof P4 that) {
      return Objects.equals(c, that.c);
    }
    return false;
  }
}
class P5 extends B {
  Object n;
  public boolean equals(Object o) {
    n = o;
    return o instanceof P5 that
      && Objects.equals(n, that.n);
  }
}
class P6 extends B {
  Object n;
  public boolean equals(Object o) {
    boolean b = o instanceof P6;
    return b
      && n == null;
  }
}
class P7<T> extends B {
  Object n, c;
  public boolean equals(Object o) {
    return o instanceof P7<?> that
      && Objects.equals(n, that.n)
      && Objects.equals(c, that.c);
  }
}
class P8 extends B {
  Object n, c;
  public boolean equals(Object o) {
    if (o == null
      || o.hashCode() == 3) {
      return false;
    }
    return
      o instanceof P8;
  }
}
class C1 {
  Object n, c;
  public boolean equals(Object o) {
    int q = 1;
    return o.getClass() == C1.class
      && n == c;
  }
}
class C2 {
  Object n, c;
  public boolean equals(Object o) {
    int q = 1;
    if (o == null) {
      return false;
    }
    return o.getClass().getName().equals(getClass().getName())
      && n == c;
  }
}
class U1 {
  Object n, c;
  public boolean equals(Object o) {
    int q = 1;
    if (o == null) {
      return false;
    }
    return o.hashCode() == 3
      && n == c;
  }
}
