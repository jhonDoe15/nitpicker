package nulls;
class D1 implements java.io.Serializable {
    Object a1 = null;
    private Object a2 = null;
    transient Object a3 = null;
    Object r() {
        return a1 + "" + a2 + a3;
    }
}
class D2 implements java.io.Serializable {
    Object a1 = null;
    private Object a2 = null;
    transient Object a3 = null;
    Object r() {
        return a1.toString() + "" + a2.toString() + a3.toString();
    }
}
abstract class D3 {
    Object a1 = null;
    private Object a2 = null;
    protected Object a3 = null;
    Object r() {
        return a1.toString() + "" + a2.toString() + a3;
    }
}
abstract class D4 {
    Object a4 = null;
    private Object a5 = null;
    Object r() {
        return a4 + "" + a5;
    }
}
class D5 {
    Object a1 = null;
    private Object a2 = null;
    Object a3 = null;
    private Object a4 = null;
    Object r() {
        return a1.toString() + "" + a2.toString() + a3 + a4 + D5.class;
    }
}
class D6 {
    @Deprecated Object a1 = null;
    @Deprecated private Object a2 = null;
    Object r() {
        return a1.toString() + "" + a2;
    }
}
class E1 {
    static Object a3 = null;
    private static Object a4 = null;
    Object r() {
        return a3.toString() + a4;
    }
}
enum D7 {
    X;
    Object a1 = null;
    private Object a2 = null;
    Object r() {
        return a1.toString() + "" + a2;
    }
}
class E2 {
    Object a3 = null;
    private Object a4 = null;
    Object r() {
        if (a3 != null) a3.toString();
        return a4 == null ? "" : a4.toString();
    }
}
class E3 {
    Object a3 = null;
    Object a4 = null;
    Object r() {
        return a3;
    }
}
class F1 {
    Object z(E3 e) {
        return e.a3.toString() + e.a4;
    }
}
class A1 {
    Object n1 = (String) null;
    Object r() {
        return n1;
    }
}
class B1 {
    Object n2;
    void w() {
        String s = null;
        n2 = s;
    }
    Object r() {
        return n2;
    }
}
class C1 {
    Object n4;
    void w4(boolean b) {
        n4 = b ? null : null;
    }
    Object r() {
        return n4;
    }
}
class D8 {
    Object n5 = b() ? null : null;
    static boolean b() {
        return true;
    }
    Object r() {
        return n5;
    }
}
class A2 {
    Object n3;
    void w3() {
        n3 = nul();
    }
    static Object nul() {
        return null;
    }
    Object r() {
        return n3;
    }
}
class B2 {
    Object n6, n7;
    {
        n6 = n7 = null;
    }
    Object r() {
        return n6 + "" + n7;
    }
}
class C2 {
    transient Object n8 = null;
    Object r() {
        return n8;
    }
}
class E4 implements java.io.Serializable {
    transient Object n10;
    Object r() {
        return n10;
    }
}
class A3 {
    final Object n1 = null;
    private final Object n2;
    A3() {
        n2 = null;
    }
    private Object n3 = null;
    private Object n4 = null;
    void w() {
        n4 = null;
    }
}
class A4 {
    static final String s1 = null;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return s1 + x1 + x2 + x3 + x4;
    }
}
class A5 {
    static String s1 = null;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return s1 + x1 + x2 + x3 + x4;
    }
}
class A6 {
    public String s1;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return x1 + x2 + x3 + x4;
    }
}
class A7 {
    private String s1 = null;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return x1 + x2 + x3 + x4;
    }
}
class A8 {
    private int s1;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return s1 + x1 + x2 + x3 + x4;
    }
}
class N1 {
    native void n();
    String x1;
    int r() {
        return x1.length();
    }
}
class N2 {
    N1 x1;
    int r() {
        return x1.x1.length();
    }
}
class N3 extends N1 {
    String x3;
    Object q() {
        return x3;
    }
}
