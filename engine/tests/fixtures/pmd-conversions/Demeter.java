import java.util.*;
import java.util.function.*;
import java.util.stream.*;

class Demeter {
  A a;
  static A sa;
  final A fa = new A();
  String s;

  static class A {
    B b;
    public B pb;
    static A inst;
    String name;
    int num;
    B[] arr;
    List<B> list;

    B getB() {
      return b;
    }

    A getA() {
      return this;
    }

    String getName() {
      return name;
    }

    boolean isOk() {
      return true;
    }

    B make() {
      return b;
    }

    static A of() {
      return null;
    }

    void setB(B b) {}

    BaseB getBase() {
      return b;
    }

    A self() {
      return this;
    }
  }

  static class BaseB {}

  static class B extends BaseB {
    C c;
    int[] ints;

    C getC() {
      return c;
    }

    B getB() {
      return this;
    }

    int getInt() {
      return 1;
    }

    Map<String, C> getMap() {
      return null;
    }

    Class<?> getKind() {
      return null;
    }
  }

  static class C {
    D d;

    D getD() {
      return d;
    }

    boolean hasD() {
      return true;
    }
  }

  static class D {
    void run() {}

    String getX() {
      return "";
    }

    D getD() {
      return this;
    }
  }

  static class FooFactory {
    static FooFactory get() {
      return null;
    }

    A getA() {
      return null;
    }

    FooFactory getFactory() {
      return this;
    }
  }

  static class XBuilder {
    XBuilder getX() {
      return this;
    }

    A build() {
      return null;
    }

    A getA() {
      return null;
    }
  }

  void t1(A p) {
    p.getB().getC();
    p.getB().getC().getD();
    C c = p.getB().getC();
    D d = c.getD();
    d.run();
    use(p.getB().getC());
    B b = p.getB();
    b.getC().hasD();
    int n = p.getB().getInt();
    if (p.getB().getC().hasD()) {}
    if (p.getB().getC() == null) {}
    if (p.getB().getC() instanceof Object) {}
    if (p.getB().getC() != null && p.b.c.d != null) {}
  }

  void use(Object o) {}

  C t2(A p) {
    return p.getB().getC();
  }

  C t3(A p) {
    C c = p.getB().getC();
    return c;
  }

  C t4(A p) {
    B b = p.getB();
    return b.getC();
  }

  boolean t5(A p) {
    C c = p.getB().getC();
    c.hasD();
    use(c);
    return c.hasD();
  }

  boolean t6(A p) {
    C c = p.getB().getC();
    return c.hasD();
  }

  void t7() {
    a.b.c.d.run();
    this.a.b.c.d.run();
    sa.b.c.d.run();
    fa.b.c.hasD();
    Demeter.sa.b.c.hasD();
    Demeter.this.a.b.c.hasD();
    A.inst.b.c.hasD();
    boolean q = a.b.c.hasD();
    boolean q2 = this.a.b.c.hasD();
    boolean q3 = sa.b.c.hasD();
    boolean q4 = Demeter.sa.b.c.hasD();
    boolean q5 = A.inst.b.c.hasD();
    int q6 = a.arr.length;
    int q7 = a.arr[0].ints.length;
    int q8 = a.list.get(0).getC().hashCode();
    int q9 = a.b.getMap().get("a").getD().hashCode();
  }

  void t8(A p) {
    boolean z;
    z = p.getB().getC().hasD();
    for (B b : p.list) {
      z = b.getC().hasD();
    }
    for (B b : p.arr) {
      z = b.c.hasD();
    }
    p.list.forEach(b -> use(b.getC().hasD()));
    p.list.stream().map(b -> b.getC()).map(c -> c.getD()).forEach(d -> d.run());
    p.list.stream().map(B::getC).filter(c -> c.hasD()).findFirst().get().getD().run();
    boolean y = p.list.stream().findFirst().get().getC().hasD();
    A k = z ? p : a;
    boolean w = k.getB().getC().hasD();
    A k2 = null;
    if (z) k2 = p.getA();
    boolean w2 = k2.getB().getC().hasD();
    while (k2 != null) {
      k2 = k2.getA();
      w = k2.getB().getC().hasD();
    }
  }

  void t9() {
    boolean a1 = A.of().getB().getC().hasD();
    boolean a2 = new A().getB().getC().hasD();
    boolean a3 = FooFactory.get().getA().getB().getC().hasD();
    boolean a4 = new XBuilder().getX().build().getB().getC().hasD();
    boolean a5 = new XBuilder().getA().getB().getC().hasD();
    String a6 = a.getName().trim().toLowerCase();
    int a7 = a.getB().getC().getD().getX().trim().length();
    boolean a8 = a.getB().getB().getC().hasD();
    boolean a9 = a.getA().getA().getB().getB().hashCode() > 2;
    Object b1 = a.getBase().hashCode();
    Object b2 = a.getB().getKind().getName();
    FooFactory factory = null;
    boolean b3 = factory.getFactory().getA().getB().getC().hasD();
    A thing = getA();
    boolean b4 = thing.getB().getC().hasD();
    boolean b5 = getA().getB().getC().hasD();
    boolean b6 = this.getA().getB().getC().hasD();
    boolean b7 = super.toString().trim().isEmpty();
    Function<A, Boolean> b8 = (x) -> x.getB().getC().hasD();
    Supplier<A> b9 = null;
    boolean c1 = b9.get().getB().getC().hasD();
    int c2 = a.getB().getC().getD().getD().getD().hashCode();
  }

  A getA() {
    return a;
  }

  void t10(A p) {
    A q = p;
    q = q.getA();
    B b;
    if (q == null) {
      b = p.b;
    } else {
      b = q.getB().getB();
    }
    boolean x = b.c.hasD();
    try {
      x = b.c.hasD();
    } catch (RuntimeException e) {
      x = e.getCause().getCause().getMessage().isEmpty();
    }
    String t = p.getB().getC().getD().getX();
    t.trim();
    C[] cs = {p.getB().getC()};
    Object lam = (Supplier<C>) () -> p.getB().getC();
    C as;
    as = p.getB().getC();
    as.hasD();
    int i = p.num + p.b.getInt() + p.b.ints.length;
    String u = "" + p.getB().getC();
    boolean v = p.getB().getC().equals(p.getB().getC());
    int sw =
        switch (p.getB().getInt()) {
          case 1 -> p.getB().getC().hashCode();
          default -> 1;
        };
    if (p.pb.getC() instanceof C cc && cc.getD().hashCode() > 1) {}
  }
}
