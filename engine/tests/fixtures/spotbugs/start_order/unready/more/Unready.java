package unready.more;
class D {
    static D I = new D();
    static final Object L = new Object();
    Object x() {
        return L;
    }
    D() {
        x();
    }
}
class F {
    static F I = new F();
    static final Object L = "a".trim(), M;
    static {
        M = null;
    }
    Object z;
    F() {
        this(1);
    }
    F(int i) {
        z = M;
    }
}
class G {
    static final Object L = new Object();
    static G I = new G();
    static final Object M = new Object();
    Object x = L;
}
class H {
    static H I = make();
    static H make() {
        return new H();
    }
    static final Object L = new Object();
    Object x = L;
}
class K {
    static final K[] I = {
        new K() };
    static final Object L = new Object();
    Object x = L;
}
class N {
    static final N I = new N();
    static final int L = 5;
    int x = L;
}
class Q {
    static final Q I = new Q();
    static final Integer L = 5;
    int x = L;
}
class R {
    static {
        new R();
    }
    static final Object L = new Object();
    Object x = L;
}
class S {
    static {
        Object o = "a";
    }
    static final S I = new S() {
    };
    static final Object L = new Object();
    Object x = L;
}
class T {
    static T I;
    static {
        if (I == null) I = new T();
    }
    static final Object L = new Object();
    Object x = L;
}
class T1 extends T {
    static T1 I = new T1();
    static final Object L = new Object();
    Object x = L;
}
class T2 {
    static T I = new T();
    static final Object L = new Object();
    Object x = L;
}
class Out {
    static class In {
        static In I = new In();
        Object z = P;
    }
    static Object P = "".trim();
    static In Q = new In();
}
class E {
    static E I = new E("a") {
    };
    static Object L = "".trim();
    E(String s) {
        System.out.println(L);
    }
}
class S2 {
    static S2 I = new T4();
    static Object L = "".trim();
    S2() {
        System.out.println(L);
    }
}
class T4 extends S2 {
}
enum Eo {
    P(1), Q(2);
    static final java.util.Map<String,Eo> L = new java.util.HashMap<>();
    final int i;
    Eo(int i) {
        this.i = i;
    }
    Object z() {
        return L;
    }
}
class U {
    static final U A1 = new U("a");
    static final U B1 = new U("b");
    private static final java.util.Map<String, U> M = new java.util.HashMap<>();
    private final String n;
    U(String n) {
        this.n = n;
        M.put(n, this);
    }
}
class C {
    static C I = new C();
    static int n = 0;
    int k = n++;
}
class C1 {
    static C1 I = new C1();
    static int cnt = 0;
    C1() {
        cnt = cnt + 1;
    }
}
class W<X> {
    static final W<String> I = new W<>();
    static final Object L = new Object();
    W() {
        System.out.println(W.L);
    }
}
class Y {
    static {
        try {
            new Y();
        }
        catch (RuntimeException e) {
        }
        finally {
            L = 5;
        }
    }
    static int L;
    Y() {
        System.out.println(L);
    }
}
class V1 {
    static V1 I = new V1();
    static Object L = "".trim();
    V1() {
        System.out.println(this.L);
    }
}
