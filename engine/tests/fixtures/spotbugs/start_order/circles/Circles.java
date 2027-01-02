package circles;
class A1 {
    static Object o = new B1();
}
class B1 extends A1 {
}
class A2 {
    static int o = B2.x;
}
class B2 {
    static int x = A2.o + 1;
}
class A3 {
    static final Object o = B3.make();
    static Object z = "a".trim();
}
class B3 {
    static Object make() {
        return null;
    }
    static Object q = A3.o;
}
class A4 {
    static Object o = new B4();
    static class B4 extends A4 {
    }
}
class A5 {
    static Object o = B5.class;
    static class B5 extends A5 {
        static Object k = A5.o;
    }
}
class A6 {
    static Object o;
    static {
        o = C6.x;
    }
}
class B6 {
    static Object x = A6.o;
}
class C6 {
    static Object x = B6.x;
}
class A7 {
    void f() {
        new B7();
    }
}
class B7 {
    static Object x = new A7();
}
class A8 {
    static Object o = new B8();
}
class B8 {
    Object x = A8.o;
}
class A9 {
    static Object o = new B9();
    static void f() {
    }
}
class B9 {
    static {
        A9.f();
    }
}
abstract class A10 {
    static final A10 I = new Impl();
    static class Impl extends A10 {
    }
}
abstract class A11 {
    static final A11 I = new A11() {
    };
}
class A12 {
    static final String S = "a";
    static Object o = B12.C;
}
class B12 {
    static final String C = "c";
    static Object p = A12.S;
}
interface I13 {
    Object X = new C13();
}
class C13 implements I13 {
    static Object y = I13.X;
}
enum E14 {
    P(D14.v);
    E14(int i) {
    }
}
class D14 {
    static int v = E14.P.ordinal();
}
class A15 {
    static Runnable r = () -> new B15();
}
class B15 {
    static Object p = A15.r;
}
class A16 {
    static Object o = new B16[2];
}
class B16 {
    static Object p = A16.o;
}
class A17 {
    static Object o = init();
    static Object init() {
        return new B17();
    }
}
class B17 {
    static Object p = A17.o;
}
class A18 {
    static Object o = new B18();
    private A18() {
    }
    private static class B18 {
        Object p = new A18();
    }
}
class A19 {
    static Object o = new B19();
}
class B19 extends M19 {
}
class M19 extends A19 {
}
class A20 {
    static {
        if (B20.t) System.out.println();
    }
}
class B20 {
    static boolean t;
    static {
        t = A20.class == null;
        A20.class.getName();
        new A20();
    }
}
