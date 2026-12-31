package unready;
class A {
    static A I = new A();
    static final Object L = new Object();
}
class B {
    static final B I = new B();
    static final int N = 5;
    static final Integer M = Integer.valueOf(4);
}
class C {
    static final Object L = new Object();
    static C I = new C();
}
class D {
    static D I = new D();
    static final Object L = new Object();
    Object x = L;
}
class E {
    static E I = new E();
    static final Object L = new Object();
    E() {
        System.out.println(L);
    }
}
class F {
    static F I = new F();
    static Object L = new Object();
    Object z() {
        return L;
    }
}
class G {
    static {
        new G();
    }
    static final Object L = "a".trim();
}
class H {
    static H I = new H(1);
    static final Object L = new Object();
    final Object z;
    H(int i) {
        z = null;
    }
}
enum J {
    P, Q;
    static final Object L = new Object();
}
class K {
    static K I = make();
    static K make() {
        return new K();
    }
    static final Object L = new Object();
}
class M {
    static final M I = new M() {
    };
    static final Object L = new Object();
}
class N extends M {
    static final M I = new N();
    private static final java.util.Map<String,String> L = new java.util.HashMap<>();
}
class Aa {
    static Aa I = new Aa(1);
    static Object L = "".trim();
    Aa() {
        System.out.println(L);
    }
    Aa(int i) {
    }
}
class Bb {
    static Bb I = new Bb();
    static Object L = "".trim();
    Bb() {
        L = "";
    }
}
class Cc {
    static Object L;
    static Cc I = new Cc();
    static {
        L = "".trim();
    }
    Cc() {
        System.out.println(L);
    }
}
class Dd {
    static Dd I = new Dd();
    static Object L;
    Dd() {
        System.out.println(L);
    }
    void w() {
        L = "";
    }
}
class Ee {
    static Object L = null;
    static Ee I = new Ee();
    static {
        L = "".trim();
    }
    Ee() {
        System.out.println(L);
    }
}
class Ff {
    static Ff I = new Ff();
    static Object L = "".trim();
    Ff() {
        Runnable r = () -> System.out.println(L);
    }
}
class Gg {
    static Gg I = new Gg();
    static Object L = "".trim();
    Gg() {
        if (L != null) return;
    }
}
class Hh {
    static Hh I = new Hh();
    static int L = 7;
    int z = L;
}
class Ii {
    static Ii I = new Ii();
    static final long L = System.nanoTime();
    final long z;
    Ii() {
        z = L;
    }
}
class Jj {
    static Object I = Integer.valueOf(new Jj().z);
    static final long L = System.nanoTime();
    static final long M = 3;
    int z;
    Jj() {
        z = (int) (L + M);
    }
}
class Kk {
    static {
        for (int i = 0; i < 2; i++) {
            new Kk();
            L = null;
        }
    }
    static Object L;
    Kk() {
        L.toString();
    }
}
