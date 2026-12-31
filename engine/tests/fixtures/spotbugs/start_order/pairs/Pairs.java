package pairs;
class A1 {
    static Object o = new B1();
}
class B1 {
    static Object p = A1.o;
}
class A2 {
    static Object o = new B2();
    static void f() {
    }
}
class B2 {
    static {
        A2.f();
    }
}
class A3 {
    static Object o = B3.m();
    static void f() {
    }
}
class B3 {
    static {
        A3.f();
    }
    static Object m() {
        return null;
    }
}
class A4 {
    static Object o = new B4();
}
class B4 {
    static Object p = new A4();
}
class A5 {
    static Object o = B5.p;
}
class B5 {
    static Object p = new A5();
}
class A6 {
    static {
        new B6();
    }
}
class B6 {
    static {
        new A6();
    }
}
class A7 {
    static Object o;
    static {
        B7.p = null;
    }
}
class B7 {
    static Object p;
    static {
        A7.o = null;
    }
}
class A8 {
    static Object o = new B8();
}
class B8 {
    static Object p = A8.o;
    B8() {
    }
}
class A9 {
    static Object o = new B9();
}
class B9 {
    static Object p = A9.o;
    public B9() {
    }
}
class A10 {
    static Object o = new B10();
}
class B10 {
    static Object p = A10.o;
    Object z = A10.o;
}
class A11 {
    static Object o = java.util.Arrays.asList(new B11());
}
class B11 {
    static Object p = A11.o;
}
class A12 {
    static Object o = new B12();
    static void f() {
    }
}
class B12 {
    static {
        A12.f();
    }
}
class A13 {
    static Object o = new B13();
    static void f() {
    }
}
class B13 {
    static Object q = B13.m();
    static Object m() {
        return A13.o;
    }
}
class A14 {
    static Object o = B14.class;
}
class B14 {
    static Object p = A14.o;
}
class A15 {
    static Object o = B15.p;
    static class N {
        static Object p = A15.o;
    }
}
class B15 {
    static Object p = A15.N.p;
}
class A16 {
    static Object o = (B16) null;
}
class B16 {
    static Object p = A16.o;
}
class A17 {
    static boolean o = A17.n() instanceof B17;
    static Object n() {
        return null;
    }
}
class B17 {
    static Object p = A17.o;
}
class A18 {
    static java.util.function.Supplier<Object> o = B18::new;
}
class B18 {
    static Object p = A18.o;
}
class A19 {
    static java.util.function.Supplier<Object> o = B19::m;
}
class B19 {
    static Object p = A19.o;
    static Object m() {
        return null;
    }
}
class A20 {
    static Object o = new B20(1);
}
class B20 {
    static Object p = A20.o;
    B20(int i) {
    }
}
class A21 {
    static Object o = new B21().k;
}
class B21 {
    static Object p = A21.o;
    Object k;
}
class A22 {
    static Object o = new B22() {
    };
}
class B22 {
    static Object p = A22.o;
    Object k;
}
class A23 {
    static Object o = B23.p;
}
class B23 {
    static Object p = A23.o;
}
interface A24 {
    Object o = B24.p;
}
interface B24 {
    Object p = A24.o;
}
class A25 {
    static Object o = B25.p;
}
class B25 {
    static Object p;
    static {
        if (p != null) {
            p = A25.o;
        }
    }
}
class A26 {
    static Object o;
    static {
        if (o != null) try {
            o = B26.p;
        }
        catch (Exception e) {
        }
    }
}
class B26 {
    static Object p;
    static {
        Runnable r = () -> p = A26.o;
    }
}
class A27 {
    static Object o = B27.p;
    static class S extends A27 {
        static Object s = A27.o;
    }
    static Object s2 = S.s;
}
class B27 {
    static Object p;
}
class A28 {
    static Object o = B28.p;
    static Object o2 = B28.p;
}
class B28 {
    static Object p = A28.o;
    static Object p2 = A28.o;
}
class A29 {
    static Object o = B29.p;
}
class B29 {
    static Object p = "";
}
class C29 extends B29 {
    static Object q = A29.o;
}
class D29 extends A29 {
    static Object z = C29.q;
}
class A30 {
    static Object o = B30.p;
}
class B30 {
    static Object p = new C30();
}
class C30 {
    static Object q = D30.r;
}
class D30 {
    static Object r = A30.o;
}
